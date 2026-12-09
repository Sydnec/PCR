[← Pokémon](README.md)

# 💱 Revente

La revente convertit en points ce qu'on a en trop — un doublon de Pokémon, ou un objet dont le
catalogue fixe la valeur (`sellValue`). Un Pokémon se revend depuis sa fiche (`/pokemon` › Boîte) :
le bouton **💰 Revendre** affiche son prix, et une confirmation rappelle qu'il quitte la boîte pour
de bon. Un objet se revend depuis le Sac : le menu **💰 Revendre un objet** donne son nombre et son
prix à l'unité, puis une fenêtre demande la quantité. Plusieurs Pokémon d'une page de la boîte se revendent
aussi d'un coup, par le menu « Choisir plusieurs Pokémon » : chacun selon ses règles, le dernier de
son espèce reste. `/pk revendre pokemon` sans option ouvre tes doublons (revente en lot) et `/pk revendre objet` ton Sac (comme `/pk inventaire`) ; avec l'espèce (et au choix un `individu` ou une `quantite`) ou l'objet, choisis dans l'autocomplétion, la vente se fait aussitôt. Rien d'autre ne se revend : une ball offerte se
lance, elle ne se monnaie pas. Sur le [site](../site.md), un Pokémon se revend depuis sa fiche de la boîte, et un
objet depuis le Sac, qui affiche son prix à l'unité : les mêmes règles, la même compensation.

- **L'entrée de Pokédex est intouchable.** On ne vend que des doublons : il reste toujours au moins
  un exemplaire de chaque espèce, shiny ou non (voir [Individus](individus.md)), et une seule
  instruction compte et retire, donc six ventes simultanées sur trois doublons en laissent passer
  exactement trois. La revente en lot se fait depuis Mon aventure › 🔁 Doublons : un menu des espèces
  qui en ont en trop (avec leur nombre et le prix à l'unité), puis la quantité ; partent les normaux
  les moins précieux (les stériles d'abord, puis les plus récents), jamais un shiny.
- **Le barème suit la rareté** (`pokemon.sell.byRarity`) : **250** points pour un commun, **600**
  pour un peu commun, **1 500** pour un rare, **2 000** pour un très rare, **3 500** pour un
  légendaire (fabuleux compris). La règle qui le gouverne : **aucun tarif ne doit
  dépasser le coût espéré d'une capture**, sans quoi la chasse devient une imprimerie à points. Ce
  coût, à l'Hyper Ball et au taux moyen de chaque tranche, vaut ~510, ~1 030, ~1 690 et ~7 190
  points, soit une revente à 49 %, 58 %, 89 % et 49 %. Le très rare est l'exception décidée : sa
  capture espérée vaut ~1 700 points, il se revend un peu plus (×1,2 au plus, vérifié par les
  tests), mais il ne sort qu'à poids 18.
- **Un légendaire arrive verrouillé** (voir [Individus](individus.md)) : pour revendre un doublon,
  on le déverrouille d'abord. Personne ne le brade d'un clic.
- **Les shinies ne se revendent pas**, légendaires compris : leur multiplicateur est nul. Ce sont
  des Pokémon qu'on ne retrouve pas.
- **Le retrait, le crédit et le journal tiennent dans une seule transaction** : un crédit qui échoue
  annule le retrait, et deux clics simultanés ne vendent jamais deux fois le même Pokémon.
- **Les ventes de Pokémon sont journalisées** dans `pokemon_sales` : une vente détruit des
  exemplaires pour de bon, et le compteur de la collection ne dira jamais qu'ils ont existé.
