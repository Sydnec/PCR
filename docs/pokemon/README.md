[← README](../../README.md)

# 🔴 Pokémon

Système de capture qui sert de **puits à points** : chaque lancer de ball débite des points,
que la capture réussisse ou non. Il se joue depuis le **Centre Pokémon**, `/pokemon`, `/pokedex`,
`/zarbi` et `/zarbis` ; ce qui n'y est pas encore porté vit toujours sous **`/pk`**.

- [Capture & Pokédex](capture.md) — apparitions, balls, shiny, fiche d'espèce.
- [Individus](individus.md) — sexe, ball de capture, fertilité, `#numéro`, toujours un exemplaire.
- [Charme Chroma](charme.md) — un Pokédex de génération complété, deux fois plus de shiny.
- [Œufs](oeufs.md) — la seule façon d'obtenir les bébés.
- [Objets](objets.md) — ce que tiennent les Pokémon, balls offertes, objets d'évolution.
- [Loterie](loterie.md) — un tirage par jour et par dresseur.
- [Quêtes](quetes.md) — des défis par jour et par semaine, récompensés en objets.
- [Revente](revente.md) — doublons et objets contre des points.
- [Parc Safari](safari.md) — l'événement où les actions ne coûtent rien.

## Commandes

- `/pk` regroupe les raccourcis du jeu, en privé : `safari` (comme 🏕️ Parc safari), `revendre pokemon|objet`
  (voir [Revente](revente.md)), `evolution`, `inventaire [membre]` (le Sac, d'où l'on revend), `comparer [membre]`
  (sans membre : avec qui échanger), `doublons [membre]`, `pecher [canne]` (sans canne : la meilleure qu'on a,
  voir [Pêche](peche.md)), `echange` et `loterie`.

- **Centre Pokémon** : le message permanent du salon du jeu (`pokemon_center_channel_id`), dont le
  salon des apparitions est un fil. Ses boutons ouvrent en privé, pour celui qui clique, son
  **📕 Pokédex**, **🧭 Mon aventure**, son **🎰 tirage du jour**, ses **📜 Quêtes**, la **🛒 Boutique**, ses
  **🎣 cannes**, un brouillon d'**🤝 Échanges** (aussi `/pk echange` : sans option le brouillon, avec `je_donne`, `mon_individu` et `je_recois` l'offre part directement), et le
  **🖥️ Site** dans le navigateur. Le bot le poste au
  démarrage s'il manque, le réécrit à chaque version, et le reposte aussitôt s'il est supprimé.
- `/pokemon [membre]` : **Mon aventure**, le panneau privé d'un dresseur (soi par défaut) : combien
  il a de Pokémon, d'espèces au Pokédex et d'objets en poche, et ce qui s'ouvre de là. Le clic droit
  sur un membre › Applications › **Aventure** ouvre la sienne. Celle d'un autre dresseur se lit sans
  rien pouvoir y changer ; le lien du site n'est montré qu'à soi.
  - **🏕️ Parc safari** (sa propre aventure seulement) : le même bouton que celui du Centre, voir
    [Parc safari](safari.md).
  - **📦 Boîte** : les Pokémon un par un, les plus récents d'abord, page par page
    (`pokemon.box.pageSize`) — `#numéro`, surnom, sexe, ball (ou origine), date, 🛡️ les
    verrouillés, 🏆 les exposés, les stériles (voir [Individus](individus.md)). **🔎 Espèce** ne
    montre qu'une espèce (son nom ou son numéro, dans une fenêtre de saisie ; vide : toutes). Le menu
    sous la page ouvre la **fiche** d'un Pokémon : son image, son surnom, sa provenance, sa date
    d'arrivée et ce qui le distingue, avec un bouton qui ramène à la même page.
  - Sur sa fiche, son propriétaire le **🛡️ verrouille** ou le **🔓 déverrouille**. **Verrouillé, il
    ne part jamais** — ni revente, ni échange, ni sacrifice — mais peut encore évoluer, après
    confirmation, et pondre. Les shiny et les légendaires arrivent verrouillés
    (`pokemon.lockByDefault`), y compris reçus en échange.
  - Sur sa fiche, **💰 Revendre** le vend à son prix (affiché sur le bouton), après une
    confirmation : jamais un verrouillé, un shiny ou un légendaire, ni le dernier de son espèce.
  - Sur sa fiche, **🤝 Échanger** ouvre un brouillon d'échange qui le donne (pas un verrouillé).
  - Sur sa fiche aussi, **✏️ Renommer** lui donne un surnom, ou le retire (champ vide). Le même que
    sur le [site](../site.md), par la même fonction : limite `pokemon.pc.nicknameLength`, ancien
    surnom rappelé pour pouvoir le remettre. Il apparaît devant l'espèce dans la boîte et dans la
    vitrine, et suit le Pokémon quand il évolue ou change de dresseur.
  - **🎒 Sac** : les objets en poche, dans l'ordre du catalogue, avec ce qu'ils font et ce qu'ils
    rapportent revendus, puis les balls de la boutique (voir [Objets](objets.md)). Son menu
    **💰 Revendre un objet** les revend (voir [Revente](revente.md)).
  - **🎰 Loterie** : le tirage du jour, pour soi.
  - **📜 Quêtes** : celles du jour et de la semaine, et leurs récompenses (voir [Quêtes](quetes.md)).
  - **🌱 Starter** : son starter de génération (voir [Starter](starter.md)), dès qu'une génération
    ouverte en propose un.
  - **📕 Pokédex** ouvre le sien dans un nouveau panneau ; **🖥️ Site** ouvre le
    [site](../site.md), où l'on se connecte avec son compte Discord.
