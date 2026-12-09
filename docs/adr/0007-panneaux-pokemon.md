# 0007 — Panneaux Pokémon à la place de `/pk`

**Décision.** Le jeu se joue depuis un **Centre Pokémon** (message permanent du salon du Centre, dont le
salon des apparitions est un fil), `/pokemon` (« Mon aventure »), `/pokedex` et des commandes de clic
droit sur un membre (Pokédex, Aventure, Vitrine, Comparer, Échanger). On agit depuis la fiche de ce
qu'on voit. Les règles du jeu ne changent pas.

**Pourquoi.**
- `/pk` comptait 21 sous-commandes et 3 groupes : il fallait connaître la commande pour l'utiliser.
- Agir sur un Pokémon demandait de taper l'espèce puis le numéro d'individu.
- Chaque action était un aller-retour isolé, sans lien vers la suite (voir un doublon ≠ pouvoir le revendre).

**Conséquence.** La parité se vérifie par action, pas par commande (`docs/parity.md`, section 2). Les
messages publics (spawn, échange, objet au sol, safari) gardent leurs `custom_id` v1.

**Révision (2.2).** À l'usage, le mainteneur a redemandé `/pk` pour les actions qu'il tape souvent :
`/pk safari`, `revendre pokemon|objet`, `evolution`, `inventaire`, `comparer`, `doublons`, `pecher`,
`echange` et `loterie`. Chacune ouvre le panneau qui existe ou agit comme en v1 ; les panneaux restent
la porte d'entrée, `/pokemon`, `/pokedex` et `/zarbi(s)` restent à part.
