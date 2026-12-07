[← Pokémon](README.md)

# 🎒 Objets

**15 % des Pokémon tiennent quelque chose**, tiré à l'apparition et figé dans sa ligne, comme
le shiny et le taux de capture : ce qu'il porte lui appartient et ne se rejoue pas à chaque lancer.
L'annonce n'en dit rien — sinon un objet rare ferait monter les enchères sur un Roucool — et tout le
monde le découvre à la fin. Le parc safari, lui, ne fait rien tomber : 25 rencontres par visite
noieraient la table.

| Objet | Pokémon qui le tiennent | Ce qu'il fait | Revente |
|---|---|---|---|
| Poké Ball | 6,7 % (1 sur 15) | un lancer offert | — |
| Super Ball | 3,4 % (1 sur 30) | un lancer offert | — |
| 🍬 Super Bonbon | 2 % (1 sur 49) | **trois** tiennent lieu d'un sacrifice dans une évolution | 300 |
| Hyper Ball | 1,3 % (1 sur 74) | un lancer offert | — |
| 🔮 Évolyte | 0,34 % (1 sur 297) | un Évoli qui évolue avec lui prend la forme de son choix, sans payer de points ; il tient lieu d'un sacrifice | 500 |
| ☀️ Pierre Soleil | 0,34 % (1 sur 297), dès la 2ᵉ gén. | Ortide devient Joliflor plutôt que Rafflesia ; tient lieu d'un sacrifice | 500 |
| 👑 Roche Royale | 0,34 % (1 sur 297), dès la 2ᵉ gén. | Têtarte devient Tarpaud, Ramoloss devient Roigada ; tient lieu d'un sacrifice | 500 |
| ⚙️ Catalyseur | 0,34 % (1 sur 297), dès la 2ᵉ gén. | le seul moyen de faire évoluer Onix, Insécateur, Hypocéan et Porygon ; tient lieu d'un sacrifice | 500 |
| 🦷 Dent Océan | 0,34 % (1 sur 297), dès la 3ᵉ gén. | Coquiperl devient Serpang ; tient lieu d'un sacrifice | 500 |
| 🐚 Écaille Océan | 0,34 % (1 sur 297), dès la 3ᵉ gén. | Coquiperl devient Rosabyss ; tient lieu d'un sacrifice | 500 |
| 💎 Pépite | 0,84 % (1 sur 119) | rien, sinon se revendre | 4 000 |
| 🎟️ Ticket Safari | 0,34 % (1 sur 297) | une entrée du parc, sans passer par la caisse | — |

`dropWeight` est un **poids**, pas un pourcentage : la part d'un objet vaut son poids divisé par la
somme de tous (890 pour le butin). `/admin poids` fait la conversion pour les quatre tables de
tirage du jeu, cadence comprise. La loterie tire dans sa propre table (`lotteryWeight`, voir
[Loterie](loterie.md)) ; celle-ci ne décrit que le butin.

**Aucun Pokémon ne tient de Master Ball** : elle ne se gagne qu'à la [loterie](loterie.md).

**Les objets d'une génération suivante s'ajoutent sans rien retirer aux autres.** Les 15 %
(`spawn.heldItemChance`) valent pour les objets de la 1ʳᵉ génération ; à l'ouverture de la 2ᵉ, ses
trois objets viennent par-dessus, si bien que chaque objet du tableau garde exactement sa chance, et
que 16 % des Pokémon tiennent alors quelque chose.