- `/pokedex [espece] [membre]` : le **Pokédex** d'un dresseur (soi par défaut), ou la **fiche d'une
  espèce**. Réponse privée. Le clic droit sur un membre › Applications › **Pokédex** ouvre le sien.
  - Sans `espece` : collection, doublons, shinies et progression, page par page
    (`pokemon.pokedex.pageSize`). Une entrée est une **espèce**, shiny ou non, et ne compte que les
    générations ouvertes. Un 🔒 marque les espèces qu'aucune apparition ne donnera jamais — elles ne
    s'obtiennent que par évolution, avec un objet ou par échange —, un 🥚 celles qui ne sortent que
    d'un œuf. **Les filtres du site** s'y choisissent dans le panneau : menus de rareté, de
    génération (dès qu'il y en a deux d'ouvertes), de type et d'obtention, et deux bascules à côté
    des pages, possédées / manquantes et shiny. La page s'affiche en trois colonnes, comme en v1. Le filtre se rappelle en tête, avec ce qu'il
    retient ; un changement ramène à la première page. Le filtre et la page voyagent dans les
    boutons : ils répondent encore après un redémarrage du bot.
  - **🏆 Classement** : les dix dresseurs qui ont le plus d'espèces distinctes, puis de shiny, puis
    de Pokémon. Il s'ouvre dans un panneau privé à part, sous le Pokédex qui reste en place.
  - **Lettres de Zarbi** (dès la 2ᵉ génération), avec `/zarbis [membre]` ou `/pokedex espece:Zarbi` : les lettres réunies
    par le dresseur affiché (avec leur nombre et ✨ leurs shiny) et celles qui manquent, sur les
    formes de la génération ouverte — Zarbi n'a qu'une entrée de Pokédex : c'est ici qu'on suit
    l'alphabet.
  - Avec `espece` (son numéro, que propose l'autocomplétion, ou son nom entier) : la même fiche que
    le bouton des apparitions — type, rareté, difficulté, répartition mâle/femelle avec les sexes
    qu'on en a déjà, et la lignée évolutive stade par stade avec ce que le dresseur en a déjà. Avec
    `membre`, la fiche se lit dans sa collection à lui (« Son Pokédex », « Dans sa boîte »). Pour
    Zarbi, ses lettres suivent la fiche.
- **Salon du Centre** : rien de ce qu'un bouton publie (offre d'échange, vitrine, bilan du safari)
  n'y apparaît, il reste réservé au message permanent du Centre. Ce qui partirait dans ce salon va
  dans le salon des apparitions.
- `/zarbi <texte>` : publie le message dans le salon tel qu'il a été tapé, chaque lettre remplacée
  par l'emoji de son Zarbi : apostrophes, chiffres, ponctuation, emojis et sauts de ligne restent à
  leur place, mêlés aux Zarbi. S'il manque l'emoji d'une lettre, ou si le message dépasse ce qu'un
  message Discord peut contenir, il part en image comme en v1 (une illustration par lettre,
  `pokemon.unownText.lettersPerLine` par ligne). Il faut posséder le Zarbi
  de chaque lettre du message, et seules les lettres se vérifient : une lettre accentuée compte
  comme sa lettre de base (« é » demande E), et les chiffres, la ponctuation, les emojis et les
  mentions ne demandent rien et ne se dessinent pas. Refus privé qui nomme les lettres manquantes.
  Au plus `pokemon.unownText.maxLetters` lettres.
