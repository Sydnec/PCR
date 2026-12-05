#!/usr/bin/env bash
# Reprend le `.env` de la v1 dans les fichiers de la v2 : les secrets dans /etc/pcr/pcr.env, les
# identifiants Discord et le site dans /etc/pcr/instance.toml. À lancer en root sur la VM, après
# provision.sh :
#
#   env-from-v1.sh <chemin du .env v1> [--env prod|dev] [--proxy-ip <IP>] [--port 8080]
#
# Le `.env` est lu ligne à ligne, jamais exécuté (`source` lancerait ce qu'il contient). Un fichier
# déjà en place est d'abord copié en `<fichier>.avant-v1-<date>`. Rien de secret n'est affiché :
# seulement les noms des variables reprises, ignorées ou à compléter.
set -euo pipefail

usage() {
  echo "usage: $0 <.env v1> [--env prod|dev] [--proxy-ip <IP>] [--port <port>]" >&2
  exit 2
}

source_file=${1:-}
if [ -z "$source_file" ] || [ ! -f "$source_file" ]; then usage; fi
shift
env="" proxy_ip="" port=8080
while [ $# -gt 0 ]; do
  case "$1" in
    --env) env=${2:-} && shift 2 ;;
    --proxy-ip) proxy_ip=${2:-} && shift 2 ;;
    --port) port=${2:-} && shift 2 ;;
    *) usage ;;
  esac
done
[[ "$port" =~ ^[0-9]+$ ]] || usage
[ "$(id -u)" -eq 0 ] || { echo "run as root" >&2 && exit 1; }
target=${PCR_ETC:-/etc/pcr}

