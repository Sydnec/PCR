[← Pokémon](README.md)

# 📜 Quêtes

Chaque jour et chaque lundi, à minuit heure de Paris, deux quêtes sortent, **les mêmes pour tous**.
Elles s'ouvrent par le bouton **📜 Quêtes** du Centre Pokémon ou de Mon aventure, ou sur la page
*Quêtes* du site. Finir les deux donne un **bonus**.

- **Annoncées à 9 h** dans le salon des apparitions, sans appeler personne : celles du jour chaque matin,
  celles de la semaine le lundi. Le bouton **📜 Mes quêtes** ouvre les siennes, en privé.
- **La récompense est connue d'avance** et change d'une fois à l'autre : elle est tirée avec la quête
  parmi les lots de son palier, jamais deux fois de suite le même pour une même quête.
- **Un seul bouton, 🎁 Réclamer**, donne tout ce qui est fini. Une quête finie se réclame encore pendant
  toute la période suivante (le lendemain, ou la semaine d'après) ; ensuite elle est perdue. `/solde`
  rappelle les récompenses qui attendent.
- **Des objets, jamais des points** : une ball offerte se consomme au lancer, elle ne gonfle ni les
  soldes ni le classement. Une Appât Ball gagnée passe au-dessus du plafond en poche.

| Quête du jour | Palier |
|---|---|
| Lancer 5 balls sur les Pokémon du salon | facile |
| Tenter sa chance à la loterie | facile |
| Lancer sa ligne 2 fois (dès la 2ᵉ génération) | facile |
| Capturer 2 Pokémon | moyen |
| Capturer un Pokémon d'un type tiré au sort | moyen |
| Faire évoluer un Pokémon | moyen |
| Bonus : les deux | moyen |

| Quête de la semaine | Palier |
|---|---|
| Capturer 15 Pokémon | hebdo |
| Faire pondre un œuf (dès la 2ᵉ génération) | hebdo |
| Terminer 5 quêtes du jour (réclamées ou non, bonus exclus) | hebdo |
| Capturer 3 Pokémon au parc safari | difficile |
| Capturer 2 nouvelles espèces, ou un shiny | difficile |
| Capturer un Pokémon rare ou mieux | difficile |
| Faire éclore un œuf (dès la 2ᵉ génération) | difficile |
| Bonus : les deux | difficile, ou rare (5 % des semaines) |

| Palier | Valeur | Un lot parmi |
|---|---|---|
| facile | ~200 points | 2 Poké Balls ; 1 Super Ball ; 1 Appât Ball |
| moyen | ~400 | 1 Hyper Ball ; 2 Super Balls ; 1 Super Bonbon et 1 Poké Ball |
| hebdo | ~1 000 | 2 Hyper Balls et 1 Super Ball ; 3 Super Bonbons ; 5 Super Balls |
| difficile | ~1 700 à 2 000 | 5 Hyper Balls ; 1 objet d'évolution et 3 Hyper Balls ; 6 Super Bonbons |
| rare | une entrée du parc | 1 Ticket Safari |

Le **Ticket Safari** est rare : une semaine sur vingt en moyenne (`weekly.rareBonusChance`), il remplace le
lot du bonus. Le tirage vaut pour tout le monde et s'affiche dès le lundi.

Une capture compte au salon, à la pêche comme au parc safari ; un Pokémon échangé, éclos ou évolué n'en
est pas une. Seuls les types assez fréquents dans le salon sont demandés (`minTypeShare`).

Réglages : `pokemon.quests` (`enabled`, l'annonce `announce.enabled` et son heure `announce.hour`, `count` par jour et par semaine, et pour chaque quête son objectif `target`, 0 pour qu'elle ne
sorte plus, et son palier `tier` ; `lots` par palier). Une quête est figée à son tirage : un réglage
retouché ne joue qu'à la période suivante.