**Une fois sur cinq, il le lâche en partant.** Capturé ou enfui, un Pokémon qui tenait quelque chose
a 20 % de chances de le laisser par terre plutôt que de le céder à son vainqueur. Un message public
s'affiche alors avec un bouton **« 🤚 Ramasser »**, et c'est une seconde course — ouverte à tous
les autres, y compris à qui n'a pas lancé une seule ball, mais pas à celui qui vient de gagner la
première : ce qu'un Pokémon capturé lâche revient aux autres. L'annonce dit alors « Il a lâché »
plutôt que « Il tenait ». C'est la seule récompense du jeu qui ne demande pas d'avoir gagné quoi
que ce soit, et la seule chose qu'une apparition perdue peut encore donner. Le verrou est en base,
comme toujours : deux clics simultanés, un seul ramasseur, et un crédit qui échoue laisse l'objet
par terre plutôt que de le faire disparaître. Sans salon des apparitions configuré, rien ne tombe :
l'objet suit son capteur, ou part avec le fuyard.

- **Un objet est une clé et un compteur.** Nom, icône et description vivent dans `pokemon.items` —
  réglables à chaud, comme les balls. Une entrée `ball: "poke"` lui fait *emprunter* le libellé et
  l'icône de la ball correspondante, si bien que changer l'emoji d'une ball suffit.
- **Les icônes sont des emojis du bot.** Au démarrage, le bot téléverse sur sa propre application
  (pas sur le serveur) un emoji par image d'objet (`poke_ball`, `rare_candy`…) et par forme de
  Zarbi (`zarbi_a`…), tirés de PokéAPI : rendus Pokémon HOME pour les Zarbi, illustrations
  « Dream World » pour les objets qui en ont une, sinon le sprite agrandi sans flou. Ils remplacent
  l'icône par défaut de chaque ball et objet, sur Discord comme sur le site, et chaque lettre
  réunie du panneau des Zarbi porte le sien. Une icône réglée par un administrateur (`….emoji`)
  garde le dernier mot ; un emoji remplacé à la main dans le portail des développeurs, sous le même
  nom, est repris tel quel, jusqu'à ce que le bot change ses images : il remplace alors une fois
  tous ses emojis. Une application en accepte 2 000, le jeu en utilise une cinquantaine.
- **Trois attributs décident du reste** : `sellValue` le rend revendable, `dropWeight` le fait
  tomber, `evolution` le rend utilisable dans une évolution — combien d'exemplaires de l'objet
  valent combien de sacrifices, s'ils dispensent des points, et à quelle lignée ils sont
  réservés : une Évolyte jetée sur un Chenipan est refusée, elle ne part pas. Un quatrième,
  `generation`, garde un objet hors du jeu tant que sa génération est fermée : il ne tombe pas, ne
  sort pas à la loterie et ne sert à rien avant.
- **Une seule Master Ball en poche.** `maxHeld` plafonne ce qu'un dresseur garde d'un objet : au-delà,
  chaque exemplaire gagné (tenu par un Pokémon, ramassé, tiré à la loterie) se vend d'office
  `overflowValue` points — 10 000 pour la Master Ball —, et la réponse le dit. Deux gains simultanés
  n'en laissent qu'une, et la vente se joue dans la même transaction que le gain : rien ne se perd.
  Un échange qui la ferait dépasser chez son receveur est refusé, à la proposition comme à
  l'acceptation ; une Master Ball contre une Master Ball passe. Les remboursements rendent ce qu'ils
  ont pris sans regarder la limite, et `/admin item` passe outre. Ce que les dresseurs gardaient au-delà
  avant la limite s'est vendu une fois, au démarrage, au même prix — une fois par objet : un objet
  qui reçoit une limite plus tard est traité au démarrage suivant.
- **Les cannes aussi, une de chaque.** `upgradesTo` change l'exemplaire de trop en un autre objet
  avant de le vendre, si celui-ci a encore de la place : une seconde Super Canne devient la Méga
  Canne qui manque, sinon elle se vend 500 points ; une seconde Méga Canne, 1 000. Avec les deux, la
  loterie n'en donne plus (voir [Pêche](peche.md)).
