# pcr-discord — adaptateur Discord (twilight)

- `lib.rs` : connexion, enregistrement des commandes de guilde (réessaie si Discord est indisponible,
  sans jamais arrêter le site), boucle d'événements. Chaque interaction tourne dans sa propre tâche.
- `interactions.rs` route commandes et composants ; tout `custom_id` inconnu répond « panneau expiré ».
- `ui.rs` : `ephemeral_panel` (composants v2, éphémère), `update_panel` (même message), `ephemeral_text`.
  Builders : `twilight_util::builder::message::*` et `builder::interaction_response::*`.
- Commandes : `commands/<nom>.rs` avec `#[derive(CommandModel, CreateCommand)]`, déclarées dans `commands::all()`.
- Jeu Pokémon (P4) : `pokemon/<panneau>.rs`, préfixe `pk:` ; les messages publics gardent leurs préfixes v1.
  `pokemon::component` route les `poke_*` ; `pokemon/spawn.rs` rend le message `spawn` (annonce, puis
  `spawn/end.rs` : capture ou fuite), `pokemon/sheet.rs` la fiche d'une espèce, suivie de
  `commands::solde::panel` (le panneau de `/solde`). `/admin pokespawn` (autocomplétion des espèces).
  `ui::emoji` : un emoji de la config (`<:nom:id>`) pour un bouton. Le balayage des fuites est lancé
  dans `lib.rs`, avec la connexion. Panneaux de lancer : `pokemon/throw.rs` (lancer lancé avant l'accusé
  de Discord, menu des balls spéciales, confirmation de la Master Ball ; `Ctx::panels` : un panneau
  ouvert par dresseur), `throw/rows.rs` (boutons). Messages classiques : `Edit::Classic` (texte et
  boutons), `Edit::Content` (le texte seul, boutons intacts). `Ctx::outbox` : ce que le bot envoie de
  lui-même (annonce d'un Charme Chroma). Objets au sol : `pokemon/drop.rs` (rendu du message `drop`,
  `poke_drop` réécrit le message, vente d'office en privé à la suite). `/admin item` (autocomplétion
  du catalogue). Pokédex : `commands/pokedex.rs` (`/pokedex`, autocomplétion des espèces, clic
  droit › Pokédex : commande de membre routée par `CommandType::User`), `pokemon/dex.rs` (panneau,
  `pk:dex…` routés par `pokemon::panel`), `dex/ranking.rs`, `dex/letters.rs`. La fiche
  (`sheet::Owner`) parle d'un autre dresseur à la troisième personne. Centre Pokémon :
  `pokemon/center.rs` (rendu du message `center`, reposté aussitôt s'il est supprimé ; réveillé au
  premier READY dans `lib.rs`). Mon aventure : `commands/pokemon.rs` (`/pokemon [membre]`, clic
  droit › Aventure), `pokemon/adventure.rs`, `pokemon/pc.rs` (boîte, modale de l'espèce),
  `pc/individual.rs` (fiche, verrou, modale du surnom), `pokemon/bag.rs`. `pokemon::panel` route les
  `pk:` (le spectateur est celui qui clique), `pokemon::modal` leurs modales ; `ui::modal`,
  `ui::text_field`, `ui::modal_field` servent aussi aux paris. Revente : `pokemon/sell.rs` (bouton de
  la fiche et sa confirmation, menu du sac et modale de la quantité) ; loterie : `pokemon/lottery.rs`
  (Centre, Mon aventure, rappel dans `/solde`) ; boutique : `pokemon/shop.rs` (Centre, modale de la
  quantité) ; pêche : `pokemon/fishing.rs` (Centre, touche en message classique avec `throw::ball_row`) ;
  starter : `pokemon/starter.rs` (Mon aventure, confirmation, rattrapage au premier READY) ;
  évolution : `pokemon/evolution.rs` (bouton ✨ Évoluer de la fiche, confirmation d'un verrouillé,
  fiche redessinée), `evolution/screen.rs` (l'écran et le choix de la forme, `screen/ways.rs` : les façons de payer) ;
  œufs : `pokemon/eggs.rs` (🥚 Œuf de Mon aventure, 🥚 Pondre de la fiche et menu des partenaires) ;
  le balayage des éclosions est lancé dans `lib.rs` ; doublons : `pokemon/duplicates.rs` (Mon
  aventure, fiche de `/pokedex`, réserve 🧬, menu et modale de la revente en lot) ; comparaison : `pokemon/compare.rs` (clic
  droit › Comparer, menus des deux côtés, `paging_buttons` partagé avec les doublons),
  `compare/lists.rs` (avec qui échanger, à qui il manque), `compare/propose.rs` (🤝 Proposer cet
  échange, publié dans le salon du clic) ; échanges : `pokemon/trades.rs` (rendu du message `trade`,
  `poke_trade_*` routés par `pokemon::component`, menu privé du destinataire, clic droit › Échanger ;
  balayage des offres échues lancé dans `lib.rs`), `trades/draft.rs` (brouillon `pk:td…` : Centre ›
  🤝 Échanges, fiche › 🤝 Échanger, contre-offre) et `trades/screens.rs` (ses écrans et fenêtres) ;
  parc safari : `pokemon/safari.rs` (`poke_safari_*`, Centre › 🏕️ Parc safari, garde des droits du
  bot via `app_permissions`), `safari/screens.rs` (visite, choix des générations, offre),
  `safari/public.rs` (rendus `safari_park` et `safari_live`) ; `/admin safarispawn` ; boucle lancée
  dans `lib.rs`. Charme Chroma : `pokemon/charms.rs` (rattrapage au premier READY, rôles qui suivent
  `MEMBER_UPDATE`, `Ctx::charm_roles` : les rôles surveillés de chacun, en cache). Vitrine :
  `pokemon/showcase.rs` (Mon aventure, clic droit › Vitrine, 🏆 de la fiche, `poke_showcase_share`),
  `showcase/render.rs` ; `/zarbi` : `commands/zarbi.rs`. `/pk` (`commands/pk.rs`, rétabli après la 2.0) : sous-commandes `safari`, `inventaire`, `comparer` (`compare::command`), `doublons`, `pecher` (meilleure canne par défaut, `fishing::cast_best`), et celles de leur propre fichier : `echange` (brouillon sans option, sinon `compose`), groupe `revendre pokemon|objet` (doublons ou sac sans option, sinon vente directe), `loterie`, `evolution espece [individu]` (l'écran ✨ Évoluer, `evolution::command_screen`) ; `commands/options.rs` lit les options brutes de leur autocomplétion (groupe déplié). Le message `spawn` est un message classique (embed v1, `Rendered::embeds`), pas en composants v2. `Edit::Image` (image jointe),
  `Edit::Withdraw` (la réponse publique s'efface pour un refus privé). Saisons : `pokemon/season.rs`
  (rendu `season_recap`, `/admin saison`, encadré de l'annonce envoyée par `Outbox::announce`).
  Quêtes : `pokemon/quests.rs` (Centre et Mon aventure, réclamation, rappel dans `/solde`).
- Un handler décode, appelle `pcr-app`, rend le résultat. Pas de règle de jeu ici.
- Délai de 3 s : un handler lent renvoie `Reply::later(éphémère, travail)` (commande, bouton, modale) ou
  `Reply::later_update` (un menu, remplacé par le résultat) ; le routeur diffère puis remplace la réponse
  (texte ou panneau v2, sans notifier personne ; un texte qui remplace un panneau v2 s'y écrit en
  `TextDisplay`, Discord refusant un texte simple sur un tel message ; `Edit::Panels` quand un message
  ne suffit pas : les suivants partent en suites, même visibilité ; `Edit::Notice` laisse le message du
  composant intact et part à sa suite : une lecture ratée n'efface pas le panneau qu'on feuilletait). Une modale ne se diffère pas : le clic qui l'ouvre lit
  vite et répond `Now`. `Reply::Posted` : réponse publique immédiate qui devient un message public (un
  rôle n'est appelé que dans une réponse immédiate). Images dans `spawn_blocking`.
- Paris : `bets/` (routage `bet_*` des composants et modales, `forms`, `render` des messages publics),
  commandes `bet`, `estimate`, `betstats`.
- Communauté : `reminders.rs` (bouton `rappel|`, panneaux), `polls.rs` (numérotation : `THREAD_CREATE` du
  forum des sondages, `/week`, `/edit`), `outbox.rs` (le port `Outbox` : salons, fils de l'Avent, MP des
  rappels). Les tâches de calendrier et le balayage des rappels sont lancés dans `lib.rs`, avec la
  connexion. Un texte de membre relayé n'appelle que membres et rôles (`ui::relayed`), jamais `@everyone`.
- Salon : `links.rs` (copie des liens, bouton `tweet_translate|`), `roles.rs` (message des rôles, réactions,
  rôles du serveur), `arrivals.rs` (rôle d'arrivée, cache des invitations), `threads.rs` (liste des fils,
  `delete` par lots), `reactions.rs`, `voice.rs`. Commandes `/admin purge`, `purge-membre` (tâche de fond,
  `purge_member/scan.rs`), `restart`, `/color`, `/help`, `/admin poids`.
- Intents : seulement ceux qu'une fonctionnalité utilise. Contenu des messages (privilégié) : stats de
  mots et liens ; membres (privilégié, « Server Members ») : arrivées, et la liste par l'API
  (`members.rs`) ; réactions, vocal, invitations.
- `messages.rs` : chaque message d'un membre (pas d'un bot, MP compris) → `pcr_app::points::on_message` ;
  ceux du serveur seulement → `pcr_app::pokemon::spawn::on_message` et `pcr_app::pokemon::eggs::on_message`.
- `emojis.rs` : au premier READY, emojis d'application du bot (liste, téléversement de ceux qui manquent,
  `pcr_app::emojis::install`).
- `announce.rs` : au premier READY, annonce de version (prod) ou aperçu des fragments en attente (dev).
- `panels_test.rs` : chaque panneau rendu sur une base remplie passe la validation de twilight (ajouter
  tout nouveau panneau).
- `public_messages.rs` : le port d'écriture des messages publics. Un type de message = un rendu dans
  `renderer()`, qui relit la base au moment d'écrire et désigne les rôles qu'il peut appeler (`Rendered`) :
  toute autre mention reste muette ; codes Discord « disparu » repris de la v1.