- **🔁 Doublons** (Mon aventure, la sienne ou celle d'un autre) : les espèces qu'un dresseur a en
  plusieurs exemplaires, dans l'ordre du Pokédex, et combien peuvent s'échanger — tout sauf un par
  espèce, hors verrouillés 🛡️. Chez soi, le menu **💰 Revendre en lot** revend les normaux d'une
  espèce (les moins précieux d'abord, jamais un shiny ni le dernier), la quantité dans une fenêtre.
  **🔁 Qui l'a en double**, sous la fiche de `/pokedex <espèce>` : l'inverse, les dresseurs qui l'ont
  en double, ceux qui peuvent en céder le plus d'abord. Dans les deux sens, un doublon dont tous les
  exemplaires en trop sont verrouillés n'apparaît pas. Réponse privée, page par page.
  - **🧬 Garder de quoi évoluer** met de côté 🧬 ce qu'il faut pour les évolutions qui manquent au Pokédex du
    dresseur affiché, lignée entière : s'il manque Florizarre, assez d'Herbizarre pour le faire
    évoluer, et assez de Bulbizarre pour faire ces Herbizarre. Le compte suit le tarif des
    évolutions sans objet ni Métamorph — avec le sien pour une forme qui n'existe qu'avec un objet
    (Steelix) —, une évolution par forme manquante (Évoli), et laisse de côté les évolutions par
    échange, qu'on obtient en recevant le premier stade. Les verrouillés servent
    d'abord à évoluer et à rester au Pokédex, seuls les libres se sacrifient. Ce qui est mis de côté
    reste échangeable : l'option ne change que ce que la liste montre.
- **🏆 Vitrine** (Mon aventure, clic droit › Vitrine ; **🏆 Exposer** sur la fiche d'un Pokémon) :
  la **vitrine**, où chacun expose jusqu'à six Pokémon
  (`pokemon.showcase.slots`) aux autres, en un seul bloc : une image que le bot dessine, trois
  Pokémon par ligne dans des cases de taille fixe (`pokemon.showcase.imageCell` pixels), puis une
  ligne par Pokémon avec son surnom, sa rareté, sa ball et son identifiant. C'est du décor : un Pokémon exposé reste jouable, mais le bot le sacrifie ou le
  revend en dernier quand il choisit lui-même. Revendu, échangé ou sacrifié, il quitte la vitrine ;
  s'il évolue, il y reste. Dans sa propre vitrine, le menu choisit un Pokémon, qui avance (⬅️),
  recule (➡️) ou sort (↩️). Elle porte aussi un bouton **« 📤 Montrer à tout le monde »** qui
  la publie dans le salon, une fois par heure au plus (`pokemon.showcase.shareCooldownMinutes`).
  Réponses privées.
- **🥚 Pondre** (fiche d'un parent) / **🥚 Œuf** (Mon aventure) : faire pondre un couple d'une famille
  à bébé, suivre l'œuf (voir [Œufs](oeufs.md)).
- **✨ Évoluer** (fiche d'un Pokémon, `/pokemon` › Boîte, ou `/pk evolution espece [individu]`) : fait
  évoluer ce Pokémon-là. Sans `individu`, `/pk evolution` désigne un non verrouillé, de préférence reçu en
  échange (évolution d'échange gratuite) puis shiny, et l'écran le nomme. L'écran dit
  ce que coûte l'évolution et ne propose que les chemins réellement praticables, objets d'évolution
  et Métamorph compris ; sans rien à proposer, il dit ce qui manque, avec les chiffres. Celui qui
  évolue reste lui-même : même numéro, même ball, même sexe, même fertilité, shiny s'il l'était, et
  verrouillé s'il l'était — un verrouillé évolue après une confirmation. Les autres Pokémon de
  l'évolution sont des **sacrifices** choisis par le bot : des exemplaires de l'espèce, shiny ou non
  (les moins précieux d'abord : hors vitrine, les normaux avant les shiny, puis les stériles, puis
  les plus récents), jamais un verrouillé, et il en reste toujours un. Avec un Salamèche et un
  Salamèche shiny, on peut faire évoluer le shiny avec des bonbons ou des Métamorph : le normal garde
  l'entrée. Les lignées à embranchement (Évoli) peuvent évoluer au hasard, ou vers une cible choisie
  pour plus cher — gratuitement avec une Évolyte. Certaines formes ne s'obtiennent qu'avec leur
  objet : Joliflor, Tarpaud, Roigada, Steelix… (voir [Objets](objets.md#objets-dévolution)).
  Sacrifices, objet, points et journal tiennent dans une seule transaction : un refus ou une panne
  en chemin ne prend rien. Réponse privée.
  **Métamorph sert de joker** : quand il manque des sacrifices, un bouton propose de les remplacer
  par des Métamorph, shiny ou non (les normaux d'abord), un par sacrifice
  (`pokemon.evolution.dittosPerCopy`). Les exemplaires de l'espèce partent d'abord, et il reste
  toujours un Métamorph. Il n'est jamais pris sans qu'on le demande, et le choix de la forme
  (Évoli) reste possible avec lui.
- **Échanger** : un Pokémon, des points ou un objet de **chaque côté**, préparés dans un
  **brouillon privé** qui s'ouvre de trois façons : **🤝 Échanges** au Centre Pokémon (ouvert à tous,
  « à son choix » par défaut), **🤝 Échanger** sur la fiche d'un de ses Pokémon (déjà donné, ouvert à
  tous) et le clic droit sur un membre › Applications › **Échanger** (vers lui, 0 point demandé par
  défaut). Le menu du brouillon choisit ou retire le destinataire ; sans destinataire, l'offre est
  ouverte à tous. « Ce que je donne » et « Ce que je demande » proposent un Pokémon, un objet, des
  points, rien ou (pour ce qu'on demande) « à son choix », avec des menus et des fenêtres de saisie
  (recherche d'une espèce ou d'un objet, montant, quantité, individu qu'on donne). Chaque côté se
  contrôle dès qu'on le choisit, et de nouveau à « Proposer », qui publie l'offre dans le salon du
  clic en mentionnant son destinataire. Le brouillon dure 15 minutes (`pokemon.trade.draftMinutes`).
  Deux clics rapprochés sur « Proposer » ne publient qu'une offre.
  - **Ouverte à tous**, l'offre est publiée sans mention, sans bouton « Refuser ».
    **Le premier qui accepte l'emporte** (deux clics simultanés, un seul échange), jamais son
    auteur. S'il lui manque ce qui est demandé, ou s'il dépasserait une limite (Master Ball,
    cannes), lui seul lit le refus et l'offre reste ouverte aux autres. Ce qu'on demande se
    choisit dans tout le Pokédex ouvert et les objets échangeables : c'est celui qui accepte qui
    doit l'avoir. « À son choix », chacun fait sa proposition par contre-offre ; « Rien » demandé
    en fait un cadeau que le premier venu prend.
  - **N'importe qui, sauf l'auteur, peut contre-proposer** à une offre ouverte : sa contre-offre
    part vers l'auteur seul, et l'offre ouverte **reste ouverte**. Acceptée directement, elle
    annule les contre-offres encore en attente ; une contre-offre acceptée (même après plusieurs
    allers-retours) la ferme en **« 🤝 Conclu par une contre-offre »**, avec le nom de l'autre
    dresseur, et annule les autres.
  - « Rien (0 point) » d'un côté fait un cadeau : rien donné pour demander, rien demandé pour
    offrir. Deux côtés à 0 point, ou rien offert contre « à son choix », ne font pas d'offre.
  - Sans individu choisi, c'est le moins précieux de l'espèce qui part, le plus récent à égalité,
    désigné dès l'offre.
    Le Pokémon demandé ne se désigne que par son espèce : **le destinataire choisit lequel**,
    parmi ses Pokémon libres, dans un menu privé qui s'ouvre quand il clique sur « Accepter ».
  - Tous les objets s'échangent, sauf les charmes : ils se gagnent en complétant un Pokédex, et un
    échange les dupliquerait.
  - Rien ne bouge avant l'acceptation, et tout se revérifie à ce moment : points, objets et
    Pokémon doivent toujours être là, sinon l'offre échoue en disant ce qui manque (« tu en as 1,
    il en faut 2 »), sans rien perdre ni créer.
  - **Contre-offre** : le destinataire d'une offre en cours peut cliquer sur **« Contre-offre »**.
    Le brouillon privé s'ouvre avec les côtés inversés (il donne ce qu'on lui demandait, il demande
    ce qu'on lui offrait), et il change ce qu'il veut des deux côtés avant d'envoyer. L'offre
    d'origine devient **« ↩️ Contre-offre »**, boutons retirés, et la nouvelle part dans l'autre sens,
    avec son échéance neuve, en mentionnant l'ancien auteur. Il peut accepter, refuser ou contrer à
    son tour, sans limite. Si l'offre d'origine a été acceptée, refusée, annulée ou a expiré entre-temps,
    la contre-offre est refusée et rien n'est créé.
  - **« 🎁 À son choix »** : pour ce qu'on reçoit (« Ce que je demande » du brouillon), on peut ne
    rien préciser. L'offre se lit « @A propose X à @B, contre ce qu'il voudra » et ne
    s'accepte pas telle quelle : à la place d'« Accepter », le destinataire clique sur **« Faire une
    proposition »**, ce qui ouvre la même contre-offre, avec ce qu'on lui offrait déjà demandé et ce
    qu'il donne à choisir (Pokémon, objet ou points, avec les mêmes contrôles qu'un échange
    ordinaire). L'auteur de l'offre accepte, refuse ou contre ensuite. Il faut offrir quelque chose :
    « à son choix » contre rien n'a pas de sens.
  - Une offre sans réponse à son échéance (`trade.expiryHours`) passe en **« ⌛ Échange expiré »**,
    boutons retirés, d'elle-même (un passage toutes les cinq minutes) ou au premier clic. Deux clics
    simultanés sur « Accepter » n'en concluent qu'un : le second l'apprend en privé, sans toucher
    au message.
  - Chaque Pokémon échangé garde son identité : même numéro, même sexe, même ball, même surnom.
    Qui reçoit sait exactement ce qu'il aura, fertilité comprise, quand l'offre le désigne.
  **Seuls les doublons s'échangent** : contrairement
  aux jeux, avoir capturé un Pokémon ne suffit pas à le garder au Pokédex, il faut le posséder. Il
  en reste toujours au moins un de chaque espèce, shiny ou non, et l'autocomplétion ne propose que
  ce qu'on a en trop — la recherche du brouillon ne propose que ça, 🔁 Doublons le montre avant de
  proposer, et clic droit › Comparer
  cherche les échanges qui servent aux deux.
  **Kadabra, Machopeur, Gravalanch et Spectrum** arrivent tels quels : l'échange ne les fait plus
  évoluer. Reçus en échange, ils évoluent ensuite **gratuitement** depuis leur fiche (✨ Évoluer) — ni
  points ni sacrifice, à condition qu'il en reste un derrière lui, comme pour toute évolution :
  l'entrée du Pokédex n'est jamais perdue. Le dresseur choisit
  donc s'il évolue, et quand. Un Pokémon jamais échangé garde l'évolution payante ordinaire. La
  proposition l'annonce avant le clic. On peut aussi s'échanger un Pokémon à soi-même (clic droit ›
  Échanger sur soi, ou sur le site en se choisissant comme destinataire) : il revient « reçu en
  échange », sans l'aide d'un autre dresseur.
- **Clic droit › Comparer** sur un membre : les échanges **qui servent aux deux** — une espèce
  contre une espèce, chacune absente du Pokédex de celui qui la reçoit. Ce que tu peux donner, ce que
  l'autre peut te donner, et combien d'échanges 1 contre 1 en sortent, page par page. Un shiny
  déverrouillé reste proposé, signalé ✨. Deux menus choisissent un côté de l'échange chacun, puis
  **🤝 Proposer cet échange** publie l'offre dans le salon, en mentionnant l'autre dresseur : tu
  donnes ton exemplaire le moins précieux, il choisit lequel il donne en acceptant. Tout se relit au
  clic : un choix qui n'est plus proposé réaffiche la comparaison avec un avis, et une offre
  identique encore en attente n'est pas publiée deux fois. Réponse privée. Deux autres questions :
  - **🤝 Avec qui échanger** (sous tes 🔁 Doublons) : le dresseur qui permet le plus d'échanges
    d'abord ; un menu ouvre la comparaison avec l'un d'eux.
  - **📥 À qui il manque** (sous la fiche de `/pokedex <espèce>`, possédée ou non) : si tu en as un
    en trop, chacun est accompagné de ce qu'il peut te donner en retour — un échange passe avant un
    cadeau ; sinon, la liste dit seulement qui n'en a pas.
  - Dans les trois cas, la réserve d'évolution 🧬 (active d'office, un bouton la retire) met de
    côté, de chaque côté, ce qu'il faut pour les évolutions qui manquent au Pokédex (voir
    🔁 Doublons). Ces Pokémon restent échangeables.
- Centre › **🏕️ Parc safari** (l'ancienne `/pk safari`) : reprend ta visite, ou paie l'entrée du parc safari (voir [Parc Safari](safari.md)). Réponse privée.
- **🎰 Loterie** (Centre Pokémon, ou Mon aventure) : un tirage par jour et par dresseur (voir
  [Loterie](loterie.md)). Réponse privée ; `/solde` rappelle un tirage qui attend.
- **🎣 Pêcher** (Centre Pokémon) : tes [cannes](peche.md) et un bouton par canne que tu as (100
  points le lancer) : un Pokémon mord, réservé à toi, avec les balls juste en dessous, et s'enfuit au
  bout de 2 minutes. « Reprendre ma touche » remet sous tes yeux celle qui attend. Ouverte avec la
  2ᵉ génération. Réponse privée.
- **🛒 Boutique** (Centre Pokémon) : la [boutique des balls spéciales](boutique.md), ouverte avec la
  2ᵉ génération : le catalogue et ton solde, et un bouton d'achat par ball (la quantité se tape dans
  une fenêtre). Réponse privée.
- **🌱 Starter** (Mon aventure) : ton [starter de génération](starter.md), ta progression et tes
  paliers, ou les trois starters entre lesquels choisir — définitif, avec confirmation. Réponse
  privée.
- **💰 Revendre** (voir [Revente](revente.md)) : convertit en points ce qu'on a en trop. Un Pokémon
  se revend depuis sa fiche (`/pokemon` › Boîte), qui affiche son prix, après une confirmation ; un
  objet depuis le Sac, dans un menu, avec sa quantité. Un exemplaire de chaque espèce est
  **toujours** conservé.

- `/admin pokespawn` *(Admin)* : déclenche une apparition pour organiser un événement. Donne accès aux
  espèces hors pool naturel (légendaires, évolutions par échange ou par objet), avec forçage du shiny, texte
  d'annonce et mention de rôle.
- `/admin safarispawn` *(Admin)* : ouvre un parc safari à la demande, pour un événement ou pour offrir
  une visite à un dresseur en particulier.
- `/admin saison` *(Admin)* : l'aperçu du [bilan de saison](#bilan-de-saison) en cours, de l'ouverture de
  la génération à maintenant. Réponse privée : rien n'est publié ni enregistré.

## Réglages

Tous les nombres (prix, multiplicateurs, taux de shiny, cadence, poids de rareté,
coûts d'évolution, et l'intégralité du parc safari dans `pokemon.safari`) vivent dans le bloc
`pokemon` de la [configuration](../configuration.md), relu à l'exécution — ils sont donc
modifiables **sans redémarrer le bot**. Le curseur `capture.globalMultiplier` rend l'ensemble du jeu
plus ou moins difficile tout en préservant la hiérarchie entre espèces. Le `duplicates` d'un stade
d'évolution (`pokemon.evolution.2.duplicates`…) compte l'individu qui évolue : il sacrifie un
exemplaire de moins.

## Générations

Le jeu tourne sur la **1ʳᵉ génération**, et la **2ᵉ s'ouvre d'elle-même le vendredi 30 octobre
2026 à 18 h** (heure de Paris) : ses 100 espèces sont déjà dans les données, cachées. La date vit
dans `pokemon.generationOpenings` (`{ "2": "2026-10-30T18:00:00+01:00" }`), relue à chaque
instant : ni release ni redémarrage. La génération jouable est la plus haute de `pokemon.generation`
et des dates passées.

Pour avancer ou repousser l'ouverture, puis pour ouvrir tout de suite :

```
/admin config pokemon.generationOpenings.2 2026-10-30T18:00:00+01:00
/admin config pokemon.generation 2
```

À l'ouverture, le salon des apparitions reçoit **une annonce**, rôle Pokémon mentionné : les
nouvelles espèces, les légendaires, les bébés, les objets et le Charme Chroma. Elle ne part qu'une
fois (la base en garde la trace), même si le bot redémarre, et un bot éteint à l'heure dite
l'envoie à son retour. Le [bilan de la saison](#bilan-de-saison) qui se ferme la suit.

Apparitions, parc safari, Pokédex (251 espèces, 386 avec la 3ᵉ), recherche, fiches, évolutions et échanges la
prennent en compte immédiatement. Ce qu'elle change :

- **Des lignées s'allongent** : Nosferalto → Nostenfer, Leveinard → Leuphorie, Évoli → Mentali et
  Noctali, et les bébés en amont (Pichu → Pikachu, Mélo, Toudoudou, Élekid, Magby, Lippouti,
  Debugant → Kicklee, Tygnon ou Kapoera). Les bébés n'apparaissent pas : ils sortent des
  [œufs](oeufs.md), qui n'ont donc rien à pondre tant que la génération 2 est fermée.
- **Des formes qui demandent un objet** : Ortide → Joliflor (☀️ Pierre Soleil, sinon Rafflesia),
  Têtarte → Tarpaud et Ramoloss → Roigada (👑 Roche Royale, sinon Tartard et Flagadoss), Onix →
  Steelix, Insécateur → Cizayox, Hypocéan → Hyporoi et Porygon → Porygon2 (⚙️ Catalyseur, sans
  lequel ils n'évoluent pas). Ces trois objets entrent dans les mains des Pokémon et dans la loterie
  à l'ouverture (voir [Objets](objets.md#objets-dévolution)). Ces formes n'apparaissent jamais à
  l'état sauvage (🔒).
- **Les nouvelles espèces sortent plus souvent** : deux fois plus qu'une espèce de la 1ʳᵉ génération
  au même stade (`spawn.generationBoost`, voir [Capture & Pokédex](capture.md)), aux apparitions du
  salon seulement.
- **Le parc safari demande quelles générations on vise** (voir [Parc Safari](safari.md)).
- **Six légendaires** de plus : Raikou, Entei, Suicune, Lugia, Ho-Oh et Celebi.
- **Zarbi et ses 26 lettres** : une seule entrée de Pokédex, mais chaque Zarbi porte la sienne,
  avec son image (voir [Individus](individus.md)).
- **Un Charme Chroma de 2ᵉ génération** (voir [Charme Chroma](charme.md)).
- **Un bébé compte dans le stade.** Pichu est de stade 1, Pikachu de stade 2 et Raichu de stade 3 :
  Magmar, Pikachu ou Rondoudou sont peu communs, Raichu, Mélodelfe et Grodoudou rares. Rareté, revente, apparitions et coût d'évolution suivent
  ce stade, comme la lignée qu'affiche la fiche.

### La 3ᵉ génération

Elle **s'ouvre d'elle-même le vendredi 1ᵉʳ janvier 2027 à minuit** (heure de Paris). Ses **135
espèces** (Arcko à Deoxys) sont dans les données, cachées jusque-là, et l'ouverture suit les mêmes
règles que la 2ᵉ (`pokemon.generationOpenings.3`, ou `/admin config pokemon.generation 3` pour
ouvrir tout de suite). Ce qu'elle change :

- **Trois starters** : Arcko, Poussifeu et Gobou (voir [Starter](starter.md)).
- **Deux bébés** : Azurill (→ Marill) et Okéoké (→ Qulbutoké), qui sortent des [œufs](oeufs.md).
  Comme Pichu en 2ᵉ génération, ils comptent dans le stade **dès maintenant** : Marill et
  Qulbutoké passent au stade 2 (peu communs), Azumarill au stade 3 (rare).
- **Coquiperl** n'évolue qu'avec la 🦷 Dent Océan (Serpang) ou l'🐚 Écaille Océan (Rosabyss), deux
  objets qui entrent dans les mains des Pokémon et dans la loterie à l'ouverture. **Barpau** évolue
  en Milobellus par sacrifice (exemplaires, Super Bonbon ou Métamorph), comme un stade 1 ordinaire.
  Chenipotte a deux branches : au hasard, ou au choix contre `evolution.branchChoicePoints`, comme
  Évoli.
- **Ningale et sa mue** : Ningale évolue toujours en Ninjask. À chaque évolution, un **Munja**
  sort de sa mue, dans une rencontre réservée à son dresseur, comme une touche de pêche (un
  message privé sur Discord, sous l'évolution, et la carte en tête de la page Capture du site). Il
  est gratuit, les balls se paient comme d'habitude, et il **s'enfuit** au bout de 5 minutes
  (`evolution.shed.fleeMinutes`) ou après un lancer raté, une fois sur quatre
  (`evolution.shed.fleeChance`). Un dresseur n'a qu'une rencontre réservée à la fois : tant
  qu'une touche de pêche l'attend, Ningale refuse d'évoluer, sans rien débiter.
- **Ninjask, Milobellus et Munja n'apparaissent jamais** à l'état sauvage, ni au parc
  (`spawn.evolutionOnly` pour les deux premiers).
- **Dix légendaires et fabuleux** : Regirock, Regice, Registeel, Latias, Latios, Kyogre, Groudon,
  Rayquaza, Jirachi et Deoxys.
- **Pêche** : de nouvelles prises (voir [Pêche](peche.md)).
- **Zarbi** gagne « ! » et « ? » (28 formes).
- **Un Charme Chroma de 3ᵉ génération**.
- **Balls et pêche coûtent 10 % de plus, le parc safari 6 000 points**, sans que les gains bougent
  (voir [Inflation](../economie.md#inflation)).
- **Les nouvelles espèces sortent plus souvent** : ×4 par rapport à la 1ʳᵉ (`spawn.generationBoost`
  au carré), soit environ 61 % des apparitions.

Refermer une génération (`pokemon.generation 1`, avec une date d'ouverture repoussée) cache ses
espèces sans les retirer des collections ; elles réapparaissent à la réouverture.

## Bilan de saison

Une **saison** court d'une ouverture de génération à la suivante : la saison 1 va du début du jeu à
l'ouverture de la 2ᵉ génération, la saison 2 de là à l'ouverture de la 3ᵉ. Quand la génération
suivante s'ouvre, le salon des apparitions reçoit, juste après l'annonce, le **« Bilan de la saison N »** :
deux encadrés, *Les Pokémon* et *Les dresseurs*. Les podiums citent les dresseurs sans en notifier aucun.
Une rubrique sans donnée n'est pas affichée, et un classement n'est tenu que sur assez de matière.

- **Les Pokémon** : apparitions (pêche comprise), lancers (dont ceux du safari), points dépensés par
  source (lancers, évolutions, safari, pêche, boutique — les sources à zéro sont omises), évolutions ;
  les espèces les plus apparues, **les plus timides** (celles qui pouvaient apparaître, légendaires
  exclus, le zéro compte), les plus capturées, **les plus boudées** (taux de fuite, à partir de 5
  apparitions) et les plus vendues ; les shiny et les légendaires capturés, et par qui ; la capture la
  plus improbable, la série de ratés la plus improbable (« 1 chance sur X »), la plus longue résistance
  et la ball préférée du serveur.
- **Les dresseurs** : les **champions** (le plus d'espèces du Pokédex de la saison, légendaires exclus ;
  chaque espèce est datée de son acquisition — capture, éclosion, starter, échange, évolution —, et le
  plus rapide l'emporte à égalité), les plus et les moins chanceux à la capture (captures réelles sur
  captures attendues, au moins 30 lancers : les plus chanceux sont au-dessus de ×1, les moins chanceux
  en dessous, un podium sans personne est omis), les plus chanceux en objets (somme de la rareté de ce
  qu'ils ont obtenu sur un Pokémon, au sol ou à la loterie), les moins chanceux à la loterie (au moins
  5 tirages et un taux de victoires sous celui de la saison : qui n'a jamais perdu n'y est pas), puis
  les meilleurs nettoyeurs, visiteurs du safari, pêcheurs et échangeurs.

Les statistiques sont celles de la **génération qui se ferme** : le bilan de la saison 1 se calcule
quand la 2ᵉ est ouverte, mais avec le Pokédex, les apparitions possibles et les objets de la 1ʳᵉ.

Pour les administrateurs :

- Le bilan part **exactement une fois**, même si deux passages du minuteur se croisent ou si le bot
  redémarre : la table `pokemon_season_recaps` garde une ligne par saison (bornes, heure de
  publication, statistiques en JSON), et le message se publie comme les autres messages publics du
  bot, réessayé jusqu'à ce qu'il passe et jamais en double. Une rubrique dont la lecture en base
  échoue est une panne : le bilan n'est ni publié amputé ni classé « rien à raconter », il est
  retenté après une attente qui grandit à chaque essai (`retryMinutes` × le nombre d'essais).
- Une visite au safari compte dans la saison où elle a **commencé** (`started_at`), telle qu'elle est au
  moment où le bilan est calculé : ses balls et son entrée, y compris les balls lancées après la fin de
  la saison par une visite encore en cours à l'ouverture de la génération.
- Une touche de pêche dont l'échéance est passée à la fin de la saison compte comme une fuite (taux de
  fuite, issue de la plus longue résistance), même si sa ligne n'a pas encore été refermée.
- La saison 1 de la loterie lit les compteurs cumulés, dont on retire les tirages du journal datés de
  la fin de la saison ou d'après : un bilan publié en retard ne compte pas la saison suivante.
- Une saison finie depuis plus de `publishWithinHours` heures n'est plus publiée, ni une saison où il
  n'y a rien à dire : elle est marquée sautée. Une installation neuve ne publie donc pas de vieilles
  nouvelles.
- Les réglages sont dans `pokemon.seasonRecap` : `enabled`, `topSize` (5), `podiumSize` (3),
  `minThrowsForLuck` (30), `minLotteryDraws` (5), `minSpawnsForFleeRate` (5), `publishWithinHours`
  (168) et `retryMinutes` (10) ; `recordRetries` et `recordRetryDelayMs` ne servent plus. `/admin saison` montre
  le bilan de la saison en cours avec les réglages du moment, et signale les rubriques qu'il n'a pas pu
  lire.
- Trois choses sont suivies **à partir de la sortie de cette fonctionnalité** : les achats de la
  boutique (`pokemon_shop_purchases`), le coût de chaque pêche (`pokemon_spawns.cast_cost`) et les
  tirages de la loterie (`pokemon_lottery_draws`, un tirage rendu en est retiré). La saison 1 lit donc
  les compteurs cumulés de la loterie, qui disent tout son historique ; les suivantes lisent le journal.

## Données

`modules/pokemon-data.json` contient toutes les espèces jusqu'à la dernière génération préparée.
Il est généré par `npm run gen:pokemon` (`-- --gen N` pour préparer la génération N) depuis le
dataset PokéAPI et commité — la production ne fait aucun appel réseau. Le plafond de
`pokemon.generation` se lit dans ce fichier : préparer une génération, c'est le régénérer.

## Statistiques annuelles

Le jeu alimente en continu `botdata-<ANNÉE>.db` (tables `pokemon_stats`,
`pokemon_ball_stats`, `pokemon_species_stats`, `pokemon_highlights`, `pokemon_daily_stats`). Comme ce
fichier change au 1ᵉʳ janvier, la base **est** le périmètre de l'année : un récap de fin d'année n'a
qu'à lire ces tables, sans aucun filtre de date. La ligne `__global__` porte les totaux du serveur,
comme pour `message_stats`. Points brûlés, captures attendues contre captures réelles (donc la chance
de chacun), records personnels, shinies et légendaires capturés : tout y est.
