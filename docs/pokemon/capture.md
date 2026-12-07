[← Pokémon](README.md)

# 🎯 Capture & Pokédex

- **Spawns automatiques** : un Pokémon des générations ouvertes (voir
  [Générations](README.md#générations)) apparaît dans un salon dédié, un seul à la fois. Un Pokémon
  **capturé** est remplacé **aussitôt**, sans attendre de message ; un Pokémon qui s'est **enfui** au
  bout de sa durée de vie laisse le salon vide jusqu'au **message suivant**. Tant qu'un Pokémon est
  là, ce sont le seuil de messages et le délai minimum (~20 messages et 1 minute) qui décident du
  moment où il s'enfuit, remplacé par le suivant. Un délai plancher après la fin d'un Pokémon est
  disponible (`minDelayAfterEndMinutes`, à 0 par défaut) si l'enchaînement devient trop rapide :
  capture comprise, c'est alors le premier message après ce délai qui fait apparaître le suivant.
  Pendant un parc safari, rien n'apparaît, capture comprise. **Un légendaire fait exception** : les
  messages ne le chassent jamais, seuls sa durée de vie ou une capture le retirent.
- **Les générations récentes sortent plus souvent.** Le poids d'une espèce est multiplié par
  `spawn.generationBoost` (2 par défaut) pour chaque génération qu'elle compte après la 1ʳᵉ : ×1 en
  1ʳᵉ, ×2 en 2ᵉ, ×4 en 3ᵉ. À l'ouverture de la 2ᵉ, chacune de ses espèces apparaît donc deux fois
  plus qu'une de la 1ʳᵉ au même stade, et la 2ᵉ pèse environ 53 % des apparitions au lieu de 36 %.
  À l'ouverture de la 3ᵉ, ses 135 espèces pèsent environ 61 % des apparitions (18 % pour la 1ʳᵉ,
  21 % pour la 2ᵉ).
  `/admin poids` donne le détail par génération. Le parc safari n'a pas ce facteur : on y choisit sa
  génération.
- **La rareté suit le stade** (commun, peu commun, rare), sauf pour les **starters** : leurs lignées
  (`starterLines` : Bulbizarre, Salamèche, Carapuce, Germignon, Héricendre, Kaiminus, Arcko,
  Poussifeu, Gobou) commencent un
  cran plus haut. Salamèche est peu commun, Reptincel rare et Dracaufeu **🟣 très rare**, une rareté
  à part, entre rare et légendaire (poids 18, `veryRareWeight`). Un starter pèse donc comme le stade
  d'au-dessus, et la rareté vaut aussi pour la revente et l'annonce.
- **Zarbi sort deux fois plus** qu'un autre stade 1 de sa génération (`speciesFactors`, au parc
  safari aussi) : ses 26 lettres sont à réunir, 28 avec « ! » et « ? » dès la 3ᵉ génération.
- **Seuls les très rares et les légendaires mentionnent le rôle Pokémon** à leur apparition
  (`pingRarities`), avec les shiny.
- **Fuite autonome** : chaque apparition reçoit une durée de vie tirée au hasard entre 45 minutes et 1 h 30
  (`fleeAfterMinutes`). Passé ce délai, un Pokémon que personne n'a capturé s'enfuit de lui-même,
  sans dépendre de l'activité du serveur — un salon silencieux ne reste donc jamais figé sur le même
  Pokémon. La durée de vie n'est jamais affichée. Celle d'un légendaire est multipliée par
  `legendaryFleeMultiplier` (2 par défaut), sur le minimum comme sur le maximum. Un Pokémon dont le
  message a disparu (supprimé par un modérateur) s'enfuit lui aussi au balayage suivant : plus
  personne ne le voit.
- **Course à un vainqueur** : tout le monde peut lancer autant de balls qu'il veut, le premier jet
  réussi remporte le Pokémon. Les balls ratées sont définitivement perdues. Le paiement, le tirage et
  la capture se jouent d'un bloc : battu de peu, ton lancer ne coûte rien (« 💨 Ce Pokémon n'est plus
  là ! »), il n'y a rien à rembourser.
- **Délai entre deux lancers** (`capture.throwCooldownSeconds`, 3 s) : un anti-spam qui ne vaut que
  sur un Pokémon du salon, là où les dresseurs sont en concurrence. Il repart de zéro à chaque
  nouvelle apparition (tu peux lancer aussitôt sur le suivant), et une rencontre réservée (pêche,
  mue) n'en a pas.
