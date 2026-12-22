# pcr-app — cas d'usage

- `App` (clonable) porte `Db`, `Clock`, `Instance`, `Health` et la config de jeu ; c'est l'état partagé par
  Discord et le site. Lire la config par `app.game_config()` (copie cohérente), la modifier par `config::set`.
- Un cas d'usage = une fonction qui ouvre **une** transaction, applique les règles de `pcr-core`, et renvoie
  `(Outcome, Vec<Event>)` ; l'appelant publie les événements après le commit.
- Jamais d'appel Discord ou HTTP pendant une transaction. Les besoins Discord (MP, messages publics,
  membres) passent par des traits (« ports ») implémentés dans `pcr-discord`.
- Tâches de calendrier : `jobs::all()`, échéance `pcr_core::schedule::Schedule` (quotidienne, hebdomadaire ou annuelle,
  heure de Paris, jamais entre 2 h et 3 h) revendiquée dans `job_runs` : une fois par période, rattrapée au
  démarrage tant que la période dure. L'échéance se relit à chaque tour (`Job::schedule(&App)`, `None` :
  coupée) ; `run` reçoit les `outbox::Ports` (Discord, web). La boucle est lancée par `pcr-discord`. Pas
  de `croner` : il tire chrono, écarté du projet. Les balayages (fuites, rappels échus…) sont des boucles
  idempotentes par l'état en base, hors `jobs`.