# Les variables du .env, sans guillemets ni commentaire de fin de ligne.
declare -A v1=()
while IFS= read -r line || [ -n "$line" ]; do
  line=${line#"${line%%[![:space:]]*}"}
  [[ -z "$line" || "$line" == \#* ]] && continue
  line=${line#export }
  [[ "$line" =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]] || continue
  key=${BASH_REMATCH[1]} value=${BASH_REMATCH[2]}
  if [[ "$value" =~ ^\"(.*)\"[[:space:]]*(#.*)?$ ]] || [[ "$value" =~ ^\'(.*)\'[[:space:]]*(#.*)?$ ]]; then
    value=${BASH_REMATCH[1]}
  else
    value=${value%%[[:space:]]#*}
    value=${value%"${value##*[![:space:]]}"}
  fi
  v1[$key]=$value
done <"$source_file"

# `get KEY` met la valeur dans REPLY et note la clé comme reprise (sans sous-shell, qui perdrait
# la note).
used=()
get() {
  used+=("$1")
  REPLY=${v1[$1]:-}
}

if [ -z "$env" ]; then
  get ENV
  case "$REPLY" in
    production | prod) env=prod ;;
    *) env=dev ;;
  esac
fi
[[ "$env" == prod || "$env" == dev ]] || usage

missing=()
# Un identifiant Discord : des chiffres seulement. Absent ou invalide, la ligne reste en commentaire.
id_line() {
  local name=$1 key=$2 value
  get "$key"
  value=$REPLY
  if [[ "$value" =~ ^[0-9]+$ ]]; then
    echo "$name = $value"
  else
    echo "# $name = (à compléter : $key absent du .env v1)"
    missing+=("$name")
  fi
}
required_id() {
  local name=$1 key=$2 value
  get "$key"
  value=$REPLY
  if [[ ! "$value" =~ ^[0-9]+$ ]]; then
    echo "$key manque ou n'est pas un identifiant Discord : $name est obligatoire" >&2
    exit 1
  fi
  echo "$name = $value"
}

get SYDNEC_USER_ID && admin=$REPLY
get TEMPORY_MEMBER_INVITE_CODE && invite=$REPLY
get WEB_BASE_URL && public_url=${REPLY%/}
get DISCORD_TOKEN && token=$REPLY
get DISCORD_CLIENT_SECRET && secret=$REPLY
[ -n "$token" ] || { echo "DISCORD_TOKEN manque dans le .env v1" >&2 && exit 1; }

instance=$(mktemp)
secrets=$(mktemp)
trap 'rm -f "$instance" "$secrets"' EXIT
{
  echo "# /etc/pcr/instance.toml — repris du .env v1 par env-from-v1.sh le $(date -I)."
  echo "env = \"$env\""
  echo 'data_dir = "/var/lib/pcr"'
  echo
  echo '[discord]'
  required_id application_id CLIENT_ID
  required_id guild_id GUILD_ID
  required_id admin_user_id SYDNEC_USER_ID
  if [ "$env" = dev ]; then
    # Une copie des données de prod ne doit écrire en MP qu'à l'administrateur.
    echo "dm_allowlist = [$admin]"
  fi
  id_line changelog_channel_id CHANGELOG_CHANNEL_ID
  id_line default_role_id DEFAULT_ROLE_ID
  id_line bet_role_id DISCORD_BET_ROLE_ID
  id_line poll_channel_id POLL_CHANNEL_ID
  id_line safe_place_channel_id SAFE_PLACE_CHANNEL_ID
  id_line birthday_channel_id BIRTHDAY_CHANNEL_ID
  id_line cotd_channel_id COTD_CHANNEL_ID
  id_line advent_channel_id ADVENT_CHANNEL_ID
  echo "# recap_channel_id = (à compléter : salon du récap annuel, propre à la v2)"
  missing+=(recap_channel_id)
  id_line role_channel_id ROLE_CHANNEL_ID
  id_line role_message_id ROLE_MESSAGE_ID
  id_line ping_role_id PING_ROLE_ID
  id_line thread_list_channel_id THREAD_LIST_CHANNEL_ID
  id_line color_role_id COLOR_ROLE_ID
  if [ -n "$invite" ]; then
    echo "temporary_member_invite_code = \"$invite\""
  else
    echo "# temporary_member_invite_code = (TEMPORY_MEMBER_INVITE_CODE absent du .env v1)"
  fi
  id_line temporary_member_role_id TEMPORY_MEMBER_ROLE_ID
  echo "# pokemon_center_channel_id = (à compléter : salon du Centre Pokémon, propre à la v2 ;"
  echo "#   le salon des apparitions doit en être un fil)"
  missing+=(pokemon_center_channel_id)
  id_line pokemon_channel_id POKEMON_CHANNEL_ID
  id_line pokemon_role_id POKEMON_ROLE_ID
  echo
  echo '[discord.shiny_charm_role_ids]'
  for key in "${!v1[@]}"; do
    if [[ "$key" =~ ^SHINY_CHARM_ROLE_ID_([0-9]+)$ ]]; then
      generation=${BASH_REMATCH[1]}
      if [[ "${v1[$key]}" =~ ^[0-9]+$ ]]; then echo "$generation = ${v1[$key]}"; fi
    fi
  done | sort -n
  echo
  echo '[web]'
  # Le port suit celui de provision.sh (pare-feu) : WEB_PORT de la v1 ne s'applique plus.
  echo "listen = \"0.0.0.0:$port\""
  if [ -n "$public_url" ]; then
    echo "public_url = \"$public_url\""
  else
    echo 'public_url = "https://à-compléter"'
    missing+=(public_url)
  fi
  if [ -n "$proxy_ip" ]; then
    echo "trusted_proxy = \"$proxy_ip\""
  else
    echo '# trusted_proxy = "IP du reverse proxy" (à compléter, comme --proxy-ip de provision.sh)'
    missing+=(trusted_proxy)
  fi
} >"$instance"
# La boucle des rôles du Charme tourne dans un sous-shell : on recompte ces clés ici.
for key in "${!v1[@]}"; do [[ "$key" == SHINY_CHARM_ROLE_ID_* ]] && used+=("$key"); done
{
  echo "# /etc/pcr/pcr.env — secrets du bot, repris du .env v1 le $(date -I). Jamais dans git."
  echo "DISCORD_TOKEN=$token"
  echo "DISCORD_CLIENT_SECRET=$secret"
} >"$secrets"
[ -n "$secret" ] || missing+=(DISCORD_CLIENT_SECRET)

install -d -o root -g pcr -m 0750 "$target"
stamp=$(date +%Y%m%d-%H%M%S)
for name in instance.toml pcr.env; do
  if [ -f "$target/$name" ]; then
    cp -p "$target/$name" "$target/$name.avant-v1-$stamp"
    echo "sauvegardé : $target/$name.avant-v1-$stamp"
  fi
done
install -o root -g pcr -m 0640 "$instance" "$target/instance.toml"
install -o root -g pcr -m 0640 "$secrets" "$target/pcr.env"
echo "écrit : $target/instance.toml ($env), $target/pcr.env"

# Ce que la v2 règle ailleurs, ou plus du tout.
echo
echo "== heures des tâches (v2 : /admin config, heure de Paris)"
hour_hint() {
  local key=$1 config=$2 cron
  get "$key"
  cron=$REPLY
  [ -n "$cron" ] || return 0
  # Le 2ᵉ champ d'un cron est l'heure.
  read -r _ hour _ <<<"$cron"
  if [[ "$hour" =~ ^[0-9]+$ ]]; then
    echo "  $key=\"$cron\" → /admin config $config $hour"
  else
    echo "  $key=\"$cron\" → à reporter à la main dans $config"
  fi
}
hour_hint COTD_CRON_TIMER cotd.hour
hour_hint ADVENT_CRON_TIMER advent.hour
hour_hint ANNUAL_RECAP_CRON_TIMER annualRecap.hour

declare -A seen=()
for key in "${used[@]}"; do seen[$key]=1; done
ignored=()
for key in "${!v1[@]}"; do [ -n "${seen[$key]:-}" ] || ignored+=("$key"); done
if [ ${#ignored[@]} -gt 0 ]; then
  echo
  echo "== ignorées (sans équivalent en v2 : sessions en base, chemins fixes, réglages du site v1)"
  printf '  %s\n' "$(printf '%s\n' "${ignored[@]}" | sort | tr '\n' ' ')"
fi
if [ ${#missing[@]} -gt 0 ]; then
  echo
  echo "== absents, à compléter dans $target/instance.toml ou pcr.env si tu t'en sers (un salon ou"
  echo "   un rôle absent coupe seulement sa fonctionnalité)"
  printf '  %s\n' "${missing[@]}"
fi

if [ -x /opt/pcr/current/pcr ]; then
  echo
  echo "== vérification"
  /opt/pcr/current/pcr --config "$target/instance.toml" check-config && echo "instance.toml valide"
fi
