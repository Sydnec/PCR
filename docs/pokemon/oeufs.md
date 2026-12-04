[← Pokémon](README.md)

# 🥚 Œufs

Les bébés — Pichu, Mélo, Toudoudou, Togepi, Debugant, Lippouti, Élekid et Magby — n'apparaissent
jamais, ni à l'état sauvage ni au parc : ils ne sortent que d'un œuf. Ils arrivent donc avec la
génération 2 (voir [Générations](README.md#générations)).

- **Seules les familles qui ont un bébé pondent**, et l'œuf donne toujours ce bébé : un Bulbizarre
  ne pond rien.
- **🥚 Pondre**, sur la fiche d'un parent (`/pokemon` › Boîte › le Pokémon) : un **mâle** et une
  **femelle** fertiles de la même famille — Pikachu ♂ et Raichu ♀ donnent un Pichu. Le bouton n'apparaît
  que sur un parent fertile d'une famille qui pond ; il ouvre un menu de ses **seuls partenaires
  possibles** dans ta boîte, groupés par espèce, variante et sexe (le plus récent du groupe pond), et
  le choix pond aussitôt. **Métamorph**, qui n'a pas de sexe, **remplace l'un des deux parents, quel
  que soit le sexe de l'autre** — jamais les deux. C'est la seule façon de faire pondre Kicklee,
  Tygnon et Kapoera (tous mâles), ou Lippoutou (toujours femelle). Métamorph sert aussi de joker dans
  les évolutions (voir [✨ Évoluer](README.md#commandes)).
- **Les parents restent**, mais **chacun ne pond qu'une fois dans sa vie** : il devient stérile.
- **Un seul œuf à la fois** par dresseur, et **un œuf par jour** au plus (`eggs.perDay`), même si
  le précédent a éclos : le compteur repart à minuit, heure de Paris.
- **Éclosion au premier des deux seuils** : **5 jours**, ou **200 messages** de son propriétaire —
  comme des pas dans le jeu. Le bébé naît avec un sexe et s'annonce dans le salon des apparitions.
- **Shiny** : deux parents normaux donnent les chances d'une apparition sauvage ; **chaque parent
  shiny les double** (×2 pour un, ×4 pour deux, `shinyParentMultiplier`), et le
  [Charme Chroma](charme.md) de la génération du bébé les double encore. Les parents shiny sont
  retenus à la ponte, le charme compte à l'éclosion, et l'œuf rappelle les deux.
- **🥚 Œuf**, dans Mon aventure (`/pokemon`) : l'œuf en cours et ce qu'il lui manque.

Réglages : `pokemon.eggs` (`enabled`, `hatchHours`, `hatchMessages`, `shinyParentMultiplier`). Les
seuils sont figés à la ponte : les retoucher ne change que les œufs suivants.
