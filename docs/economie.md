[← README](../README.md)

# 💰 Économie

Les points se gagnent au fil des messages, sur le serveur comme en message privé au bot
(`messagePointsDistribution` : les premiers de la journée rapportent plus, avec une heure de carence
entre deux messages récompensés, `messagePoints.cooldownMinutes`) et se dépensent dans les paris, les
Pokémon et le parc safari. La journée commence à minuit, heure de Paris : le premier message après
minuit rapporte le premier palier, même moins d'une heure après celui de la veille. Les bots ne
gagnent rien. La commande `/solde` affiche le solde actuel, les balls en poche et un compte à rebours
(`<t:...:R>`) indiquant dans combien de temps on peut à nouveau gagner des points (ou confirme qu'ils
sont disponibles dès maintenant) ; ce compte à rebours se calcule avec la règle même du gain. Sur son
propre solde, elle rappelle aussi la [loterie](pokemon/loterie.md) du jour tant qu'elle n'a pas été
tentée, et les récompenses de [quêtes](pokemon/quetes.md) à réclamer. `/classement` montre les dix plus gros soldes.

Le pot commun (une cotisation hebdomadaire redistribuée en parts égales) a été retiré : plus aucun
prélèvement n'a lieu. Son historique reste en base (`points_redistributions`, et la source
`redistribution` du journal des points).

## Inflation

À l'ouverture de la **3ᵉ génération**, les balls et la pêche coûtent **10 % de plus**, arrondi à la
dizaine, et l'entrée du parc safari **20 %**. **Les gains ne bougent pas** : messages, reventes et
surplus d'objets rapportent autant qu'avant. La **Master Ball** (son prix monte déjà à chaque achat)
et les **évolutions** (déjà chères) gardent leurs prix.

| Coût | Avant | Dès la 3ᵉ génération |
|---|---|---|
| Poké Ball, Super Ball, Hyper Ball | 100, 200, 400 | 110, 220, 440 |
| Appât Ball, Catalyseur Ball | 230, 300 | 250, 330 |
| Lancer de canne | 100 | 110 |
| Entrée payante du parc safari | 5 000 | 6 000 |

Les taux sont `pokemon.inflation.rates.3` (balls et pêche, 0,1) et `pokemon.inflation.safariRates.3`
(0,2) ; à 0, pas de hausse. L'arrondi est `pokemon.inflation.roundTo`. Les autres réglages de prix,
que montre `/admin config-voir`, restent ceux **d'avant la hausse** : elle s'ajoute par-dessus. Les
autres pages citent aussi ces prix de départ.

## Paris

`/bet question option1 option2 [option3…5]` ouvre un pari classique, `/estimate question` un pari
d'estimation (le plus proche gagne). La réponse à la commande est le message du pari, posté dans le
salon et qui appelle le rôle des paris (`bet_role_id` dans `instance.toml`, `DISCORD_BET_ROLE_ID` en
v1 ; absent, personne n'est appelé).

- **Miser** : un bouton par option ouvre une modale (le solde y est rappelé). On mise sur une seule
  option et l'on peut y rajouter des points, jamais changer de camp ; le créateur ne parie pas sur son
  propre pari. Une estimation se modifie tant que le pari est ouvert : seule la différence de mise est
  débitée, ou remboursée si elle baisse. Le message montre en direct la part de chaque option (ou la
  liste des estimations).
- **Saisie** : un nombre entier, les espaces sont ignorées (« 1 000 » vaut mille). La v1 s'arrêtait
  au premier blanc et misait 1 point ; « 12abc » ou « 1e3 », qu'elle lisait 12 et 1, sont refusés.
- **Terminer** (créateur seul, « Déclarer le résultat ») : pour un pari classique, un menu propose
  l'option gagnante, la clôture des mises (le résultat viendra plus tard) ou l'annulation (chacun est
  remboursé) ; pour une estimation, une modale demande la bonne réponse. Le résultat est publié dans le
  salon du pari.
- **Gains** : les gagnants (l'option gagnante, ou les estimations les plus proches, ex æquo compris)
  se partagent toute la cagnotte au prorata de leur mise, arrondi vers le bas ; ce que la division
  laisse, et toute la cagnotte quand personne n'a gagné, revient à la banque. Le calcul est entier et
  exact : la v1, en flottant, perdait un point quand une part tombait juste (29 et 71 points seuls sur
  l'option gagnante recevaient 28 et 71).
- **Une seule fin** : annuler ou résoudre revendique le pari dans la transaction qui rembourse ou
  paie. Deux résolutions croisées (deux menus ouverts, une modale envoyée deux fois) ne paient jamais
  deux fois : la seconde répond « Ce pari vient d'être terminé. ». Une modale de mise envoyée après la
  clôture ne prend rien.
- **`/betstats [user]`** : total misé et plus gros gain d'un membre, volume misé et record du serveur,
  pour l'année en cours (la base de stats bascule au 1er janvier, comme en v1). Une mise compte à la
  résolution du pari, pas à l'annulation.
- Un pari ouvert à la bascule garde son message v1 : ses boutons marchent, mais le message n'est plus
  réécrit (une modification ne fait pas passer un message existant aux composants v2) ; son résultat
  est publié.

## Journal des points

Chaque mouvement de solde laisse une ligne dans `points_log` (dresseur, mouvement, solde après,
origine, date) : messages, paris, lancers, parc, évolutions, pot commun, `/admin points`. Une seule
fonction du code bouge un solde, et elle écrit le journal dans la transaction du mouvement : aucun
chemin ne peut l'oublier, et un mouvement annulé n'y laisse rien. L'historique de la v1 y est repris
par `pcr migrate-v1`, sous l'origine `v1`.

Le journal alimente la [courbe des points](site.md#administration) de la page Admin du site.
