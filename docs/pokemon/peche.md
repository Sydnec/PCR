[← Pokémon](README.md)

# 🎣 Pêche

À l'ouverture de la **2ᵉ génération**, on peut lancer sa ligne : bouton **🎣 Pêcher** du Centre Pokémon (ou la section *Pêche* de la page Capture du site). Le panneau liste tes cannes, celles que tu as (✅) et celles à trouver (🔒), avec un bouton par canne que tu as. Sur Discord, `/pk pecher` lance directement ta ligne avec ta meilleure canne (la plus chère que tu as), ou avec celle choisie dans l'option `canne`.

- **Le lancer coûte 100 points**, débités tout de suite, quelle que soit la canne : c'est la table de pêche qui change, pas le tarif (`rod.price` de chaque canne, `pokemon.items` dans `/admin config`). Un lancer refusé (pas assez de points, touche déjà là) ne débite rien, et une panne n'en débite pas davantage : la Canne donnée, le débit et la touche tiennent dans une seule transaction.
- **Les cannes** : la Canne est donnée à tous (une seule fois, jamais échangeable) : elle arrive dans le sac au premier lancer. La Super Canne et la Méga Canne **tombent sur les Pokémon capturés** et se gagnent à la **loterie**.
- **Une de chaque en poche** (`maxHeld: 1`). Une seconde Super Canne **devient une Méga Canne** si l'on n'en a pas encore (`upgradesTo`) ; sinon elle se vend d'office **500 points**, et une seconde Méga Canne **1 000 points** (`overflowValue`), d'où qu'elle vienne. **Avec les deux, la loterie n'en donne plus** : le lot se tire parmi le reste, sans rien retirer à la chance de gagner. Un échange qui en donnerait une seconde est refusé, comme pour la Master Ball (voir [Objets](objets.md)). Ce que les dresseurs avaient déjà en trop s'est changé ou vendu une fois, au démarrage, selon la même règle.
- **Un Pokémon mord, il est pour toi seul.** La touche est privée (un message privé sur Discord, avec la rangée de balls, une carte sur le site) : personne d'autre ne peut lancer dessus. Elle s'enfuit au bout de **`fishing.fleeSeconds`** (2 minutes, le compte à rebours s'affiche), et on n'a qu'**une touche à la fois** : tant qu'elle est là, une nouvelle pêche est refusée sans rien débiter, et la touche est remise sous tes yeux. Le bouton « Reprendre ma touche » du panneau la retrouve aussi, si tu as fermé son message.
- **Les balls se paient comme sur une apparition du salon**, contrairement au safari. L'objet tenu suit le Pokémon capturé, sans course.
- Une touche pêchée porte le drapeau « pêché » : c'est lui qui donne son bonus de ×3 à l'[Appât Ball](boutique.md).

## Les tables : les taux officiels

Chaque canne tire dans sa table, issue des **rencontres officielles** d'Or, Argent et Cristal (PokéAPI), moyennées sur toutes les zones. Le Magicarpe est dans les trois, mais pas dans les mêmes proportions :

| Canne | Table |
|---|---|
| Canne | 7 espèces, **Magicarpe 86 %**, puis Poissirène, Ptitard, Tentacool, Krabby… |
| Super Canne | 14 espèces, Magicarpe 38 %, Poissirène 19 %, Ptitard 15 %… |
| Méga Canne | 20 espèces, Poissirène 20 %, Ptitard 19 %, Magicarpe 16 %… |

**Dès la 3ᵉ génération**, ses espèces s'ajoutent aux tables avec leurs taux de Rubis, Saphir et
Émeraude, sans rien changer aux taux des autres entre elles : Wailmer, Barloche, Écrapince,
Carvanha, Lovdisc, Sharpedo et Barbicha, plus Barpau (ajouté à la main, 0,5 % à la Super Canne,
1 % à la Méga Canne : il n'a pas de zone dans les données). Elles font alors environ 16 % des
prises de la Super Canne et 47 % de la Méga Canne, et rien ne change pour la Canne.

Les tables sont dans `data/fishing.json` (aucun appel réseau en production).

## Plus rares à l'état sauvage

Les espèces qui se pêchent sont **plus rares dans la nature** : leur poids d'apparition est multiplié par `fishing.wildRarityFactor` (×0,7), pour les apparitions du salon **et** le parc safari. Avant l'ouverture de la génération 2, rien ne change. C'est un facteur de config, retouchable à chaud avec `/admin config`.