- **Panneau de relance** : la réponse privée à un lancer porte elle-même les quatre balls et se
  **réécrit** à chaque jet, au lieu d'empiler un message par lancer. Une ball que tu as en poche
  y est marquée « offerte » (avec le nombre qu'il te reste) : elle part avant tes points. Plus besoin de remonter à
  l'annonce pour relancer — et si on y remonte quand même, le nouveau panneau remplace l'ancien :
  un dresseur n'en a jamais qu'un seul ouvert. Dès que le Pokémon n'est plus là, le panneau te le dit et retire ses
  boutons — au clic suivant : Discord ne permet pas de modifier un message privé sans que son
  destinataire n'agisse.
- **Depuis le site aussi** : l'onglet Capture du [site](../site.md) montre la même apparition et
  lance par le même chemin — même prix, même cooldown, même course.
- **4 balls** : Poké Ball (×1), Super Ball (×2), Hyper Ball (×4) et Master Ball (capture garantie,
  avec confirmation obligatoire, en tête du menu **Balls spéciales** sur Discord, devant celles de
  la [boutique](boutique.md), et juste après l'Hyper Ball sur le site). Les probabilités suivent
  la formule officielle de la génération 3, à partir du taux de capture réel de chaque espèce,
  **relevé à un plancher** (`capture.minCatchRate`, 10) : on ne peut pas affaiblir un Pokémon
  avant de lancer, et les légendaires à taux 3 n'auraient jamais été attrapés. Le plancher vaut
  partout — lancers, probabilités affichées, parc safari — et ne touche que les taux plus bas que
  lui.
- **La Master Ball renchérit à chaque achat** : `price` est celui de la première, puis chaque Master
  Ball payée en points coûte `priceGrowth` fois la précédente (×1,2 : 10 000, 12 000, 14 400… avec le
  prix par défaut). Le compte est **propre à chaque dresseur** et ne redescend jamais. Les Master
  Balls offertes ne le font pas avancer, ni un lancer remboursé du temps de la v1 : le
  compte se lit dans le journal des lancers, ce qu'un dresseur a réellement payé. `priceGrowth` à
  1 rend le prix fixe. Le bouton du salon ne montre donc pas de prix — il serait faux pour presque
  tous — : c'est la **confirmation** qui dit le tien, et son bouton le porte (`poke_master_ok`) :
  si ton prix a monté entre-temps (un achat depuis le site), le lancer est refusé sans rien
  débiter, avec le nouveau prix.
- **Shiny** (~1/500) : une variante de l'espèce, pas une entrée de Pokédex à part. Le Pokédex dit
  combien on en a.
- **Le sexe se voit dès l'apparition** : l'annonce le montre (« Un Pikachu ♀ sauvage apparaît ! »),
  et c'est celui qu'aura l'individu capturé. Même chose pour les rencontres du parc safari.
- **Chaque capture est un individu** : son sexe est tiré selon l'espèce, et la ball qui l'a emporté
  reste attachée à lui (voir [Individus](individus.md)).
- **🔒 Espèces hors pool** : celles dont le poids d'apparition est nul dans le pool sauvage **et**
  dans celui du parc ne peuvent s'obtenir que par évolution. Le Pokédex et les fiches les marquent d'un
  cadenas, sans quoi on peut chasser des mois un Mackogneur qui n'apparaîtra pas. Le marqueur est
  *calculé* à partir des mêmes poids que les tirages, jamais recopié : mettre `weightsByStage.3` à
  zéro verrouille tous les stades 3 et le cadenas suit.
- **Bouton « ℹ️ Infos du Pokémon »** sur chaque apparition : un message Discord étant identique
  pour tous ses lecteurs, ce bouton ouvre à chacun en privé la fiche de l'espèce — type, rareté,
  chances à la Poké Ball, répartition mâle/femelle avec les sexes qu'il en a déjà, et toute la lignée évolutive avec ce qu'il en
  possède déjà ; devant un Zarbi, si sa lettre est déjà dans sa boîte (« 🆕 Le Zarbi B te
  manque ! »), shiny ou non — suivie de
  **son solde de points et des balls qu'il a en poche**, l'autre question qu'on se pose devant une
  apparition. `/solde` affiche le même embed. La fiche seule s'ouvre aussi avec `/pokedex <espèce>`.
- **Une seule apparition à la fois, sans verrou** : la revendication, la fuite du Pokémon en place et
  la naissance du suivant tiennent dans une seule transaction, que la base fait passer l'une après
  l'autre. Dix messages simultanés ne font apparaître qu'un Pokémon, et un redémarrage au mauvais
  moment ne perd plus l'annonce : elle part au retour du bot.
- **L'annonce finit toujours sur ce que dit la base.** Ses réécritures passent une à une, le
  contenu relu au moment d'écrire : un rafraîchissement parti juste avant la capture ne peut plus
  reposer l'embed « actif » par-dessus celui de la victoire. Discord qui refuse une fois se
  réessaie (`publicMessages.retries`) ; une panne qui dure, ou un redémarrage au mauvais moment,
  se rattrape toutes les cinq minutes et au démarrage, pour tout ce qui s'est terminé dans les
  `repairWindowHours` (24 h). Même chose pour les offres d'échange, les parcs safari, les objets
  au sol et les directs du safari.
- À la capture comme à la fuite, l'embed affiche les **participants** avec les balls que chacun a
  lancées — `🥇 @Hoolan (1×🟡 2×🔵)` — et le total des points brûlés part en pied de page. La
  capture s'annonce par la ball qui l'a emportée et nomme son vainqueur dans la même ligne. Cette
  ligne est la *description* de l'embed et non son titre : Discord n'y rendrait ni les emoji du
  serveur ni les mentions.
