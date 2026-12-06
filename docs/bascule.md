[← Exploitation](ops.md)

# Bascule de la prod : v1 → v2 (P8)

La v1 tourne sous PM2 dans `/home/sydnec/pcr` (données : `points.db`, `botdata-<année>.db`,
`config.json`, réglages : `.env`), déployée par le runner auto-hébergé à chaque tag `v*`. La v2
tourne sur la VM prod ([ops.md](ops.md)), sous systemd, et se met à jour seule depuis la release
`latest` de `main`. Les deux utilisent **la même application Discord** : un seul bot doit être
connecté à la fois, sinon chaque commande reçoit deux réponses.

Principe : la v1 n'est jamais modifiée. La v2 part d'une **copie** de ses fichiers ; revenir à la v1,
c'est arrêter la v2 et relancer PM2 sur des fichiers intacts. Ce qui s'est joué en v2 entre-temps est
alors perdu : plus on attend, plus le retour coûte.

Coupure prévue : **15 à 30 minutes**, de l'arrêt de la v1 au premier `/version` de la v2. Choisir
une heure creuse, hors événement (parc safari ouvert, pari en cours de résolution).

## J-7 : préparer

1. **Répétition sur dev** avec les vraies données (voir [ops.md §9](ops.md#9-copier-la-prod-sur-le-dev)) :
   `migrate-v1` sans `ÉCART` dans son rapport, puis `cargo xtask api-diff` entre le site v1 et le
   site de dev sans `DIFF` inexpliqué. Tant que ce n'est pas propre, on ne bascule pas.
2. **VM prod provisionnée** ([ops.md §1 à §4](ops.md#1-créer-les-vm-proxmox)). `main` porte encore
   la v1 : clone `dev` pour le script, mais provisionne bien en `prod` :
   ```bash
   git clone --depth 1 -b dev https://github.com/Sydnec/PCR /tmp/pcr
   sudo /tmp/pcr/deploy/provision.sh prod --proxy-ip <IP du proxy> --admin-net <réseau d'admin>
   ```
   **Ne lance pas encore** `pcr-update.timer` : la v2 ne doit pas démarrer avant le jour J. Ne
   relance pas non plus `provision.sh` d'ici là : sur une VM déjà configurée, il active ce timer.
   Un `--admin-net` faux coupe les nouvelles connexions SSH : garde ta session ouverte et vérifie
   d'en ouvrir une seconde avant de fermer la première.
3. **Réglages repris du `.env` v1**, copié sur la VM prod (`scp`, jamais dans git) :
   ```bash
   sudo /tmp/pcr/deploy/env-from-v1.sh ~/pcr-v1.env --env prod --proxy-ip <IP du proxy>
   shred -u ~/pcr-v1.env
   ```
   Le script remplit `/etc/pcr/instance.toml` et `/etc/pcr/pcr.env`, puis dit ce qui manque.
   Complète au moins `pokemon_center_channel_id` (un salon dont le salon des apparitions devient un
   **fil**) et `recap_channel_id`. Note les heures qu'il propose (`/admin config …`), à reporter
   après le démarrage.
4. **Webhook ops** dans `/etc/pcr/update.env` (`PCR_OPS_WEBHOOK`) : c'est lui qui préviendra d'un
   déploiement raté ou d'un retour arrière automatique.
5. **Annonce** : `changelog/unreleased/` porte l'annonce de la v2 (où sont passées les commandes
   `/pk`). Relis son texte ; elle part dans `changelog_channel_id` au premier démarrage.

## Jour J : basculer

Sur ta machine, depuis le dépôt à jour :

1. **Release** (c'est ton « là, on release ») : PR `dev` → `main` avec `cargo xtask release major`
   (version `2.0.0`, changelog replié). Fusionne quand la CI est verte : `build.yml` publie la
   release `v2.0.0`, signée. Vérifie qu'elle porte `manifest.json` :
   ```bash
   gh release view v2.0.0
   ```

Sur la machine v1 :

2. **Couper le déploiement v1** : *Settings › Actions › Runners*, retire le runner auto-hébergé
   (le dépôt est public, plus rien ne doit tourner sur cette machine), puis :
   ```bash
   cd /home/sydnec/pcr && pm2 stop PCR && pm2 save
   ```
   Le bot v1 est hors ligne : la coupure commence.
3. **Copie des données**, bot arrêté (fichiers cohérents) :
   ```bash
   cd /home/sydnec/pcr
   tar czf ~/pcr-v1-$(date +%F).tgz points.db* botdata-*.db* config.json 2>/dev/null
   scp ~/pcr-v1-$(date +%F).tgz <VM prod>:
   ```
   Garde ce `.tgz` : c'est aussi la sauvegarde du retour arrière.

Sur la VM prod :

4. **Conversion**, avec le binaire de la release, sans démarrer le bot : un premier démarrage sur
   une base vide publierait l'annonce et le Centre une première fois, pour rien.
   ```bash
   cd /tmp
   base=https://github.com/Sydnec/PCR/releases/download/v2.0.0
   curl -fsSLO "$base/manifest.json" && curl -fsSLO "$base/pcr-x86_64-linux"
   echo "$(jq -r .sha256 manifest.json)  pcr-x86_64-linux" | sha256sum -c
   sudo install -m 0755 pcr-x86_64-linux /usr/local/lib/pcr-migrate

   mkdir -p ~/v1 && tar xzf ~/pcr-v1-*.tgz -C ~/v1
   sudo install -d -o pcr -g pcr /var/lib/pcr/v1
   sudo install -o pcr -g pcr -m 0640 ~/v1/* /var/lib/pcr/v1/
   sudo runuser -u pcr -- /usr/local/lib/pcr-migrate --config /etc/pcr/instance.toml migrate-v1 /var/lib/pcr/v1
   sudo less /var/lib/pcr/migrate-v1-report.txt
   ```
   `migrate-v1` reprend le `botdata-<année>.db` de l'année en cours à Paris (`--year` pour une
   autre, par exemple une bascule début janvier). Un `ÉCART` dans le rapport : **stop**, on revient à
   la v1 (section suivante) et on comprend avant de réessayer.
5. **Démarrage** : `pcr-update` installe la release vérifiée (signature comprise) et démarre le bot
   sur la base convertie.
   ```bash
   sudo systemctl enable --now pcr-update.timer
   sudo systemctl start pcr-update
   journalctl -u pcr-update -n 20      # « déployé 2.0.0 (…) »
   curl -s http://127.0.0.1:8080/healthz
   sudo rm /usr/local/lib/pcr-migrate
   ```
   `/healthz` doit répondre `"database":true,"discord":true`.
6. **Reverse proxy** : le nom du site pointe désormais vers la VM prod (port 8080, réglages
   [ops.md §2](ops.md#2-dns-et-reverse-proxy)).

Sur Discord :

7. **Vérifications**, dans cet ordre : `/version` (2.0.0, `production`) ; le Centre Pokémon posté
   dans son salon ; `/solde` et `/classement` identiques à la veille ; `/pokedex` ; un lancer de ball
   sur l'apparition en cours ; un pari ouvert visible ; la connexion au site. Puis les heures notées
   à l'étape J-7 : `/admin config cotd.hour …`. La coupure est finie.

## Revenir à la v1

À faire si une vérification échoue et ne se corrige pas en quelques minutes. Tout ce qui s'est joué
en v2 depuis la bascule est perdu.

Sur la VM prod :

```bash
sudo systemctl disable --now pcr-update.timer
sudo systemctl stop pcr
sudo systemctl disable pcr
```

Sur la machine v1 (ses fichiers n'ont pas bougé) :

```bash
cd /home/sydnec/pcr && pm2 start PCR && pm2 save
```

Puis remets le reverse proxy sur la machine v1. Au démarrage, la v1 réenregistre ses commandes
`/pk` à la place de celles de la v2 ; le message du Centre Pokémon reste dans son salon, inerte
(supprime-le à la main). Réinstalle le runner auto-hébergé seulement si une nouvelle version v1 doit
sortir.

La v2 garde sa base (`/var/lib/pcr`) pour comprendre ce qui a échoué ; une nouvelle tentative
repart d'une copie fraîche de la v1 (étapes 2 à 7).

## Après la bascule

- Garde la machine v1 et le `.tgz` au moins un mois, sans redémarrer PM2.
- Tag `v1-final` sur le dernier commit v1 (`git tag v1-final <commit> && git push origin v1-final`) :
  c'est la référence `git show v1-final:<chemin>` des CLAUDE.md.
- Coche P8 dans [roadmap.md](roadmap.md).
