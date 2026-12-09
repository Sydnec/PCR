[← Pokémon](README.md)

# 📦 Chaque Pokémon est un individu

La collection n'est plus un compteur par espèce : chaque Pokémon est une ligne à part, avec ce qui
le distingue des autres.

- **Un sexe**, tiré selon la proportion des jeux — dès l'apparition pour un Pokémon sauvage, dont
  l'annonce le montre, et à l'éclosion pour un œuf : Nidoran♀ et Lippoutou sont toujours
  femelles, Kicklee et Tygnon toujours mâles, Évoli mâle sept fois sur huit. Les espèces asexuées des
  jeux (Magnéti, Stari, Porygon, Métamorph, les légendaires…) n'en ont pas ici non plus.
- **La ball de capture**, mémorisée pour de bon — y compris la Safari Ball du parc. Un Pokémon éclos
  d'un œuf n'en a pas, et ceux d'avant les individus portent « ball inconnue » quand l'historique
  des captures ne disait pas laquelle.
- **La fertilité** : un individu ne pond qu'un œuf dans sa vie, puis il devient stérile (voir
  [Œufs](oeufs.md)).
- **Sa date d'arrivée** chez son dresseur actuel.
- **Sa forme**, pour les espèces qui en ont : la lettre d'un **Zarbi**. Une seule entrée de
  Pokédex pour toutes, mais chaque Zarbi porte sa lettre, tirée à parts égales à l'apparition — que
  l'annonce montre, « Un Zarbi K sauvage apparaît ! » — ou au parc, avec son image. Les 26 lettres
  d'Or et Argent arrivent avec la 2ᵉ génération ; « ! » et « ? », de Rubis et Saphir, arrivent
  avec la 3ᵉ (ils ne s'écrivent pas avec `/zarbi`, qui n'écrit que des lettres). La lettre suit le Zarbi partout (boîte, échange, revente, autocomplétion), et la fiche
  de l'espèce (`/pokedex <espèce>`, le site) compte celles qu'on possède : « Formes : 5/26 ». Devant un
  Zarbi apparu ou rencontré au parc, elle dit d'abord si on a déjà sa lettre, shiny ou non. La règle du
  dernier exemplaire reste celle de l'espèce : il reste toujours un Zarbi, quelle que soit sa
  lettre.

La **boîte** (`/pokemon` › Boîte) les montre un par un, page par page : les plus récents, ou ceux
d'une espèce ; son menu ouvre la fiche de chacun. Dans sa propre boîte, un second menu
(« Choisir plusieurs Pokémon ») en coche plusieurs de la page pour les **verrouiller**, les
**déverrouiller** ou les **revendre** d'un coup, comme la sélection du site ; la revente dit d'abord ce
qu'elle rapporte. Si la boîte a bougé entre le choix et le clic (une capture décale la page), le clic
est refusé et l'on choisit à nouveau.

## Le numéro

Chaque Pokémon a un **numéro** (`#123`), affiché en tête de sa ligne dans la boîte et sur sa fiche. Il ne
change jamais, même quand le Pokémon évolue ou change de dresseur. Un Pokémon évolue depuis sa fiche ; `/pk echange`
demande l'espèce, puis l'individu parmi les siens, désigné par son numéro. Un Pokémon se revend depuis sa fiche. `/pk oeuf pondre` accepte un groupe ou `#123` ; l'autocomplétion propose les numéros dès
qu'on tape `#`.

Sur le [site](../site.md#boîte-pc), chacun range aussi ses Pokémon dans les boîtes de son PC et
peut leur donner un surnom. C'est du rangement : ni la place ni le surnom ne changent quoi que ce
soit au jeu, et Discord continue d'afficher le nom de l'espèce.

## Toujours au moins un

Avoir capturé un Pokémon ne suffit pas à le garder au Pokédex, il faut le posséder. Il reste donc
**toujours au moins un individu de chaque espèce**, shiny ou non : une entrée de Pokédex est une
espèce. Aucun n'est réservé pour autant : n'importe lequel peut partir, même le plus ancien, tant
qu'il n'est pas le dernier. Avec un Salamèche et un Salamèche shiny, l'un ou l'autre peut partir.

## Le verrou

Pour qu'un Pokémon précis ne parte jamais, on le **verrouille** : le bouton « 🛡️ Verrouiller » de
sa fiche (`/pokemon` › Boîte), ou celui de sa fiche sur le [site](../site.md#boîte-pc). Verrouillé, il ne se
revend pas, ne s'échange pas et n'est jamais sacrifié ; il peut encore évoluer, après une
confirmation, et pondre. Les **shiny et les légendaires arrivent verrouillés** — capture, parc,
œuf, échange —, et ceux qu'on avait déjà l'ont été une fois, à la mise à jour
(`pokemon.lockByDefault` : `shiny`, `legendary`). Il est marqué 🛡️ dans la boîte et dans les
listes des commandes.

## Qui part quand on cède

Quand le bot choisit lui-même, il cède ce qui vaut le moins : ceux qui ne sont **pas en vitrine**,
les **normaux avant les shiny**, puis les **stériles**, puis **les plus récents** — et jamais un
verrouillé.

- **Revente** : un individu précis, ou `quantite` normaux de l'espèce choisis par le bot. Un shiny
  se choisit, il ne part jamais dans le lot.
- **Évolution** : on fait évoluer un individu depuis sa fiche (✨ Évoluer) ou avec `/pk evolution`. Celui qui évolue reste lui-même — numéro, ball, sexe, fertilité, shiny. Les **sacrifices**, de
  n'importe quel sexe et de n'importe quelle variante, sont choisis par le bot et disparaissent.
- **Échange** : ce qu'on donne se désigne (`mon_individu`), fertilité comprise — qui reçoit une
  femelle fertile doit pouvoir compter dessus : si elle pond ou est verrouillée entre-temps,
  l'échange échoue. Sans désignation, c'est le moins précieux qui part (règle ci-dessus). Ce
  qu'on demande ne désigne que l'espèce : **le destinataire choisit son individu** en acceptant,
  parmi ceux qui peuvent partir. L'individu change de dresseur sans cesser d'être lui-même :
  numéro, shiny, ball, fertilité, sexe et surnom le suivent. Il arrive avec la date de l'échange,
  à la première case libre du PC, et verrouillé s'il est shiny ou légendaire.
  Quand l'offre naît de la comparaison (clic droit › Comparer), c'est le bot qui choisit l'individu qu'on
  donne, selon la règle ci-dessus : le moins précieux d'abord, jamais un verrouillé ni le dernier
  de l'espèce. Un shiny déverrouillé ne part qu'à défaut d'un normal libre qui ne soit pas en
  vitrine, et l'offre le montre.