- Stats : `app.stats.add(instant, Counter, delta)` (compteurs de `pcr_db::stats`), écrites par lots toutes les
  15 s et à l'arrêt dans `stats-<année de Paris de l'instant>.db` : la bascule du 1er janvier n'a besoin de
  rien d'autre. Un nouveau compteur s'ajoute à `pcr_db::stats::Counter` avec son upsert.
- Messages publics : dans la transaction du cas d'usage, `pcr_db::public_messages::create` / `touch` ; après
  le commit, `app.public_messages_changed()`. Le worker (`public_messages::run`, lancé par `pcr-discord`)
  écrit un message à la fois, rattrape au démarrage puis toutes les 5 min (grâce et fenêtre de GameConfig).
  Quand la réponse d'interaction est le message (un pari), sa ligne naît après elle, avec son `message_id`
  (`public_messages::posted`, `bets::posted`).
- Hasard : les cas d'usage reçoivent `rng: &mut impl Rng` ; en service `App::rng()`, en test une graine fixe.
- Membres d'un rôle : port `members::MembersPort` (liste complète lue sur Discord), tri pur `role_members`.
- Ce que les tâches de fond envoient : port `outbox::Outbox` (salon, fil, MP d'un rappel, pseudo) ; une
  erreur est une panne passagère, un membre injoignable se dit (`Delivery::Unreachable`). Pages web :
  `outbox::Web`, servi par `http::Http` (la pile hyper + rustls de twilight, aucune crate de plus).
- Communauté : `reminders` (balayage chaque minute, `run`), `birthdays`, `cotd`, `advent` (tâches de
  calendrier), `randomizabaise`. Salon : `links` (boutons et traduction, sur `outbox::Web`), `voice` et
  `reactions` (stats de l'année), `App::request_restart` (`/admin restart` : `main` s'arrête proprement).
  Refus : `error::UseCaseError`. Faux ports : `testing::FakeOutbox`, `FakeWeb`.
- Pokémon : `pokemon` (`generation`, la génération jouable à l'horloge de l'`App` ; `weight_tables`).
  `pokemon::spawn` : `on_message` (chaque message du serveur), `force` (`/admin pokespawn`), `claim`
  (la revendication dans une transaction ouverte, que la capture réutilisera), `flee_due` et `run`
  (balayage chaque minute, lancé par `pcr-discord`), `view` (ce que montre le message `spawn`) ; les
  stats partent après le commit (`spawn/stats.rs`). `pokemon::sheet::for_spawn` (bouton « Infos » :
  une lecture ratée laisse sa partie à `None`), `pokemon::items::ball_stock` (balls en poche).
  `pokemon::throw::throw` : paiement (`throw/pay.rs`), tirage, raté ou capture, individu, Charme Chroma
  (`pokemon::charms::check`) et apparition suivante en une transaction, `rng` en paramètre ; le délai
  entre deux lancers est un anti-spam de l'`App` (`last_throws`). Lectures des panneaux :
  `throw::panel`, `special_menu`, `master_quote`. `charms::announce` poste sur le port `Outbox` puis règle les rôles (`charms::sync_roles`, `repair`, `repair_roles` au démarrage ; `Outbox::member_roles`, `set_role`).
  `pokemon::items::grant` : tout gain d'objet passe par là (limite, amélioration, vente d'office,
  journal) ; `admin_user`, `admin_members` (`/admin item`). `pokemon::drops` : `place` (dans la
  transaction de la capture ou de la fuite, avec son message `drop`), `claim`, `view` ; l'objet tenu
  d'une capture : `throw/held.rs`. `pokemon::dex` : `view` (une page du Pokédex, filtres du
  `custom_id` revalidés, `Change` d'une bascule ou d'un menu), `leaderboard`, `letters` (Zarbi) ;
  `sheet::for_species` (`/pokedex <espèce>`, dans la collection du dresseur visé). `pokemon::center`
  (`refresh` au démarrage, `view`), `pokemon::adventure::summary`, `pokemon::pc` (`view` d'une boîte,
  `filter`, `individual`, `toggle_lock`, `rename` : le verrou et le surnom ne visent que la boîte de
  celui qui agit ; `pc::layout` : rangement du PC du site, une transaction par écriture, verrou par lot), `pokemon::bag::view` (le sac). `pokemon::sell` (`individual`, `group`, `item`),
  `pokemon::lottery` (`play`, `pending`), `pokemon::shop` (`view`, `buy`), `pokemon::fishing` (`view`,
  `touch`, `cast`) : une transaction chacun, sans compensation après coup. `pokemon::starter` : `view`,
  `ask`, `choose` (une transaction), `check` (dans la transaction de toute arrivée en boîte, avant
  `charms::check`), `repair` (démarrage), `announce` (port `Outbox`). `pokemon::evolution` : `view` (l'individu,
  ses exemplaires et ses Métamorph, les objets du sac assez nombreux), `evolve` (une transaction :
  l'individu change d'espèce avant les sacrifices, puis Métamorph, objet, points, journal, starter et
  charme ; `evolution/pay.rs`). `pokemon::eggs` : `view`, `partners` (groupes fertiles compatibles),
  `lay` (une transaction : refus, parents stériles, œuf), `eggs/hatch.rs` (`on_message`, `hatch_due`,
  `hatch` en une transaction, `announce`, `run` : balayage chaque minute). `pokemon::duplicates` :
  `trainer` (doublons et lots), `holders` (qui a une espèce en double). `pokemon::compare` : `matches`,
  `partners`, `needers` (toutes les boîtes lues d'un coup). `pokemon::trades` : `view` (message `trade`),
  `create` (dans la transaction de l'appelant, doublon refusé), `close` (refus, annulation), `accept`
  (`trades/accept.rs` : tout vérifier puis tout écrire, `accept/sides.rs` ; famille d'une offre
  ouverte à tous), `propose_swap` (bouton de la comparaison), `expire_due` et `run` (balayage toutes
  les 5 min, lancé par `pcr-discord`), `announce`. `pokemon::trades::draft` : brouillon (`open`,
  `open_giving`, `open_counter`, `show`, `choose` après `draft/check.rs`, `retarget`, `cancel`,
  recherches de `draft/find.rs`) et `propose` (`draft/propose.rs` : contre-offre et nouvelle offre
  dans la même transaction). `pokemon::safari` : `open` (tirage horaire de `run`, revendiqué par heure
  dans `job_runs`, et `/admin safarispawn`), `sweep`, `offer`/`enter_park`/`buy` (débit et visite en
  une transaction, `safari/entry.rs`), `play` (`safari/play.rs`), `share`/`go_live` (message
  `safari_live`, republiable s'il a disparu), `visit`/`published`/`park` pour les rendus. `pokemon::showcase` (`view`, `expose`, `place`,
  `withdraw`, `toggle`, `claim_share`/`release_share`, `image`), `pokemon::unown` (`prepare` puis
  `draw`), `pokemon::season` (`announce_generations`, `publish` : ligne revendiquée puis `posted_at` et
  message `season_recap` dans une transaction ; `compute`, une lecture par rubrique ; `preview` ; `run`
  chaque minute), `pokemon::images` (vitrine et `/zarbi` : PNG, cache `App::sprites`, `Web::bytes`).
  `pokemon::quests` : `view` (tire et fige les quêtes de la période à la première lecture), `pending`, `claim`
  (une transaction) ; l'avancée se relit dans les journaux, aucune action du jeu n'appelle ce module.
- Points : `points` (gain d'un message, `/solde`, classement, `/admin points`). Paris : `bets` (création, `stake`, `resolve`…,
  `View` et `gains` partagés par le paiement et les rendus ; les stats comptent après le commit).
- Un compteur « record » (`Counter::combine`, ex. `BetMaxWin`) garde le maximum au lieu d'additionner, dans
  le tampon comme en base. `Stats::bet_stats` vide le tampon avant de lire l'année en cours.
- Tests : `testing::TestApp` (base jetable, horloge figée, `sql` pour provoquer une panne).
- Emojis d'application : `emojis` (`App::emojis`, cache nom → `<:nom:id>` ; `install` recharge la config,
  `config::reload` les pose sur les icônes non surchargées), images préparées par `pokemon::images::emoji`.