- **Les balls offertes partent d'elles-mêmes.** Lancer une Poké Ball en en ayant une dans son
  inventaire ne coûte rien : l'objet passe avant le solde, parce qu'un objet posé dans un sac ne
  doit pas dormir pendant qu'on prend la monnaie de son propriétaire. Le panneau de lancer, privé,
  l'annonce *Poké Ball (offerte ×2)*, et ce bouton-là ne prend jamais de points : si la ball est
  partie entre-temps (lancée depuis le site), le lancer est refusé sans rien débiter. L'annonce
  publique, la même pour tous, garde les prix — sauf la Master Ball, dont le prix est personnel : il
  est dans sa confirmation, et une Master Ball offerte s'y confirme aussi : elle ne coûte rien mais
  ne se retrouve pas. Le Ticket Safari suit la même règle dans `/pk safari`, et il ignore le délai
  de 12 h : ce délai borne ce qu'on peut s'**acheter**.
- **Une ball offerte se rend en ball.** Battu à la milliseconde sur un Pokémon, on récupère l'objet,
  jamais sa valeur en points : la convertir en monnaie ferait d'un Pokémon disputé une petite
  imprimerie. Le lancer est alors journalisé à coût nul, ce qui garde honnête le total des points
  brûlés. Même chose pour un ticket dont la visite n'a pas pu s'ouvrir.
- **Une évolution aidée rend tout ce qu'elle a pris si elle échoue** : l'aide d'abord, puis les
  exemplaires, dans l'ordre inverse où ils ont été réservés.
- **Une seule écriture retire un objet**, et elle est gardée (`count >= ?`, puis `this.changes`).
- **Tout mouvement est journalisé** dans `pokemon_item_log` avec sa provenance (`lancer`,
  `capture:42`, `sol:8`, `fusion`, `safari`, `vente`, `admin:…`).
- **La ligne survit à zéro**, comme dans le Pokédex : `first_obtained_at` ne se retrouve pas après
  coup. Toute lecture filtre donc sur `count > 0`.

## Objets d'évolution

**Un objet d'évolution tient lieu d'un sacrifice**, et le prix en points reste celui du stade —
sauf l'Évolyte, gratuite comme les pierres qu'elle remplace. L'écran ✨ Évoluer d'une fiche propose un bouton par objet utilisable qu'on a
en poche, et le site une image à cliquer dans la bande d'évolution.

- **L'Évolyte laisse choisir, et ne coûte aucun point** (`freePoints`). Sur Évoli, choisir sa forme
  coûte d'ordinaire le tarif du choix (`pokemon.evolution.branchChoicePoints`) ; avec une Évolyte,
  on la choisit sans rien payer, hasard ou pas. Elle se revend 500 points. Elle remplace les Pierres Feu, Foudre et Eau, qui ne servaient qu'à Évoli : celles
  qu'on avait ont été converties une pour une au démarrage du bot, y compris celles qui attendaient
  par terre ou que tenait le Pokémon du salon.
- **Certaines formes ne s'obtiennent qu'avec leur objet** (`evolution.targets` :
  `{ espèce: forme }`). Sans Pierre Soleil, Ortide devient Rafflesia ; sans Roche Royale, Têtarte
  devient Tartard et Ramoloss Flagadoss — l'objet change la forme, il ne débloque pas l'évolution.
  Sans Catalyseur, Onix, Insécateur, Hypocéan et Porygon n'évoluent pas du tout, ni Coquiperl sans
  Dent Océan (Serpang) ou Écaille Océan (Rosabyss). Dans les jeux, ces
  quatre-là évoluent en changeant de dresseur avec un objet tenu : ici, l'objet suffit, et
  l'échange ne les fait plus évoluer. Kadabra, Machopeur, Gravalanch et Spectrum, eux, évoluent
  gratuitement une fois reçus en échange, sans objet (voir [Commandes](README.md#commandes)).
  Barpau, lui, évolue en Milobellus par sacrifice, comme un stade 1 ordinaire.
- **Les trois objets de la 2ᵉ génération** (`generation: 2`) et les deux de la 3ᵉ (`generation: 3`)
  n'entrent dans les mains des Pokémon et dans la loterie qu'à l'ouverture de leur génération (voir [Générations](README.md#générations)).
