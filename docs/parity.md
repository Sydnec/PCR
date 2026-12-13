# Parité v1 → v2

Checklist de la réécriture, **générée depuis le code v1** (`main` @ 97c987a, v1.22.1). Chaque PR coche
ce qu'elle porte. Le code v1 se relit avec `git show origin/main:<chemin>` (puis `v1-final` après la
bascule). À partir de P2 la v1 est gelée : tout correctif v1 ultérieur s'ajoute en section 9.

Légende : `[x]` porté en v2 · `~~barré~~` abandonné volontairement (avec la raison).

## 1. Commandes hors Pokémon

- ~~`/autodel lien [jours]` — Supprimera automatiquement votre message avec X jours.~~ (abandonnée : jamais utilisée)
- [x] `/bet question option1 option2 [option3] [option4] [option5]` — Créer un nouveau pari (la réponse est le message public du pari et appelle `bet_role_id` ; question limitée à 200 caractères et options à 76, ce qui faisait échouer la v1 ; voir les écarts en dessous)
- [x] `/betstats [user]` — Affiche les statistiques des paris (montants au format français ; le détenteur du record n'est nommé que s'il y a un record : à zéro, la v1 désignait n'importe qui)
- [x] `/birthday add date` — Enregistre (ou modifie) ta date d'anniversaire
- [x] `/birthday list` — Affiche les 10 prochains anniversaires du serveur
- [x] `/birthday remove` — Supprime ta date d'anniversaire
- [x] `/classement` — Affiche le classement des utilisateurs avec le plus de points (soldes au format français ; un compte que Discord ne retrouve plus est désigné par sa mention, sans notification, au lieu de son identifiant brut)
- [x] `/color hexa` — Changer la couleur de votre pseudo
- [x] `/cotd` — Affiche les saints du jour
- [x] `/ecaflip option1 [option2] [option3] [option4] [option5] [option6] [option7] [option8] [option9] [option10]` — Pile ou Face ?
- [x] `/edit message` — Modifie la question du sondage
- [x] `/estimate question` — Créer un nouveau pari d'estimation (Le plus proche gagne)
- [x] `/help` — Fourni la liste des commandes disponibles avec ce bot
- [x] `/join` — Rejoindre le fil de discussion actuel
- [x] `/mesrappels liste` — Voir la liste de tes rappels actifs
- [x] `/mesrappels supprimer id` — Supprimer un rappel
- [x] `/poll question [option1] [option2] [option3] [option4] [option5] [option6] [option7] [option8] [option9] [option10]` — Créer un sondage dans le channel #Sondage
- [x] `/randomizabaise` — Depuis le temps que vous l'attendiez celle là
- [x] `/rappel date [message]` — Créer un rappel qui te sera envoyé en DM
- [x] `/safe-place message` — Envoie un message anonymement dans la safe place
- [x] `/solde [user]` — Affiche le solde de points d'un utilisateur (solde, délai, rappel de loterie et balls en poche)
- [x] `/version` — Affiche la version actuelle du bot
- [x] `/week question [jour] [date_debut] [date_fin]` — Créer un sondage contenant les jours d'une période

Écarts assumés des paris (P3b, détail dans [economie.md](economie.md#paris)) :

- gains au quotient entier exact au lieu de `floor((mise / total gagnant) * cagnotte)` en flottant :
  même résultat sauf quand une part tombe juste, où la v1 perdait un point (valeurs de référence tirées
  du code v1 sous Node dans `pcr_core::bets`) ;
- saisie stricte : espaces ignorées (« 1 000 »), tout autre caractère refusé (`parseInt` lisait
  « 1 000 » comme 1, « 12abc » comme 12) ;
- l'envoi d'une modale de mise revérifie l'auteur et l'option (la v1 ajoutait une mise faite depuis une
  seconde modale à l'option de la première) ;
- réponses personnelles au tutoiement, montants au format français, messages en composants v2 (le
  créateur est mentionné, sans notification, au lieu de son pseudo en pied d'embed) ;
- le résultat d'une estimation ne répète plus la bonne réponse (« La réponse correcte était… » suivait
  « La bonne réponse était… ») ; un pari résolu garde son titre d'ouverture, sans boutons, comme en
  v1 quand il n'avait pas été clos avant ;
- un pari ouvert à la bascule garde son message v1 figé (boutons actifs, résultat publié).

Écarts assumés de la communauté (P3c, détail dans [communaute.md](communaute.md)) :

- les salons (`*_CHANNEL_ID`) passent dans `instance.toml`, les heures et durées codées en dur (ou en
  cron dans le `.env`) dans des réglages propres à la v2 : `reminders.maxDaysAhead`,
  `reminders.keepSentDays`, `week.maxDays`, `randomizabaise.shinyOdds`, `cotd.hour`, `advent.hour` ;
- dates en heure de Paris (`/rappel`, `/week`, `/birthday list`) ; une date qui n'existe pas est
  refusée par `/week` (la v1 glissait le 31/02 au 3 mars) ;
- un refus de `/rappel` se dit en privé (la v1 le publiait dans la réponse différée) ;
- vœux, saints et case de l'Avent manqués pendant un arrêt partent au démarrage, le jour même (les
  cases de l'Avent des jours précédents aussi, après le premier passage connu) ; un
  envoi raté est retenté (la v1 perdait la journée) ; `/cotd` répond même quand le site est en panne ;
- `/poll` sans option refuse au lieu de rester sans réponse ; au-delà de dix lignes, les sondages sont
  numérotés 🇦…🇯 (la v1 écrivait « undefined ») ;
- un ship shiny demande trois membres (la v1 écrivait « <@undefined> ») ; le tirage est uniforme ;
- `/mesrappels liste` coupe une longue liste avec « … et N autres » (la v1 échouait au-delà de 25
  rappels) ; un MP de rappel refusé pour de bon (4xx) n'est pas relancé ; une tâche de calendrier
  rejouée ne reposte pas un message ou un fil de l'Avent déjà là ;
- messages en composants v2 ; les réponses personnelles déjà au tutoiement en v1 le restent ; le
  calendrier de l'Avent n'a ni catégorie ni image (aucune en v1), ses questions vivent dans
  `pcr_core::advent`.

Écarts assumés de l'administration et du salon (P3d, détail dans [administration.md](administration.md)
et [communaute.md](communaute.md)) :

- `/admin purge-membre` ne vérifie pas les droits avant de lire un salon : un salon illisible est cité
  comme ignoré (une fois, avec ses fils), une suppression refusée est comptée « impossible » ; les
  messages récents partent par lots d'une page ; le journal donne les totaux, et les attentes de
  Discord se mesurent à la durée des requêtes (twilight ne les annonce pas) ;
- `/admin purge` : `nombre` est un entier (la v1 acceptait un décimal, arrondi vers le bas) ;
- `/admin restart` s'arrête proprement (la v1 sortait du processus) ;
- `/color` ne supprime l'ancien rôle de couleur que si plus personne ne le porte ;
- les liens ne sont réécrits que dans les messages du serveur (la v1 échouait à supprimer l'original
  d'un MP) ; la traduction s'affiche en composants v2 (l'auteur en lien, la langue en pied) ;
- réactions comptées sur tous les messages (la v1 ne voyait que ceux arrivés depuis son démarrage) ;
  une session vocale à cheval sur le 1er janvier n'est pas mesurée (comme en v1) ;
- les rôles d'arrivée lisent les invitations à chaque connexion ; le rôle des membres temporaires et
  son invitation passent dans `instance.toml` ; les rôles du Charme Chroma (`guildMemberUpdate`)
  suivent le rôle Pokémon (P5h) : la gateway ne donnant que l'état nouveau, le bot garde en cache les
  rôles surveillés de chacun, relus au démarrage ;
- `/version` garde le texte de la v1 et ajoute le commit, l'environnement et l'état de la base.

## 2. Pokémon : actions v1 → emplacement v2

Les règles ne changent pas ; `/pk` disparaît au profit du Centre Pokémon, de `/pokemon`, de `/pokedex` et du clic droit (plan, section 4 bis).

- [x] `/pk pokedex [membre]` — Affiche la collection de Pokémon d'un dresseur → **/pokedex ; Centre › Pokédex ; clic droit › Pokédex** (P4e ; Centre › Pokédex, P4f)
- [x] `/pk boite [pokemon] [membre]` — Tes Pokémon un par un : sexe, ball, date, fertilité → **Mon aventure › Boîte** (P4f ; `/pokemon membre:` ou clic droit › Aventure pour un autre dresseur)
- [x] `/pk doublons [membre] [pokemon] [evolutions]` — Les doublons d'un dresseur, ou qui a une espèce en double → **Mon aventure › Doublons**
- [x] `/pk info pokemon` — Fiche d'un Pokémon : type, rareté, difficulté, sexes et lignée évolutive → **/pokedex <espèce>**
- [x] `/pk classement` — Classement des meilleurs dresseurs → **Centre › Pokédex › Classement** (bouton « 🏆 Classement » du Pokédex)
- [x] `/pk evolution espece [individu]` — Fait évoluer un de tes Pokémon en sacrifiant d'autres exemplaires → **Fiche individu › Évoluer** (P5c), et `/evolution` (2.1.4)
- [x] `/pk echange [membre] [je_donne] [mon_individu] [je_recois]` — Propose un échange : Pokémon, points ou objets → **Centre › Échanges ; fiche individu ; clic droit › Échanger**
- [x] `/pk comparer [membre] [pokemon] [evolutions]` — Les échanges qui complètent le Pokédex des deux dresseurs → **Clic droit › Comparer**
- [x] `/pk oeuf pondre parent1 parent2` — Un mâle et une femelle d'une famille à bébé — Métamorph remplace l'un des deux → **Fiche individu › Pondre**
- [x] `/pk oeuf voir` — Où en est ton œuf → **Mon aventure › Œuf**
- [x] `/pk revendre pokemon espece [individu] [quantite]` — Revend des Pokémon — un de chaque espèce est toujours conservé → **Fiche individu / Doublons › Revendre** (P5a : un individu depuis sa fiche ; P5e : le lot depuis Doublons)
- [x] `/pk revendre objet objet [quantite]` — Revend un objet de ton inventaire → **Sac › Revendre**
- [x] `/pk verrou espece individu` — Verrouille ou déverrouille un de tes Pokémon : verrouillé, il ne part jamais → **Fiche individu › Verrouiller**
- [x] `/pk renommer espece individu [surnom]` — Donne un surnom à un de tes Pokémon, ou retire-le → **Fiche individu › Renommer**
- [x] `/pk inventaire [membre]` — Affiche les objets que tu as trouvés → **Mon aventure › Sac**
- [x] `/pk loterie` — Tente ta chance : un tirage par jour, un lot ou rien → **Centre › Loterie ; Mon aventure › Tenter** (bouton « 🎰 Loterie » des deux)
- [x] `/pk safari` — Paie l'entrée du parc safari : 25 actions gratuites et des raretés boostées → **Centre › 🏕️ Parc safari** (P5g)
- [x] `/pk vitrine voir [membre]` — Ta vitrine, ou celle d'un autre dresseur → **Mon aventure › Vitrine ; clic droit › Vitrine** (P5h)
- [x] `/pk vitrine ajouter espece individu [place]` — Expose un de tes Pokémon dans ta vitrine, ou change sa place → **Fiche individu › Vitrine** (P5h ; la place se change dans la vitrine, ⬅️ ➡️)
- [x] `/pk vitrine retirer pokemon` — Retire un Pokémon de ta vitrine → **Mon aventure › Vitrine** (P5h ; et la fiche)
- [x] `/pk starter [pokemon]` — Ton starter de génération : choix et récompenses → **Mon aventure › Starter** (P5b)
- [x] `/pk boutique [ball] [quantite]` — Boutique des balls spéciales : catalogue et achat → **Centre › Boutique**
- [x] `/pk pecher [canne]` — Lance ta ligne : un Pokémon rien que pour toi → **Centre › Pêcher** (P5b)
- [x] `/pk zarbis [membre]` — Les lettres de Zarbi réunies et celles qui manquent → **/zarbis [membre]**, et /pokedex Zarbi (lettres)
- [x] `/pk web` — Le lien du site PokéPCR : capture, parc safari, boîte PC… → **Bouton Site ↗** (Centre et Mon aventure)
- [x] `/zarbi texte` — Écris un message en Zarbi, avec les lettres que tu as réunies → **inchangée** (P5h)

Écarts assumés des apparitions (P4b, détail dans [pokemon/capture.md](pokemon/capture.md)) :

- plus de verrou `spawning` : la revendication, la fuite du Pokémon en place et la naissance du
  suivant tiennent dans une transaction de l'écrivain unique, et le message part après le commit (worker
  des messages publics). Un redémarrage au mauvais moment ne perd plus l'annonce (elle part au retour)
  et ne laisse plus d'apparition sans message à nettoyer au démarrage ;
- un Pokémon dont le message a disparu (constaté à sa réécriture suivante) s'enfuit au balayage d'après
  (la v1 ne le vérifiait qu'au démarrage) ; une annonce qui n'a jamais pu être postée (salon perdu)
  attend son échéance, au lieu d'en faire renaître une à chaque message ; une apparition v1 sans échéance en reçoit une au premier
  balayage, d'après sa rareté ;
- l'annonce est un conteneur (composants v2) reconstruit depuis la base : le texte de l'administrateur
  et la mention des rôles vivent dans `pokemon_spawns` (`announcement`, `pings_role`) au lieu du
  message, les rubriques de l'embed deviennent des lignes, les prix des boutons suivent la config à
  chaque réécriture, et la mention disparaît à la fin comme le contenu v1. Un Pokémon apparu en v1 et
  encore là à la bascule garde son message v1, qui n'est plus réécrit (comme un pari) ;
- le salon, le rôle des dresseurs et ceux du Charme Chroma passent dans `instance.toml`
  (`pokemon_channel_id`, `pokemon_role_id`, `[discord.shiny_charm_role_ids]`) ; les messages privés
  ne comptent pas pour les apparitions, comme en v1 ;
- `/admin pokespawn` : plus de refus « un spawn est déjà en cours de création » (il n'y a plus de
  verrou) ; sans salon, le refus nomme `pokemon_channel_id` (la clé d'`instance.toml`) au lieu de
  `POKEMON_CHANNEL_ID` ; l'annonce est limitée à 1 000 caractères (un message en composants v2 en tient 4 000) ;
  une saisie qui n'est pas un numéro d'espèce (l'autocomplétion en donne un) est « Espèce inconnue » ;
  un tirage sans espèce possible est refusé au lieu d'annoncer un succès sans rien faire apparaître ;
- fiche « Infos » : une lecture ratée de la collection omet ses pastilles au lieu d'annoncer zéro ; la
  légende 🥚 ne cite plus `/pk oeuf pondre` (« Ne sort que d'un œuf, pondu par un couple de parents. ») ;

Écarts assumés des lancers (P4c, détail dans [pokemon/capture.md](pokemon/capture.md)) :

- plus de remboursement : paiement, tirage, capture, individu, Charme Chroma et apparition suivante
  tiennent dans une transaction de l'écrivain unique. Un dresseur battu de peu ne paie rien et lit
  « 💨 Ce Pokémon n'est plus là ! » (la v1 débitait puis remboursait : « Trop tard… », lignes `VOID`,
  gardées dans l'historique et toujours exclues du prix de la Master Ball) ;
- le délai entre deux lancers reste un anti-spam en mémoire, commun à Discord et au site, mais ne
  vaut plus que sur l'apparition publique visée : il repart de zéro à chaque nouvelle apparition et
  ne s'applique pas aux rencontres réservées (pêche, mue) ; le panneau
  ouvert de chaque dresseur aussi (un cache : au pire un panneau de trop survit à un redémarrage) ;
- le tirage part sans attendre l'accusé de Discord, comme en v1 ;
- les panneaux de lancer restent des messages classiques (texte et boutons) : un refus qui croise une
  capture ne réécrit que le texte, sans ressusciter les boutons ;
- les points d'un lancer entrent au journal sous la source `throw` ;
- un record de capture « la plus rapide » à un délai négatif (horloge décalée) est ignoré, comme en
  v1 ;
- les récompenses de starter qui suivaient chaque arrivée en boîte arrivent avec le starter (P5) ;
- le Charme Chroma est donné et annoncé à la capture qui complète un Pokédex ; le rattrapage au
  démarrage (une transaction par dresseur) et les rôles du charme suivent en P5h.

Écarts assumés des objets (P4d, détail dans [pokemon/objets.md](pokemon/objets.md)) :

- l'objet tenu, sa vente d'office ou son amélioration (la Super Canne de trop devient la Méga Canne)
  et l'objet lâché tiennent dans la transaction de la capture, de la fuite ou du ramassage : un
  crédit qui échoue annule tout (la v1 reposait l'objet au sol, ou gardait la ball au-delà de la
  limite quand les points ne passaient pas) ;
- le journal des objets n'a plus de ligne à zéro : une vente d'office entre au journal des points
  (source `overflow`), une amélioration au journal des objets (`amelioration:<source>`) ;
- sans salon des apparitions, un objet qui serait tombé revient au capteur, et un fuyard l'emporte
  (la v1 écrivait un objet perdu, et sa réponse disait « Il a lâché ») ;
- « Ramasser » réécrit le message public (composants v2) ; la vente d'office se dit en privé, à la
  suite ; un message raté se rattrape par le worker des messages publics.

Écarts assumés du Pokédex (P4e, détail dans [pokemon/README.md](pokemon/README.md)) :

- une commande, `/pokedex [espece] [membre]`, et le clic droit › Pokédex sur un membre remplacent
  `/pk pokedex`, `/pk info`, `/pk classement` et `/pk zarbis`. Le panneau garde les filtres, les
  pages et leurs textes ; ses boutons deviennent `pk:dex…` ;
- le classement s'ouvre depuis le Pokédex, dans un panneau privé à part (la v1 le publiait dans le
  salon) ; un dresseur que Discord ne retrouve plus y est désigné par sa mention,
  comme dans `/classement` (la v1 : « Inconnu ») ; à égalité parfaite, l'identifiant départage ;
- le Pokédex et le classement ne comptent que les espèces des générations ouvertes : une génération
  refermée sort de la progression, du compte des shiny et du total des captures, dans les deux (la v1
  les comptait encore, jusqu'à « 152/151 espèces ») ;
- les lettres de Zarbi suivent la fiche de `/pokedex espece:Zarbi` (le Pokédex n'a plus de place
  pour leur bouton : cinq rangées, dont quatre de menus) ;
- avec `membre`, la fiche d'une espèce se lit dans la collection de ce dresseur, qu'elle nomme, à la
  troisième personne (« Son Pokédex », « Dans sa boîte ») ; une espèce se tape par son numéro
  (l'autocomplétion) ou son nom entier (la v1 : le numéro seul) ;
- le dresseur affiché est nommé par son pseudo sur le serveur (la v1 : son nom de compte) ; le Pokédex
  garde l'embed à trois colonnes de la v1 ; le classement s'ouvre de son bouton « 🏆 Classement »
  dans un panneau privé à part (un message ne passe pas d'un embed aux composants v2).

Écarts assumés de Mon aventure et du Centre (P4f, détail dans [pokemon/README.md](pokemon/README.md)) :

- le **Centre Pokémon** est propre à la v2 : un message permanent du salon du Centre
  (`pokemon_center_channel_id`, nouvelle clé d'`instance.toml`), dont le salon des apparitions devient
  un fil. Le bot le poste au démarrage s'il manque, le réécrit à chaque version (`public_messages`,
  type `center`) et le reposte aussitôt s'il est supprimé ;
- `/pokemon [membre]` et le clic droit › Aventure remplacent `/pk boite`, `/pk verrou`,
  `/pk renommer`, `/pk inventaire` et `/pk web`. L'aventure d'un autre dresseur se lit sans les
  boutons du verrou et du surnom ; le lien du site n'est montré qu'à soi ;
- la boîte choisit son espèce dans une fenêtre de saisie (nom ou numéro, « ❌ Pokémon inconnu. »
  sinon) au lieu de l'autocomplétion ; un menu ouvre la fiche d'un Pokémon de la page, d'où l'on
  verrouille ou renomme sans retaper l'espèce et le numéro. Le pied de la boîte ne renvoie plus à
  `/pk verrou` ni aux `#numéro` des commandes ; la réponse du verrou et du surnom (textes v1) suit
  la fiche redessinée ;
- le surnom se saisit dans une fenêtre limitée à `pokemon.pc.nicknameLength` caractères (la v1
  acceptait 24 caractères puis rognait : « ✂️ Rogné à… » ne sert plus qu'à une saisie du site) ; il
  est échappé dans la réponse comme dans la boîte ;
- `/pk web` devient un bouton qui ouvre le site : le rôle du site se vérifie à la connexion (P6), plus
  avant (« ❌ Le site est réservé aux membres qui ont le rôle… ») ;
- le sac garde ses textes ; ses nombres sont au format français, et un objet du catalogue sans
  description n'affiche plus « *Objet retiré du catalogue.* ».

Écarts assumés de la revente, de la loterie et de la boutique (P5a, détail dans
[pokemon/revente.md](pokemon/revente.md), [pokemon/loterie.md](pokemon/loterie.md) et
[pokemon/boutique.md](pokemon/boutique.md)) :

- une transaction par action : la vente (retrait, crédit, journal), le tirage (revendication, lot,
  journal) et l'achat (plafond, quota, débit, livraison, journal). Plus de compensation après coup
  (Pokémon rendus, tirage rendu, balls remboursées) ni d'achat partiel : une panne annule tout, sans
  rien débiter ni consommer la journée ;
- le jour de la loterie et du quota de la boutique est celui de Paris : tous deux repartent à minuit,
  heure de Paris (la v1 : minuit UTC) ; le refus du quota dit « Le compteur repart à minuit. » ;
- un Pokémon se revend depuis sa fiche, son prix sur le bouton, après une confirmation (la commande
  se tapait, un bouton se clique) ; le refus d'un verrouillé renvoie à sa fiche au lieu de
  `/pk verrou`. Un objet se revend depuis le Sac (menu, puis la quantité dans une fenêtre) ; la
  boutique achète par bouton, la quantité dans une fenêtre. La réponse de la v1 suit le panneau
  redessiné ;
- le rappel de `/solde` renvoie à `/pokemon` › Loterie au lieu de `/pk loterie` ; les nombres de la
  boutique, des refus et des ventes sont au format français ; l'effet d'une ball écrit ses
  multiplicateurs à la française (« ×1,5 ») ;
- les points d'une vente et d'un achat entrent au journal sous les sources `sell` et `shop`.

Écarts assumés de la pêche et du starter (P5b, détail dans [pokemon/peche.md](pokemon/peche.md) et
[pokemon/starter.md](pokemon/starter.md)) :

- une transaction par action : le lancer de ligne (Canne de base, touche enfuie rangée, débit, touche)
  et le choix du starter (revendication, stade 1, paliers rattrapés, Charme Chroma). Plus de
  remboursement ni de choix retiré après coup ; une panne n'écrit rien ;
- les paliers de starter se vérifient dans la transaction de chaque capture, à côté du Charme Chroma,
  et s'annoncent après le commit (la v1 les vérifiait en tâche de fond après chaque crédit) ; le
  rattrapage du démarrage donne aussi le Charme Chroma que ses récompenses complètent ;
- la Canne de base arrive au premier lancer : le panneau la compte comme possédée sans rien écrire
  (la v1 l'écrivait à la première lecture des cannes) ;
- la pêche est un panneau du Centre (un bouton par canne possédée, « Reprendre ma touche ») ; la
  touche est un message privé classique, texte et rangée de balls des panneaux de lancer, dont le
  compte à rebours se tient à jour (`<t:…:R>`, la v1 figeait les secondes) ; une touche déjà là
  est remise sous les yeux avec le refus ;
- le starter se choisit depuis Mon aventure, un bouton par starter puis la confirmation
  (`pk:st` · `pk:stp` · `pk:sto` remplacent `poke_starter_ok` · `poke_starter_no`) ; « Annuler »
  revient au panneau ;
- les points d'un lancer de ligne entrent au journal sous la source `fishing`.

Écarts assumés de l'évolution (P5c, détail dans [pokemon/README.md](pokemon/README.md#commandes)) :

- une transaction par évolution : l'individu change d'espèce, puis sacrifices, Métamorph, objet,
  points, journal, paliers de starter et Charme Chroma ; un refus ou une panne n'écrit rien (la v1
  réservait puis rendait chaque étape) ;
- l'évolution part toujours d'un individu désigné, depuis sa fiche : plus de choix par le bot de
  celui qui évolue (ni « le moins précieux », ni « un reçu en échange d'abord ») ; les sacrifices,
  eux, restent choisis par le bot dans le même ordre ;
- l'écran remplace la fiche, avec un retour ; le choix de la forme et la confirmation d'un verrouillé
  le remplacent à leur tour, et la réussite redessine la fiche sous sa nouvelle forme, suivie du
  message de la v1 ;
- une évolution peut compléter un palier de starter ou un Charme Chroma, annoncés après le commit ;
- les points d'une évolution entrent au journal sous la source `evolution`, et les compteurs de
  l'année (`evolutions`, `duplicates_spent`, `evolution_points`) sont tenus.

Écarts assumés des œufs (P5d, détail dans [pokemon/oeufs.md](pokemon/oeufs.md)) :

- une transaction par ponte (refus, deux parents stériles, l'œuf) et par éclosion (l'œuf, le bébé,
  paliers de starter et Charme Chroma) ; les annonces partent après le commit ;
- la ponte part de la fiche d'un parent : le second se choisit dans un menu de ses partenaires
  possibles, groupés (espèce, variante, sexe), et le plus récent du groupe pond — plus de `#numéro` ;
- le quota du jour repart à minuit heure de Paris, plus à minuit UTC ;
- l'éclosion s'annonce en texte dans le salon des apparitions, sans l'image de l'embed v1.

Écarts assumés des doublons (P5e, détail dans [pokemon/README.md](pokemon/README.md#commandes)) :

- « qui a cette espèce en double » s'ouvre depuis la fiche de `/pokedex <espèce>` ; l'option
  `membre` + `pokemon` (les doublons d'une espèce chez un seul dresseur) disparaît : sa liste de
  doublons le dit ;
- la réserve d'évolution se bascule d'un bouton, sur la liste ouverte ;
- la revente en lot choisit l'espèce dans un menu de ses doublons revendables, et la quantité dans
  une fenêtre.

Écarts assumés de la comparaison (P5e) :

- `membre` devient clic droit › Comparer, « avec qui échanger » un bouton sous ses doublons (avec un
  menu qui ouvre la comparaison), `pokemon` un bouton sous la fiche de `/pokedex <espèce>` ;
- la bascule de la réserve reste affichée même sans échange possible.

Écarts assumés des échanges, première partie (P5f) :

- le message d'une offre est un panneau réécrit d'après la base (worker des messages publics) : une
  offre conclue, expirée ou échouée se relit juste après un redémarrage, sans réparation à part ;
- l'acceptation vérifie tout puis écrit tout dans une transaction : plus de retrait, livraison et
  compensation en cascade, et une panne ne laisse ni objet perdu ni offre à moitié conclue ;
- le message d'une offre échouée dit « Un des deux côtés n'était plus disponible » ; le détail
  chiffré (« tu en as 1, il en faut 2 ») part en privé à celui qui a cliqué ;
- « Proposer cet échange » publie par le worker : l'offre existe dès le clic, et un salon où le bot
  ne peut pas écrire la laisse sans message jusqu'à son échéance ;
- se comparer à soi n'est plus possible, donc ni s'échanger un Pokémon à soi-même par là.

Écarts assumés des échanges, seconde partie (P5f) :

- `/pk echange` et ses options disparaissent : le brouillon est la seule porte (Centre › 🤝 Échanges,
  fiche › 🤝 Échanger, clic droit › Échanger, « Contre-offre ») ; son menu de membre choisit ou retire
  le destinataire, au lieu de l'option `membre` ;
- une recherche du brouillon filtre sans accents ni ponctuation, comme celle des espèces ;
- « Proposer » fait tout dans une transaction : l'offre contrée se ferme avec la naissance de la
  contre-offre, et un doublon laisse les deux intactes (la v1 rouvrait l'offre contrée après coup) ;
- un individu désigné qui n'est pas (ou plus) chez son dresseur a son propre refus, avec son numéro.

Écarts assumés du parc safari (P5g, détail dans [pokemon/safari.md](pokemon/safari.md)) :

- `/pk safari` devient le bouton 🏕️ Parc safari du Centre : mêmes réponses (reprise, parc offert,
  refus chiffré, confirmation), jamais de débit avant le clic qui paie ;
- l'entrée payante, la visite et son débit tiennent dans une transaction : plus de remboursement des
  points ni de restitution du ticket après coup, ni de phrase « t'ont été rendus » ;
- une action (capture, journal, Pokémon suivant, fin de visite) tient dans une transaction : une
  capture n'est plus enregistrée sans sa ligne au bilan ;
- le message du parc, le direct et le bilan partagé sont des panneaux réécrits par le worker des
  messages publics : plus de minuteur de rafraîchissement en mémoire (`liveRefreshMs`, `liveSettleMs`
  ne servent plus), le worker fond une salve de clics en une réécriture et rattrape après un
  redémarrage ; le bilan partagé est le même message que le direct (type `safari_live`) ;
- partager le bilan ou le direct vérifie que le bot peut **écrire** dans le salon (« Je ne peux pas
  publier dans #salon. ») ; le message part après le commit, et un message disparu (supprimé, salon
  perdu) rend la visite partageable à nouveau, depuis le salon du clic ;
- le bilan est signé du nom d'affichage Discord du membre et de son avatar de compte ;
- la pause des apparitions se pose avec l'ouverture du parc, sans attendre que son message soit
  posté (le worker le reprend jusqu'à ce qu'il passe) ;
- le tirage horaire est revendiqué par heure de Paris dans `job_runs` : un redémarrage ne tire pas
  deux fois la même heure ; le balayage tourne toutes les 5 minutes.

Écarts assumés de la vitrine et de `/zarbi` (P5h) :

- `/pk vitrine` devient Mon aventure › 🏆 Vitrine (celle du dresseur regardé) et clic droit ›
  Vitrine ; un Pokémon s'expose ou se retire depuis sa fiche (🏆 Exposer), et sa vitrine se range
  par un menu : le Pokémon choisi avance, recule ou sort. La vitrine vide cite la fiche au lieu de
  `/pk vitrine ajouter` ;
- ajouter un Pokémon à une place donnée tient dans une transaction (la v1 l'ajoutait au bout, puis
  le déplaçait) ;
- la vitrine montrée dans le salon a pour titre « Vitrine de *pseudo* » (une mention n'a pas sa
  place dans un titre) ; la garde vérifie aussi le droit de joindre un fichier, sans lequel l'image
  ne partirait pas ; un envoi refusé à coup sûr (4xx) rend la revendication, comme en v1 ;
- l'image est celle de la v1 (cases de `showcase.imageCell`, trois par ligne, la dernière centrée ;
  lettres de Zarbi sur la pierre) ; les illustrations réduites restent en cache (200), téléchargées
  par le même client HTTP que le reste du bot.

Écarts assumés de l'ouverture des générations et du bilan de saison (P5h) :

- les embeds deviennent des encadrés (composants v2) : un message n'y tient que 4 000 caractères de
  texte, et c'est cette limite que l'ajustement des podiums fait respecter (au lieu de 25 champs de
  1 024 et 6 000 au total) ;
- le bilan est un message public (`season_recap`) écrit dans la transaction qui clôt la saison, puis
  relu dans ses statistiques enregistrées : le worker le réessaie sans jamais le doubler. Le bail
  d'envoi et les réessais d'écriture après l'envoi (`recordRetries`, `recordRetryDelayMs`)
  disparaissent ; l'attente après une lecture ratée (`retryMinutes`) reste ;
- l'annonce d'une génération reste « au mieux », comme en v1 : revendiquée avant l'envoi, elle ne
  se répète pas si l'envoi échoue (jamais deux annonces, quitte à n'en faire aucune) ;
- l'annonce d'une génération cite les boutons qui remplacent les commandes `/pk` (Pondre sur la fiche
  d'un parent, Centre › 🎣 Pêcher, Centre › 🛒 Boutique, Mon aventure › 🌱 Starter) ;
- la chance aux objets ne compte plus l'exemplaire vendu d'office au-delà d'une limite de détention
  (la v2 ne l'écrit pas dans le journal des objets) ; les échanges ne comptent que les offres
  acceptées, comme en v1 (une offre ouverte close par une contre-offre ne compte qu'une fois).

## 3. Administration (`/admin`)

- [x] `/admin points cible montant` — Donne (ou retire) des points à un dresseur ou à tout un rôle
- [x] `/admin item cible objet [quantite]` — Donne (ou retire) un objet à un dresseur ou à tout un rôle (un rôle est servi en une transaction : une panne n'en sert aucun, et la ligne « N échec(s) » de la v1 disparaît)
- [x] `/admin config cle valeur` — Modifie un réglage du bot, appliqué immédiatement
- [x] `/admin config-voir [cle]` — Affiche un réglage — ou une branche entière — et sa valeur par défaut
- [x] `/admin poids [table]` — Convertit les poids de tirage en probabilités réelles (P4a : composants v2, un tableau se poursuit dans un bloc « suite » quand le message dépasse 4 000 caractères, au lieu d'un champ de 1 024)
- [x] `/admin potcommun [simulation]` — Déclenche un pot commun immédiatement, ou simule le prochain (montants et taux au format français : « 2,5 % » au lieu de « 2.5 % »)
- [x] `/admin purge [lien] [nombre]` — Supprime des messages
- [x] `/admin purge-membre id` — Supprime tous les messages d'un membre sur le serveur, bilan en MP
- [x] `/admin pokespawn [espece] [shiny] [annonce] [ping]` — Déclenche l'apparition d'un Pokémon (événements) (voir les écarts des apparitions, section 2)
- [x] `/admin safarispawn [joueur] [pause]` — Ouvre un parc safari (événement public, ou offert à un dresseur) (P5g)
- [x] `/admin saison` — Aperçu du bilan de la saison en cours (rien n'est publié ni enregistré) (P5h)
- [x] `/admin restart` — Redémarre le bot
- [x] `/admin recap-annuel apercu` — **nouveau** : aperçu du récap annuel (P7)

## 4. Identifiants de composants (`custom_id`) v1

Ceux posés sur des **messages publics** restent décodables en v2 (grammaire `action|arg|…`) :
spawn, objet au sol, offre d'échange, parc et partage safari, partage de vitrine, paris, rappel,
traduction. Ceux des panneaux éphémères sont remplacés par les panneaux `pk:` et répondent
« panneau expiré ».

- [x] `tweet_translate` (`tweet_translate|<tweet>`, inchangé)
- [x] `rappel` (`rappel|<ms>|<message encodé>` de la v1 ; la v2 renvoie au rappel d'origine, `rappel|<ms>|#<id>`, quand le message ne tient pas dans les 100 caractères d'un `custom_id`)
- [x] `bet_estimate_join` · `bet_estimate_modal` · `bet_estimate_resolve_submit` · `bet_join` · `bet_modal` · `bet_resolve_modal` · `bet_resolve_select` (`pcr_core::bets::Action` ; le message du pari que la v1 ajoutait aux deux derniers est ignoré)
- [x] `poke_owned` (`poke_owned|<apparition>` : la fiche de l'espèce, P4b ; `pcr_core::pokemon::spawn::Button`)
- [x] `poke_throw` · `poke_special` (`pcr_core::pokemon::spawn::Button`, P4c)
- [x] `poke_rethrow` · `poke_master_cancel` (panneaux de lancer, `pcr_core::pokemon::throw::Button`, P4c ; gardés pour les panneaux ouverts à la bascule)
- [x] `poke_drop` (`poke_drop|<objet>`, P4d ; `pcr_core::pokemon::drop::Button`)
- [x] `poke_dex` · `poke_dexf` · `poke_dexs` · `poke_dext` (panneaux éphémères du Pokédex, remplacés par `pk:dex` · `pk:dext` · `pk:dexs`, plus `pk:dexr` pour le classement et `pk:dexz` pour les lettres de Zarbi, `pcr_core::pokemon::dex::Button`, P4e ; les panneaux v1 répondent « panneau expiré »)
- [x] `poke_box` (boîte éphémère, remplacée par `pk:box` · `pk:boxi` · `pk:boxf`, la fiche d'un Pokémon par `pk:lock` · `pk:nick`, Mon aventure par `pk:adv` · `pk:bag` · `pk:advd`, le Centre par `pk:hub`, P4f ; les panneaux v1 répondent « panneau expiré »)
- [x] `poke_evo` · `poke_evo_cancel` · `poke_evo_pick` (réponses éphémères de `/pk evolution`, remplacées par `pk:evo` · `pk:evox` · `pk:evon` depuis la fiche, P5c)
- [x] `poke_starter_ok` · `poke_starter_no` (confirmation éphémère du starter, remplacée par `pk:st` · `pk:stp` · `pk:sto`, P5b ; la pêche ouvre ses panneaux par `pk:hub|fish`, `pk:fishc` · `pk:fishr`)
- [x] `poke_trade_accept` · `poke_trade_decline` · `poke_trade_cancel` · `poke_trade_counter` · `poke_trade_pick` (message public d'une offre et menu privé du destinataire, `pcr_core::pokemon::trades::Button`, P5f ; « Proposer cet échange » de la comparaison : `pk:cmpo`)
- [x] `poke_td_back` · `poke_td_cancel` · `poke_td_find` · `poke_td_go` · `poke_td_ind` · `poke_td_kind` · `poke_td_pick` · `poke_td_pts` · `poke_td_side` (brouillon privé, remplacé par `pk:tds` · `pk:tdb` · `pk:tdg` · `pk:tdc` · `pk:tdk` · `pk:tdp` · `pk:tdi` · `pk:tdu` · `pk:tdpts` · `pk:tdf`, et `pk:tdx` depuis la fiche, `pk:hub|trade` depuis le Centre, `pcr_core::pokemon::trades::draft::Button`, P5f ; les brouillons de la v1 répondent « panneau expiré »)
- [x] `poke_cmp` · `poke_cmpg` · `poke_cmpgo` · `poke_cmpn` · `poke_cmpr` · `poke_cmpt` · `poke_dup` · `poke_dupr` · `poke_dupsp` · `poke_dupspr` (panneaux éphémères de la comparaison et des doublons, remplacés par `pk:cmp…` et `pk:dup…`, P5e ; les panneaux v1 répondent « panneau expiré »)
- [x] `poke_safari_bait` · `poke_safari_ball` · `poke_safari_cancel` · `poke_safari_enter` · `poke_safari_flee` · `poke_safari_gens` · `poke_safari_go` · `poke_safari_live` · `poke_safari_share` (inchangés, `pcr_core::pokemon::safari::Button`, P5g ; tout vit en base, ils répondent encore après la bascule ; le Centre ouvre l'entrée par `pk:hub|safari`)
- [x] `poke_showcase_share` (inchangé, `pcr_core::pokemon::showcase::Button::Share`, P5h ; les autres boutons de la vitrine sont des `pk:vit…`)

## 5. Minuteurs (désormais en heure de Paris, rattrapés via `job_runs`)

Tâches de calendrier : `pcr_app::jobs` (échéance quotidienne ou annuelle, rattrapée au démarrage tant que
sa période dure). Balayages (chaque minute, chaque heure) : boucles idempotentes par l'état en base.

- [x] Calendrier de l'Avent (`ADVENT_CRON_TIMER`, 1er–24 décembre ; heure `advent.hour`, rattrapée au démarrage, jours manqués compris)
- [x] Saints et fêtes du jour (`COTD_CRON_TIMER` ; heure `cotd.hour`, retentés si le site ne répond pas)
- [x] Rappels échus envoyés en MP (chaque minute) ; purge des rappels envoyés depuis plus de 7 jours (`reminders.keepSentDays`)
- [x] Fuite des Pokémon (chaque minute ; aussi celle d'un Pokémon dont le message a disparu, et l'échéance d'une apparition v1 qui n'en avait pas)
- [x] Réparation des messages publics (toutes les 5 min, et au démarrage ; worker P2e, rendus par type avec leurs fonctionnalités) : lignes `public_messages` en retard dont `changed_at` tombe dans `repairWindowHours`, passé `repairGraceSeconds` (les vieux messages v1 restés sans fin n'y entrent pas)
- [x] Éclosion des œufs (chaque minute)
- [x] Ouverture des générations + récap de saison (chaque minute ; P5h, voir les écarts de la section 2)
- [x] Parc safari : balayage (toutes les 5 min) + tirage horaire (revendiqué par heure de Paris dans `job_runs`)
- [x] Pot commun (échéance hebdomadaire, vérifiée chaque heure et au démarrage ; revendiquée dans la transaction du pot)
- [x] Anniversaires (à `birthday.hour`, heure de Paris ; rattrapés au démarrage dans la journée)
- [x] Au démarrage : message des rôles, annonce de version, nettoyage `voice_time` (à chaque connexion, avec les membres alors en vocal)
- [x] **Nouveau** : bascule de la base de stats au 1er janvier (chaque compteur va au fichier de l'année de Paris où il a eu lieu)
- [x] **Nouveau** : récap annuel (le 1er janvier à `annualRecap.hour`, revendiqué par année dans `job_runs` ; P7), avec son bouton « Mon récap » (chiffres personnels, en éphémère)
- [x] **Nouveau** : purge des sessions du site expirées (`web_sessions`, chaque heure ; P6a)

## 6. Routes web (formes JSON v1 conservées)

- [x] `GET /api/auth/login` · `GET /api/auth/callback` · `POST /api/auth/logout` (P6a)
- [x] `GET /api/health` (P6a)
- [x] `GET /api/me` (auth) (P6a)
- [x] `GET /api/species` (P6b)
- [x] `GET /api/catalogue` (P6b)
- [x] `GET /api/rules` (P6b ; `commands` vide : la v2 se joue par panneaux, sans `/pk` à lister)
- [x] `GET /api/species/:speciesId` (P6b)
- [x] `GET /api/me/lineage/:speciesId` (auth) (P6b)
- [x] `GET /api/users/:userId/pokedex` (auth) (P6b)
- [x] `GET /api/users/:userId/box` (auth) (P6b)
- [x] `GET /api/users/:userId/inventory` (auth) (P6b)
- [x] `GET /api/me/egg` (auth) (P6b)
- [x] `GET /api/me/egg/parents` (auth) (P6b)
- [x] `GET /api/species/:speciesId/evolution` (P6b)
- [x] `GET /api/spawn` (auth) (P6c)
- [x] `GET /api/safari` (auth) (P6d)
- [x] `GET /api/me/pc` (auth) (P6d)
- [x] `GET /api/me/pokemon?ids=` (auth) (P6b)
- [x] `POST /api/safari/enter` (auth, write) (P6d)
- [x] `POST /api/safari/buy` (auth, write) (P6d)
- [x] `POST /api/safari/action` (auth, write) (P6d)
- [x] `POST /api/safari/share` (auth, write) (P6d)
- [x] `POST /api/safari/live` (auth, write) (P6d)
- [x] `POST /api/me/pc/move` (auth, write) (P6d)
- [x] `POST /api/me/pc/move-many` (auth, write) (P6d)
- [x] `POST /api/me/pc/boxes/:box/move` (auth, write) (P6d)
- [x] `POST /api/me/pc/boxes/:box/name` (auth, write) (P6d)
- [x] `POST /api/me/pc/boxes/:box/archive` (auth, write) (P6d)
- [x] `POST /api/me/pokemon/:pokemonId/lock` (auth, write) (P6d)
- [x] `GET /api/users/:userId/showcase` (auth) (P6b)
- [x] `GET /api/trainers` (auth) (P6b)
- [x] `POST /api/me/showcase` (auth, write) (P6d)
- [x] `POST /api/me/showcase/order` (auth, write) (P6d)
- [x] `POST /api/me/pokemon/:pokemonId/nickname` (auth, write) (P6d)
- [x] `POST /api/spawn/throw` (auth, write) (P6c)
- [x] `POST /api/fishing/cast` (auth, write) (P6c)
- [x] `GET /api/shop` (auth) (P6b)
- [x] `POST /api/shop/buy` (auth, write) (P6d)
- [x] `POST /api/drops/:dropId/claim` (auth, write) (P6c)
- [x] `POST /api/me/sell` (auth, write) (P6d)
- [x] `POST /api/me/sell-item` (auth, write) (P6d)
- [x] `POST /api/me/evolve` (auth, write) (P6d)
- [x] `POST /api/me/eggs` (auth, write) (P6d)
- [x] `GET /api/admin/config` (auth, admin) (P6e)
- [x] `GET /api/admin/points` (auth, admin) (P6e)
- [x] `POST /api/admin/config` (auth, write, admin) (P6e)
- [x] Vues SPA : `/`, `/capture`, `/safari`, `/boite`, `/pokedex`, `/sac`, `/boutique`, `/oeuf`, `/vitrine`, `/dresseurs`, `/infos`, `/admin` (front v1 embarqué, P6a ; toutes leurs routes servies, P6e)
- [x] **Nouveau** : `GET /api/events` (SSE), polling conservé en secours (P6c)

Écarts assumés du socle du site (P6a, détail dans [api.md](api.md)) :
- Sessions en base (`web_sessions`, empreinte SHA-256 d'un jeton aléatoire) au lieu de jetons signés
  par `WEB_SESSION_SECRET` : plus de secret à garder ; une déconnexion ou une perte d'accès ferme la
  session côté serveur. Les sessions v1 ne survivent pas à la bascule : chacun se reconnecte une fois.
- Le bot v2 ne garde pas de cache des membres : l'accès accordé est retenu `web.accessCacheSeconds`
  (nouvelle clé, 60). Un membre privé du rôle garde le site au plus ce délai (immédiat en v1) ; le reste (502 si Discord ne répond
  pas, refus d'un membre parti retenu `web.accessDenialCacheSeconds`) est inchangé.
- Réglages : `instance.toml` (`[web] listen`, `public_url`) et `DISCORD_CLIENT_SECRET` dans
  l'environnement remplacent `WEB_PORT`, `WEB_HOST`, `WEB_BASE_URL` et `WEB_SESSION_SECRET`. Le site
  est embarqué dans le binaire et tourne toujours.
- `DISCORD_API_BASE` et `DISCORD_AUTHORIZE_URL` (faux Discord de dev) disparaissent : les tests
  remplacent Discord par le trait `pcr_web::discord::Discord`.
- Les redirections de connexion répondent `303` (`302` en v1) ; le navigateur suit de même.
- Pseudos et avatars des dresseurs (Dresseurs, vitrines) : l'annuaire du serveur est relu au plus
  toutes les `web.accessCacheSeconds` (cache du bot en v1). Un nouveau pseudo s'y voit après ce délai.
- Rangement du PC : chaque écriture tient dans une transaction, donc `move-many` répond toujours
  `skipped: 0` (un autre onglet ne peut plus déplacer un Pokémon en route) et « a bougé entre-temps »
  disparaît.
- Les refus du jeu (`409`, `ok: false`) arrivent au site sans la croix ❌ des réponses Discord, comme
  en v1 (qui l'ajoutait au moment de répondre sur Discord) ; les messages d'un lancer la gardent,
  comme en v1.
- Achat en boutique : une seule transaction, donc jamais partiel (`partial` toujours faux).
- Revente d'un groupe (`speciesId` sans `pokemonId`) : les normaux de l'espèce, comme `/pk revendre` ;
  un groupe shiny ou d'un sexe précis répond 400 (le site ne vend qu'à l'unité). La revente par lot
  vend chaque individu dans sa propre transaction ; une panne arrête le lot comme en v1.
- Évolution depuis le site : un individu (`pokemonId`) seulement ; un groupe répond 400 (le front
  envoie toujours l'individu). La ponte accepte, comme en v1, un individu ou un groupe pour chaque
  parent.
- Administration : `status` de `GET /api/admin/config` dit les surcharges en base écartées (le texte
  de `/admin config-voir`) au lieu d'un `config.json` illisible, et perd `exists` ; une écriture
  refusée ne cite plus l'état du fichier. Les pseudos de la courbe des points viennent de
  l'annuaire du serveur (l'identifiant pour un membre parti, comme en v1).
- Une visite du parc partagée depuis le site est signée de l'avatar de l'annuaire (64 px, 128 en v1),
  et du nom du compte Discord quand l'annuaire ne répond pas (le pseudo relu du serveur en v1).

## 7. Clés de configuration (`DEFAULTS` v1 → GameConfig)

Toutes déclarées dans `crates/pcr-core/src/config/` avec les défauts v1 (test d'égalité avec le
`DEFAULTS` v1). `migrate-v1` reprend `config.json` tel quel dans `config_overrides` (chemins v1) ; une
surcharge que GameConfig refuse est ignorée, journalisée et signalée par `/admin config-voir`. Écarts
assumés : les compteurs, prix, minutes et heures sont des entiers (les poids de tirage, chances,
multiplicateurs et `throwCooldownSeconds` restent fractionnaires) ; une saisie vide ou hexadécimale
n'est plus prise pour un nombre ; « Chemin interdit. » disparaît (aucune pollution de prototype
possible en Rust) ; `pokemon.generation` est plafonné à la dernière génération des données d'espèces
(`data/pokemon.json`, converti par `build.rs` en P4a), comme en v1. Propre à la v2 : `messagePoints.cooldownMinutes` (60), la carence entre
deux messages récompensés que la v1 codait en dur. La 3ᵉ génération, que la v1 n'a jamais eue, est propre à la v2 aussi :
`pokemon.generationOpenings.3`, `pokemon.spawn.evolutionOnly`, `pokemon.evolution.shed` (la mue de
Ningale), `pokemon.starters.choices.3`, les lignées 252, 255 et 258 de `starterLines`, et les objets
`dent_ocean`, `ecaille_ocean` et `charme_chroma_3`.

- [x] `messagePointsDistribution` (7) : `1`, `2`, `3`, `4`, `5`, `6`, `default`
- [x] `pokemon` (3) : `enabled`, `generation`, `starterLines`
- [x] `pokemon.generationOpenings` (1) : `2`
- [x] `pokemon.spawn` (19) : `messagesPerSpawn`, `minDelayMinutes`, `minDelayAfterEndMinutes`, `fleeAfterMinutes.min`, `fleeAfterMinutes.max`, `legendaryFleeMultiplier`, `shinyOdds`, `weightsByStage.1`, `weightsByStage.2`, `weightsByStage.3`, `veryRareWeight`, `legendaryWeight`, `generationBoost`, `speciesFactors.201`, `pingRarities`, `throwLogSize`, `heldItemChance`, `itemDropChance`, `embedRefreshMs`
- [x] `pokemon.capture` (43) : `globalMultiplier`, `minCatchRate`, `throwCooldownSeconds`, `balls.poke.label`, `balls.poke.emoji`, `balls.poke.sprite`, `balls.poke.price`, `balls.poke.multiplier`, `balls.super.label`, `balls.super.emoji`, `balls.super.sprite`, `balls.super.price`, `balls.super.multiplier`, `balls.hyper.label`, `balls.hyper.emoji`, `balls.hyper.sprite`, `balls.hyper.price`, `balls.hyper.multiplier`, `balls.master.label`, `balls.master.emoji`, `balls.master.sprite`, `balls.master.price`, `balls.master.priceGrowth`, `balls.master.multiplier`, `balls.master.guaranteed`, `specialBalls.maxHeld`, `specialBalls.dailyLimit`, `specialBalls.appat.label`, `specialBalls.appat.emoji`, `specialBalls.appat.sprite`, `specialBalls.appat.price`, `specialBalls.appat.multiplier`, `specialBalls.appat.generation`, `specialBalls.appat.bonus.fished`, `specialBalls.appat.bonus.multiplier`, `specialBalls.catalyseur.label`, `specialBalls.catalyseur.emoji`, `specialBalls.catalyseur.sprite`, `specialBalls.catalyseur.price`, `specialBalls.catalyseur.multiplier`, `specialBalls.catalyseur.generation`, `specialBalls.catalyseur.bonus.item`, `specialBalls.catalyseur.bonus.multiplier`
- [x] `pokemon.evolution` (6) : `2.duplicates`, `2.points`, `3.duplicates`, `3.points`, `branchChoicePoints`, `dittosPerCopy`
- [x] `pokemon.trade` (2) : `expiryHours`, `draftMinutes`
- [x] `pokemon.lockByDefault` (2) : `shiny`, `legendary`
- [x] `pokemon.shinyCharm` (1) : `multiplier`
- [x] `pokemon.starters` (2) : `choices.2`, `rewards`
- [x] `pokemon.fishing` (3) : `generation`, `fleeSeconds`, `wildRarityFactor`
- [x] `pokemon.eggs` (5) : `enabled`, `hatchHours`, `hatchMessages`, `perDay`, `shinyParentMultiplier`
- [x] `pokemon.pokedex` (1) : `pageSize` (lu par `/pokedex`, P4e ; plafonné à 60, propre à la v2 : le Pokédex tient en un message, que Discord limite à 4 000 caractères)
- [x] `pokemon.box` (1) : `pageSize` (lu par la boîte, P4f ; plafonné à 18 au lieu de 25, propre à la v2 : la page la plus bavarde tient en un message)
- [x] `pokemon.showcase` (4) : `slots`, `shareCooldownMinutes`, `imageCell`, `imageTimeoutSeconds`
- [x] `pokemon.unownText` (4) : `maxLetters`, `lettersPerLine`, `imageCell`, `imageTimeoutSeconds`
- [x] `pokemon.pc` (6) : `slotsPerBox`, `columns`, `minBoxes`, `maxBoxes`, `boxNameLength`, `nicknameLength` (lu par le surnom, P4f)
- [x] `pokemon.items` (129) : `ball_poke.ball`, `ball_poke.description`, `ball_poke.dropWeight`, `ball_poke.lotteryWeight`, `ball_poke.lot.min`, `ball_poke.lot.max`, `ball_super.ball`, `ball_super.description`, `ball_super.dropWeight`, `ball_super.lotteryWeight`, `ball_super.lot.min`, `ball_super.lot.max`, `super_bonbon.label`, `super_bonbon.emoji`, `super_bonbon.sprite`, `super_bonbon.description`, `super_bonbon.sellValue`, `super_bonbon.dropWeight`, `super_bonbon.evolution.copies`, `super_bonbon.evolution.quantity`, `super_bonbon.lot.min`, `super_bonbon.lot.max`, `ball_hyper.ball`, `ball_hyper.description`, `ball_hyper.dropWeight`, `ball_hyper.lot.min`, `ball_hyper.lot.max`, `evolyte.label`, `evolyte.emoji`, `evolyte.sprite`, `evolyte.description`, `evolyte.sellValue`, `evolyte.dropWeight`, `evolyte.evolution.copies`, `evolyte.evolution.quantity`, `evolyte.evolution.choose`, `evolyte.evolution.freePoints`, `pierre_soleil.label`, `pierre_soleil.emoji`, `pierre_soleil.sprite`, `pierre_soleil.description`, `pierre_soleil.sellValue`, `pierre_soleil.dropWeight`, `pierre_soleil.generation`, `pierre_soleil.evolution.copies`, `pierre_soleil.evolution.quantity`, `pierre_soleil.evolution.targets.44`, `roche_royale.label`, `roche_royale.emoji`, `roche_royale.sprite`, `roche_royale.description`, `roche_royale.sellValue`, `roche_royale.dropWeight`, `roche_royale.generation`, `roche_royale.evolution.copies`, `roche_royale.evolution.quantity`, `roche_royale.evolution.targets.61`, `roche_royale.evolution.targets.79`, `catalyseur.label`, `catalyseur.emoji`, `catalyseur.sprite`, `catalyseur.description`, `catalyseur.sellValue`, `catalyseur.dropWeight`, `catalyseur.generation`, `catalyseur.evolution.copies`, `catalyseur.evolution.quantity`, `catalyseur.evolution.targets.95`, `catalyseur.evolution.targets.117`, `catalyseur.evolution.targets.123`, `catalyseur.evolution.targets.137`, `pepite.label`, `pepite.emoji`, `pepite.sprite`, `pepite.description`, `pepite.sellValue`, `pepite.dropWeight`, `ticket_safari.label`, `ticket_safari.emoji`, `ticket_safari.sprite`, `ticket_safari.description`, `ticket_safari.dropWeight`, `ball_master.ball`, `ball_master.description`, `ball_master.lotteryWeight`, `ball_master.maxHeld`, `ball_master.overflowValue`, `canne.label`, `canne.emoji`, `canne.sprite`, `canne.description`, `canne.rod.pool`, `canne.rod.price`, `canne.rod.base`, `super_canne.label`, `super_canne.emoji`, `super_canne.sprite`, `super_canne.description`, `super_canne.dropWeight`, `super_canne.lotteryWeight`, `super_canne.lot.min`, `super_canne.lot.max`, `super_canne.maxHeld`, `super_canne.overflowValue`, `super_canne.upgradesTo`, `super_canne.rod.pool`, `super_canne.rod.price`, `mega_canne.label`, `mega_canne.emoji`, `mega_canne.sprite`, `mega_canne.description`, `mega_canne.dropWeight`, `mega_canne.lotteryWeight`, `mega_canne.lot.min`, `mega_canne.lot.max`, `mega_canne.maxHeld`, `mega_canne.overflowValue`, `mega_canne.rod.pool`, `mega_canne.rod.price`, `charme_chroma_1.label`, `charme_chroma_1.emoji`, `charme_chroma_1.sprite`, `charme_chroma_1.description`, `charme_chroma_1.charm.generation`, `charme_chroma_2.label`, `charme_chroma_2.emoji`, `charme_chroma_2.sprite`, `charme_chroma_2.description`, `charme_chroma_2.charm.generation`
- [x] `pokemon.sell` (5) : `byRarity.COMMUN`, `byRarity.PEU_COMMUN`, `byRarity.RARE`, `byRarity.TRES_RARE`, `shinyMultiplier`
- [x] `pokemon.lottery` (3) : `enabled`, `winChance`, `lotDecay`
- [x] `pokemon.safari` (28) : `enabled`, `randomChancePerHour`, `minHoursBetweenParks`, `parkDurationHours`, `spawnPauseHours`, `sessionMinDurationMinutes`, `actionsPerSession`, `liveRecentActions`, `liveRefreshMs`, `liveSettleMs`, `entryPrice`, `entryCooldownHours`, `ball.label`, `ball.emoji`, `ball.sprite`, `ball.multiplier`, `baitMultiplier`, `baitMaxMultiplier`, `fleeFailChance`, `wildFleeChance`, `wildFleeChancePerBait`, `shinyOdds`, `weightsByStage.1`, `weightsByStage.2`, `weightsByStage.3`, `veryRareWeight`, `legendaryWeight`, `speciesFactors.201`
- [x] `pokemon.seasonRecap` (10) : `enabled`, `topSize`, `podiumSize`, `minThrowsForLuck`, `minLotteryDraws`, `minSpawnsForFleeRate`, `publishWithinHours`, `retryMinutes`, `recordRetries`, `recordRetryDelayMs`
- [x] `web` (4) : `sessionHours`, `writesPerMinute`, `accessDenialCacheSeconds`, `spawnRefreshSeconds` (+ `accessCacheSeconds`, nouvelle, P6a)
- [x] `publicMessages` (4) : `retries`, `retryDelayMs`, `repairGraceSeconds`, `repairWindowHours`
- [x] `links` (4) : `translation.enabled`, `translation.lookupTimeoutSeconds`, `translation.translateTimeoutSeconds`, `translation.maxTweets`
- [x] `redistribution` (3) : `enabled`, `intervalHours`, `contributionPercent`
- [x] `purgeMember` (3) : `concurrency`, `progressLogSeconds`, `rateLimitLogSeconds`
- [x] `birthday` (3) : `enabled`, `hour`, `message`
- [x] **Propres à la v2** : `reminders` (`maxDaysAhead`, `keepSentDays`), `week` (`maxDays`), `randomizabaise` (`shinyOdds`), `cotd` (`hour`), `advent` (`hour`)

## 8. Tables v1 → v2

Schéma : `crates/pcr-db/migrations/{game,stats}/0001_init.sql`. Conversion : `pcr migrate-v1`
(`crates/pcr-db/src/migrate_v1/`), contre le schéma v1 de v1.22.3 (gel à v1.22.1, puis les correctifs du §9) (`v1_points.sql`, `v1_botdata.sql`).

`pcr.db` (persistante) :

- [x] `bet_options` · `bet_participations` · `bets` · `birthdays` · `economy_state` · `points` · `points_log` · `points_redistributions` · `pokemon_ball_units` · `pokemon_drops` · `pokemon_eggs` · `pokemon_fusions` · `pokemon_generations` · `pokemon_inventory` · `pokemon_item_log` · `pokemon_lottery` · `pokemon_lottery_draws` · `pokemon_owned` · `pokemon_pc_boxes` · `pokemon_safari_catches` · `pokemon_safari_events` · `pokemon_safari_parks` · `pokemon_safari_sessions` · `pokemon_sales` · `pokemon_season_recaps` · `pokemon_shop_daily` · `pokemon_shop_purchases` · `pokemon_showcase_shares` · `pokemon_spawns` · `pokemon_starter_rewards` · `pokemon_starters` · `pokemon_state` · `pokemon_throws` · `pokemon_trade_drafts` · `pokemon_trades`
- [x] `reminders` (venait de `botdata-<année>.db`, perdait les rappels au 1er janvier)
- [x] **Nouvelles** : `config_overrides` (remplace `config.json`), `job_runs`, `public_messages`, `web_sessions`
- ~~`pokemon_data_migrations`, `pokemon_migrations`~~ (marqueurs v1) · ~~`pokemon_collection`~~ (compteurs d'avant les individus, déjà convertis par la v1 en 1.15.0, gardés par la base de prod)

`stats-<année>.db` (annuelle, jamais supprimée automatiquement) :

- [x] `bet_stats` · `command_stats` · `emoji_stats` · `message_reactions` · `message_stats` · `pokemon_ball_stats` · `pokemon_daily_stats` · `pokemon_highlights` · `pokemon_species_stats` · `pokemon_stats` · `randomizabaise_stats` · `reaction_stats` · `voice_time` · `word_stats`
- ~~`messages`~~ (autodel abandonnée) · ~~`progress`~~ (curseur v1)

### Écarts de schéma convertis par `migrate-v1`

Partout : identifiants Discord `TEXT` → `INTEGER` ; booléens et statuts fermés par `CHECK` ; clés
étrangères actives. Les jours historiques restent tels quels (UTC en v1, Paris ensuite) : migrer hors de
22 h–2 h UTC, sinon `messages_day`, `pokemon_shop_daily.day` et `pokemon_lottery.last_day` du jour de
la bascule se décalent d'un jour.

- **Messages publics** : `channel_id`, `message_id`, `message_closed_at` de `pokemon_spawns`,
  `pokemon_trades`, `pokemon_drops`, `pokemon_safari_parks`, les `live_*` de `pokemon_safari_sessions`
  (sauf `live_author`) et `channel_id`/`message_id` de `pokemon_season_recaps` → une ligne
  `public_messages` (`kind`, `entity_id`, `version = 1`). Sans salon ou sans message (touches de pêche,
  envoi jamais abouti) : pas de ligne. `synced_version = 1` si `message_closed_at` est posé ou si
  l'entité est encore ouverte ; `0` pour une entité terminée dont la fin n'a pas été écrite, que le
  worker réécrira.
- `pokemon_spawns.announcement` et `pings_role` (nouvelles) : NULL et 0 pour les apparitions v1, dont
  le message est déjà posté (la v1 gardait l'annonce et la mention dans son message).
- `points` : `messages_today_count` → `messages_today`, `last_reset_date` → `messages_day` (`''` → `NULL`).
- `points_log` : `source = 'v1'` pour l'historique ; les déclencheurs v1 disparaissent (journal écrit
  par le code, à l'heure de `Clock`).
- `economy_state` : le bail `redistribution_since` disparaît (un pot tient dans une transaction de
  l'écrivain unique) ; l'échéance est reprise telle quelle.
- `points_redistributions` : `rate` → `percent`, `triggered_by = 'auto'` → `NULL`, `failures` supprimée
  (le rapport compte les pots v1 qui avaient des échecs).
- `bets` : `winning_option_index` → `winning_option` (pari classique) ou `estimate_result` (estimation) ;
  `bet_options.id` supprimée ; `bet_participations.prediction_value` → `prediction`, `option_index` 0
  d'une estimation → `NULL`.
- `reminders` : `guild_id` supprimée ; `sent` → `sent_at` (un rappel envoyé sans date prend `trigger_at`).
- `pokemon_state.spawning` supprimée (apparition et revendication dans une même transaction).
- `pokemon_spawns.rarity` `NULL` : la conversion refuse (la v1 l'écrit toujours ; la recalculer
  demanderait les données d'espèces).
- `pokemon_trades` : espèce `0` (« pas de Pokémon ») → `NULL`, `to_user_id = ''` (offre ouverte) → `NULL` ;
  de même `pokemon_trade_drafts.to_user_id = ''` → `NULL`.
- `pokemon_fusions` → `pokemon_evolutions`.
- `pokemon_owned.pc_pos` négatif → `NULL` (la v1 l'ignorait déjà) ; `pokemon_pc_boxes.name = ''` →
  `NULL` ; `pokemon_lottery.last_day = ''` → `NULL`.
- `config.json` (arbre imbriqué) → `config_overrides` (une ligne par chemin pointé, valeur JSON).
- Stats : lignes `__global__` supprimées (totaux = agrégats ; échanges du serveur = lignes `ACCEPTED`
  de `pokemon_trades` résolues dans l'année) ; `date` → `day` ; `voice_time.longest_session` →
  `longest_session_ms`, `join_time` → `joined_at` (remis à `NULL`) ; `pokemon_stats.fusions`/
  `fusion_points` → `evolutions`/`evolution_points`.
- **Plus strict que la v1**, chaque cas compté dans le rapport :
  - écartés : identifiants de membre invalides (dont `__global__`), lancers et captures/actions safari
    orphelins, récompenses de starter sans starter, options de pari en double ou orphelines, mises sur
    une option absente, `emoji_stats.emoji` `NULL` (emoji serveur supprimé), `randomizabaise_stats`
    sans membre tiré ;
  - corrigés : `pokemon_lottery.wins` ramené à `draws`, compteurs d'objets négatifs ramenés à 0,
    `spawn_id` d'un objet au sol, `park_id` d'une visite et `counter_of` d'un échange ou brouillon
    orphelins → `NULL` ;
  - toute autre valeur refusée par un `CHECK` fait échouer la conversion, sans rien écrire.

## 9. Correctifs v1 postérieurs au gel

v1.22.2 et v1.22.3 (`97c987a..a229efb`), après le gel à v1.22.1 :
- [x] Revente des légendaires en double à 3 500 points (`pokemon.sell.byRarity.LEGENDAIRE`, `40c4a10`).
- [x] Chaque prise du parc désigne l'individu crédité (`pokemon_safari_catches.pokemon_id`, `9c273a1`) ;
  le schéma v1 de référence (`v1_points.sql`) suit v1.22.3 et la conversion copie le lien.
- [x] Verrou par lot d'individus désignés (`746a8f3`) : `POST /api/me/pokemon/lock-many` (`475d370`, P6d) ; sur Discord, menu « Choisir plusieurs Pokémon » de la boîte.
- [x] Revente par lot d'individus désignés (`746a8f3`) : `POST /api/me/sell-many` (`475d370`, P6d) ; sur Discord, même menu.
- [x] Récapitulatif des prises en fin de visite sur le site, sélectionnable (`7fd6ef1`, `4693a9e`) :
  front déjà repris, routes du parc, revente et verrou par lot (P6d).

