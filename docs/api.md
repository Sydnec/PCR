[← README](../README.md)

# 🌐 API web

L'API du [site web](site.md). Elle tourne dans le même processus que le bot, sur la même base, et
appelle **les mêmes fonctions que les commandes Discord** : le site et Discord ne peuvent pas se
contredire, et tout ce que fait l'un reste faisable par l'autre.

Elle tourne toujours avec le bot. Le même serveur sert le site (`web/`, embarqué dans le binaire)
pour tout ce qui n'est pas sous `/api/`.

## Mise en service

La mise en ligne pas à pas est dans [site.md](site.md#mise-en-ligne). Dans `instance.toml`,
section `[web]` :

- `listen` — adresse et port d'écoute (l'IP locale si le proxy est sur une autre machine) ;
- `public_url` — adresse publique du site, sans barre finale ; le retour de Discord vit dessous ;
- `discord.application_id`, `discord.guild_id` et `discord.default_role_id` servent aussi au site,
  `discord.admin_user_id` en est l'administrateur.

Dans l'environnement (`/etc/pcr/pcr.env`) : `DISCORD_CLIENT_SECRET`. Sans lui, le site sert ses
pages, mais personne ne peut se connecter.

Réglages à chaud (`/admin config`) : `web.sessionHours` (168), `web.writesPerMinute` (60),
`web.spawnRefreshSeconds` (5, de 2 à 60), `web.accessDenialCacheSeconds` (60, de 0 à 3 600),
`web.accessCacheSeconds` (60, de 0 à 600).

## Connexion

Le compte web **est** le compte Discord (portée `identify` seulement), et seuls les membres du
serveur qui portent le rôle `DEFAULT_ROLE_ID` obtiennent une session. C'est revérifié à chaque
requête connectée : un membre parti ou privé du rôle reçoit un `401` qui ferme sa session. Si
Discord ne répond pas, c'est un `502`, et la session reste. Pour ne pas interroger Discord à chaque
clic, un accès accordé est retenu `web.accessCacheSeconds` (un membre privé du rôle sort au plus tard après ce
délai), et le refus d'un membre parti `web.accessDenialCacheSeconds` (s'il revient sur le serveur,
il entre au plus tard après ce délai). Rendre le rôle à un membre présent prend effet aussitôt.

| Route | Effet |
|---|---|
| `GET /api/auth/login?back=/page` | Redirige vers Discord ; revient ensuite sur `/page` (chemin du site uniquement). |
| `GET /api/auth/callback` | Retour de Discord : pose le cookie de session (`pcr_session`, HttpOnly, SameSite=Lax). En cas d'échec, renvoie sur `/?connexion=expiree`, `refusee`, `discord`, `membre` ou `role`. |
| `POST /api/auth/logout` | Ferme la session (`204`). |

## Lecture

Toutes les réponses sont en JSON. `:userId` vaut `me` ou un identifiant Discord ; les routes marquées
🔒 exigent une session.

| Route | Réponse |
|---|---|
| `GET /api/health` | `{ ok, generation }` |
| `GET /api/me` 🔒 | `{ user, balance, balls, egg }` — `user.admin` pour `SYDNEC_USER_ID` |
| `GET /api/species` | `{ generation, rarities, species: [...] }` — espèces des générations ouvertes ; `rarities` : `{ key, label }` du commun au légendaire |
| `GET /api/species/:id` | fiche + `chain` (lignée) |
| `GET /api/catalogue` | `{ balls, items, types }` — clés, noms et emoji (`<:nom:id>` pour ceux du serveur), couleur de chaque type |
| `GET /api/rules` | Les règles en chiffres pour la page Infos (`modules/pokemon/rules.js`) : `points`, `spawn` (dont `rarities`, part de chaque rareté), `capture` (balls et `table` des chances par difficulté), `items` (`held`, `lottery`, `lot`, `sellValue`), `lottery`, `evolution`, `eggs`, `trade`, `sell`, `lock`, `safari`, `shop` (balls spéciales en vente), `fishing` (cannes, avec les espèces les plus probables de chacune), `starters` (lignées proposées et paliers du Pokédex), `generation` et `nextGeneration` (la prochaine ouverture programmée, ou null), et les `commands` /pk. Lus dans la configuration ou calculés par les fonctions des tirages |
| `GET /api/species/:id/evolution?targetId&helper&pokemonId` | coût d'une évolution : `{ targets, target, branching, sacrifices, required, points, traded, helper, helpers, ditto }` — `traded` : connecté avec `pokemonId`, cet individu a été reçu en échange et évolue gratuitement (`points` et `sacrifices` à 0) ; `required` compte celui qui évolue et celui qui reste, shiny ou non ; `targets` les formes ouvertes sans objet ; `helpers` les objets utilisables sur l'espèce (`key`, `label`, `image`, `quantity`, `target` : la forme qu'il donne, `choose` : il laisse choisir la forme sans supplément). Une espèce qui n'évolue qu'avec un objet (Onix) répond 409 avec `needs` (les noms des objets) et `helpers`. `ditto` (nouveau en v2, connecté avec `pokemonId` et sans `helper`) : Métamorph en renfort pour cet individu, `{ key, speciesId, dittos, held, text }`, ou `null` quand ses exemplaires suffisent ou qu'il n'y en a pas assez ; `key` se passe en `helper` à `POST /api/me/evolve` |
| `GET /api/users/:userId/pokedex` 🔒 | `{ dexSize, entries: [{ speciesId, shiny, count, firstCaughtAt }] }` |
| `GET /api/users/:userId/box` 🔒 | `{ total, page, pages, pageSize, items }` |
| `GET /api/users/:userId/inventory` 🔒 | `{ items: [{ key, label, emoji, description, count, sellValue }] }` — `sellValue` : le prix de revente à l'unité, `null` pour un objet qui ne se revend pas |
| `GET /api/me/egg` 🔒 | `{ egg }` ou `{ egg: null }` — `egg.shinyParents` et `egg.shinyFactor` : le bonus de shiny des parents ; `egg.charmFactor` : celui du Charme Chroma du dresseur |
| `GET /api/me/egg/parents` 🔒 | `{ parents: [{ speciesId, shiny, sex, count, babyId }] }` — les parents possibles, groupés comme l'autocomplétion de `/pk oeuf` : individus fertiles d'une famille à bébé et Métamorph (`babyId: null`), sur toute la boîte. Un groupe se passe à `POST /api/me/eggs` en `{ speciesId, isShiny, sex }` |
| `GET /api/users/:userId/showcase` 🔒 | `{ trainer, mine, slots, pokemon }` — la vitrine d'un dresseur (`me` pour la sienne), ses Pokémon dans l'ordre |
| `GET /api/trainers` 🔒 | `{ dexSize, trainers }` — tous les dresseurs ayant au moins un Pokémon, dans l'ordre du classement : `id`, `name`, `avatar`, `species` (espèces distinctes), `shinies`, `total`, `showcase` (Pokémon en vitrine) |
| `GET /api/me/lineage/:speciesId` 🔒 | `{ lineage, forms, sexes }` — la lignée et ce que le dresseur possède de chaque maillon ; `forms`, pour une espèce à formes (Zarbi), chacune avec `key`, `name`, `icon` et `owned`, `null` sinon ; `sexes`, les sexes possibles de l'espèce (`{ sex, owned }`), `null` si elle est asexuée ou si la lecture rate |
| `GET /api/shop` 🔒 | `{ balance, limit, dailyLimit, resetsAt, balls: [{ key, label, emoji, image, price, effect, held, boughtToday }] }` (`resetsAt` : prochain minuit UTC, où `boughtToday` repart à 0) — la boutique des balls spéciales, vide avant l'ouverture de la 2ᵉ génération |
| `GET /api/spawn` 🔒 | `{ refreshSeconds, cooldownSeconds, pausedUntil, wallet, safari, spawn, fishing, last, drops }` — l'apparition du salon. `spawn.charm` (ou `null`) : elle ne brille que pour les porteurs du Charme Chroma de sa génération (`label`, `image`, `mine` : le visiteur en est un, et `spawn.shiny` est alors vrai pour lui) |
| `GET /api/events` 🔒 | Flux SSE (nouveau en v2) : un événement `refresh`, sans donnée, après chaque changement public (apparition, lancer, capture, fuite, objet au sol, parc, échanges, paris). La page relit alors ses routes ; la relecture périodique reste le secours. Le flux se ferme à l'arrêt du serveur, et le navigateur se reconnecte seul |
| `GET /api/safari` 🔒 | `{ offer, visit }` — ce que le dresseur peut faire du parc, et sa visite en cours (`null` sinon) |
| `GET /api/me/lottery` 🔒 | `{ open, pending, nextAt }` (nouveau en v2) — la loterie est-elle ouverte, le tirage du jour reste-t-il à faire, et l'heure du prochain (ms) |
| `GET /api/me/quests` 🔒 | `{ open, claimable, boards, late }` (nouveau en v2) : les quêtes du jour puis de la semaine ; `late`, celles de la période précédente dont la récompense attend encore. Un tableau : `{ scope, title, endsAt, quests: [{ text, progress, target, reward, done, claimed }] }`. `POST /api/me/quests` réclame tout ce qui attend et rend la même chose avec `message` ; un refus s'il n'y a rien |
| `GET /api/me/trades` 🔒 | `{ trades, canPropose, expiryHours }` (nouveau en v2) — les offres encore ouvertes qui te regardent, les plus récentes d'abord : `{ id, from, to, openOffer, offer, request, status, expiresAt, counterOf, needsChoice, mine, forMe, evolutions }`. Un côté : `{ kind, text }` avec `kind` `pokemon` (`speciesId`, `pokemonId`, `shiny`, `sex`, `form`, `fertile`), `points` (`amount`), `item` (`key`, `label`, `quantity`) ou `open` |
| `GET /api/me/pc` 🔒 | `{ slotsPerBox, columns, maxBoxes, boxNameLength, nicknameLength, boxes, pokemon }` — la boîte PC ; chaque boîte porte `archived` |
| `GET /api/admin/config` 🔑 | `{ status, tree }` — la configuration en arbre ; `status` : `{ ok, reason? }`, `reason` nommant les surcharges en base écartées |
| `GET /api/admin/points?days` 🔑 | `{ from, to, times, trainers: [{ id, name, balance, values }] }` — la courbe des soldes : `values[i]` est le solde à `times[i]` (240 intervalles ; avant son premier mouvement, le solde d'avant, 0 pour un nouveau venu), du plus riche au plus pauvre. `days` (1 à 3650) borne la période ; sans lui, tout le journal |

`/box` accepte `page` (à partir de 0), `pageSize` (1 à 200, 50 par défaut), `species`, `sex`
(`M`, `F` ou `none`), `fertile` et `shiny` (`true`/`false`). Un individu :

```json
{ "id": 123, "speciesId": 25, "shiny": false, "sex": "F", "form": null, "ball": "hyper",
  "origin": "capture", "fertile": true, "last": false, "obtainedAt": 1758600000000,
  "nickname": null }
```

`last` : dernier de son espèce (shiny compris), il ne peut pas partir. `locked` : verrouillé, il ne
part pas non plus. `showcased` : exposé dans la vitrine de son dresseur. `form` : sa forme pour une espèce qui en a — la lettre d'un Zarbi —,
`{ key, name, icon, sprite }` avec ses images (qui remplacent celles de l'espèce), `null` sinon ;
l'apparition, la rencontre du parc et ses captures la portent de même. Une espèce porte `obtention` (`wild`,
`evolution` ou `egg`), `obtainedBy` (nouveau en v2 : pour `evolution`, la phrase qui dit de quoi
elle évolue et avec quel objet, `null` sinon), `femaleShare` (`null` si asexuée),
`sellValue` / `sellValueShiny` (prix de revente, 0 si invendable), ses évolutions, ses
illustrations (`sprite`, `spriteShiny`) et ses petites images (`icon`, `iconShiny`).

Balls et objets portent leur `emoji` (Discord) et `image` (PokéAPI, ou `null`).

`spawn` vaut `null` sans apparition ; sinon il porte l'espèce, son `sex`, la rareté, la difficulté
(`{ level, label }`, `level` de 0 à 5), ce que le dresseur en a déjà (`owned`, normal et shiny),
sa lignée (`lineage` : chaque maillon avec son stade et ce qu'il en possède, comme la fiche
Discord), ses formes (`forms`, comme dans `/api/me/lineage` : celle de l'apparition est `form.key` ;
`null` pour une espèce sans formes ou sur une lecture ratée), les balls (`price`, `probability`, `free` = balls offertes, `usable` = en poche ou
payable avec le solde) et le journal des derniers
lancers (`throws`, avec le pseudo et l'avatar du serveur). L'objet tenu reste
secret. `last` est le dernier Pokémon parti (`CAUGHT` ou `FLED`), `drops` les objets au sol
(`claimable` : faux pour le capteur du Pokémon qui l'a lâché), et `pausedUntil` la fin d'un parc
safari qui suspend les apparitions. `wallet` (`{ balance, balls }`, comme dans `/api/me`) fait
suivre le solde à l'onglet Capture sans relire `/api/me`.

`safari` (et `offer` de `/api/safari`) : `{ enabled, session, freePark, price, actions, tickets,
retryAt, canBuy, blocked, generations }`. `session` est la visite en cours (`{ id, actionsLeft }`), `freePark`
un parc où entrer gratuitement (`{ id, expiresAt, reserved }`). `canBuy` dit si l'achat d'une
entrée passerait ; sinon `blocked` vaut `balance` (solde insuffisant) ou `cooldown` (délai entre
deux achats, jusqu'à `retryAt`). Un Ticket Safari lève les deux. `generations` liste les
générations qu'on peut viser (`{ generation, ordinal, species }` : « 1re », et le nombre d'espèces qu'y croise le parc)
dès qu'il y en a plus d'une ouverte, et reste vide sinon.

Une visite : `{ id, token, actionsLeft, actionsTotal, expiresAt, finished, catches, ball,
encounter }`. `encounter` (`null` une fois la visite finie) porte l'espèce, `shiny`, `sex`, la
rareté, `probability`, `bait` (appâts avalés), `baitFactor`, `baitCapped` (un appât de plus ne
servirait à rien), `fleeRisk`, `owned`, `lineage` (la lignée, `[{ speciesId, stage, owned }]`, comme celle d'une
apparition ; `null` sur une collection illisible) et `forms` (comme pour une apparition). `token` se renvoie avec chaque action.

Dans la boîte PC, `boxes` liste `{ box, name, custom, defaultName }` et chaque Pokémon est un
individu avec sa case, `pos` (boîte = `pos / slotsPerBox`). Un Pokémon sans place reçoit la
première libre à la lecture.

🔑 : réservé à `SYDNEC_USER_ID` (`403` pour tout autre), vérifié à chaque requête. L'arbre liste
chaque branche (`{ key, path, children }`) et chaque réglage (`{ key, path, type, current, fallback,
modified }`, plus `min` / `max` pour un nombre) ; `status` signale une surcharge illisible, comme
`/admin config-voir`. `value` est la saisie brute : un nombre, `true` / `false`, du texte, une liste
séparée par des virgules.

## Actions 🔒

Corps en JSON (`Content-Type: application/json`). Un Pokémon se désigne par `{ "pokemonId": 123 }`
ou par un groupe `{ "speciesId": 25, "isShiny": false, "sex": "F" }` — les deux formes des commandes.

| Route | Corps | Réponse |
|---|---|---|
| `POST /api/me/sell` | Pokémon, `quantity` pour un groupe (normaux seulement) | `{ sold, unit, points }` — `404` pour le Pokémon d'un autre, `409` pour un verrouillé ou le dernier de son espèce |
| `POST /api/me/sell-many` | `{ pokemonIds }` | `{ sold, points, refused: [{ id, reason }], failed }` — chacun comme `/pk revendre` ; un refus n'arrête pas les autres, une panne arrête le lot (`failed`) |
| `POST /api/me/sell-item` | `{ key, quantity? }` (1 par défaut) | `{ sold, unit, points }` — comme `/pk revendre objet` : `409` pour un objet qui ne se revend pas ou qu'on n'a pas en assez d'exemplaires |
| `POST /api/me/evolve` | `pokemonId` (celui qui évolue, un groupe répond `400` ; avec `speciesId` son espèce attendue : refus s'il a déjà évolué), `targetId?`, `helper?` (clé d'un objet, ou `metamorph`), `confirmLocked?` (obligatoire pour un verrouillé, sinon 409) | `{ pokemon, sacrificesSpent, dittosSpent, shiniesSacrificed, pointsSpent, helper, shed }` — `pokemon` est le même individu, sous sa nouvelle forme ; `shed` (nouveau en v2) : la rencontre sortie de la mue (Ningale → Munja), `{ spawnId, speciesId }`, ou `null` |
| `POST /api/me/eggs` | `{ parent1, parent2 }` | `{ egg }` |
| `POST /api/fishing/cast` | `{ rod }` | `{ ok, message, price }` — comme `/pk pecher` : un refus (points, canne, touche déjà là) est `ok: false` avec son `message`. La touche se lit ensuite dans `fishing.spawn` de `GET /api/spawn` |
| `POST /api/shop/buy` | `{ ball, quantity? }` | `{ ok, partial, bought, cost, message, balance, limit, dailyLimit, resetsAt, balls }` — comme `/pk boutique` : un refus est `ok: false` avec les chiffres ; `partial` reste faux (l'achat est tout ou rien) |
| `POST /api/spawn/throw` | `{ spawnId, ball, requireItem?, expectedPrice? }` | `{ status, message, final, remaining, pokemon }` — `pokemon.shiny` : ce qui a rejoint la boîte, Charme Chroma compris |
| `POST /api/drops/:id/claim` | `{}` | `{ item, sold }` — `409` si quelqu'un a été plus rapide, `403` pour le capteur du Pokémon qui l'a lâché |
| `POST /api/safari/enter` | `{ parkId, generations? }` | `{ resumed, visit }` — entrée gratuite dans un parc ouvert. `generations` : les générations visées (entiers) ; les fermées sont ignorées, et sans elle, ou sans aucune valable, toutes |
| `POST /api/safari/buy` | `{ generations? }` | `{ resumed, ticket, visit }` — entrée payante, au ticket d'abord |
| `POST /api/safari/action` | `{ sessionId, token, action }` | `{ outcome, message, visit }` — `action` : `BALL`, `BAIT` ou `FLEE` |
| `POST /api/safari/live` | `{ sessionId }` | `{ live: true }` — met la visite en cours en direct dans le salon Pokémon ; `409` avec `shared` quand elle est déjà partagée. La visite porte alors `live` (et `shared`) |
| `POST /api/me/pc/move` | `{ pokemonId, pos }` | la boîte PC relue — l'occupant de la case prend l'ancienne place |
| `POST /api/me/pc/move-many` | `{ pokemonIds, box }` | la boîte PC relue, avec `moved` et `skipped` (déplacés entre-temps ailleurs) — cases libres de `box` puis des suivantes non archivées ; `409` faute de place ou pour le Pokémon d'un autre |
| `POST /api/me/pc/sort` | `{}` | la boîte PC relue, avec `moved` — tout le PC rangé par numéro du Pokédex (normal avant shiny), sans trou, boîtes archivées sautées et laissées telles quelles |
| `POST /api/me/pc/boxes/:box/move` | `{ to }` | la boîte PC relue — la boîte passe au rang `to` avec son nom, son archivage et ses Pokémon, les autres se décalent ; `409` pour une boîte inexistante |
| `POST /api/me/pc/boxes/:box/name` | `{ name }` | `{ name, custom }` — vide : nom par défaut |
| `POST /api/me/pc/boxes/:box/archive` | `{ archived }` | la boîte PC relue — `409` pour une boîte vide (à archiver) ou inexistante |
| `POST /api/me/pokemon/:id/nickname` | `{ nickname }` | `{ nickname }` — vide : plus de surnom |
| `POST /api/me/showcase` | `{ pokemonId, shown, place? }` | la vitrine (comme `GET …/showcase`) — `shown` vrai l'expose (au bout, ou à la place `place`), faux le retire ; 409 si la vitrine est pleine ou s'il n'y est pas |
| `POST /api/me/showcase/order` | `{ order }` (identifiants, dans l'ordre voulu) | la vitrine — seuls les Pokémon encore exposés bougent |
| `POST /api/me/pokemon/:id/lock` | `{ locked }` (booléen) | `{ id, locked }` — verrouillé, il ne part plus (ni revente, ni échange, ni sacrifice) |
| `POST /api/me/lottery` | `{}` | `{ status, message, nextAt }` (nouveau en v2) — le tirage du jour : `status` `won`, `nothing` ou `played` (déjà joué) ; `message` rédigé comme sur Discord |
| `POST /api/me/trades` | `{ to, give, get, counterOf? }` — `to` : un identifiant (`null` : ouvert à tous) ; un côté : `{ kind: "pokemon", pokemonId }` (à donner) ou `{ kind: "pokemon", speciesId, pokemonId? }` (à recevoir), `{ kind: "points", amount }`, `{ kind: "item", key, quantity }`, `{ kind: "open" }` | `{ sent, to, counter }` (nouveau en v2) — par le brouillon de Discord ; un refus est un `409` avec son texte, et rien n'est enregistré |
| `POST /api/me/trades/:id/accept` | `{ pokemonId? }` | `{ done, message }`, ou `{ choose: { speciesId, choices } }` quand l'offre laisse choisir l'individu à donner (nouveau en v2) — tout d'un bloc : `409` et rien de débité si un côté manque |
| `POST /api/me/trades/:id/decline` | `{}` | `{ status }` (nouveau en v2) — le destinataire refuse |
| `POST /api/me/trades/:id/cancel` | `{}` | `{ status }` (nouveau en v2) — l'auteur retire son offre |
| `POST /api/admin/config` 🔑 | `{ path, value }` | `{ path, before, after }` — comme `/admin config` |

Un lancer répond toujours `200` : un raté ou un « trop tard » sont des issues du jeu, pas des
erreurs. `status` vaut `miss`, `catch`, `void` (battu, remboursé), `gone`, `cooldown`,
`insufficient`, `no-item`, `price-changed`, `unknown-ball` ou `error`. `message` est la phrase du panneau Discord,
et `final` dit qu'il n'y a plus rien à relancer. `requireItem` interdit de payer en points : c'est
la promesse d'une Master Ball annoncée offerte. `expectedPrice` (entier ≥ 0) est celle d'une ball
payée : le prix affiché à la confirmation. Si le prix du dresseur a monté depuis — la Master Ball
renchérit à chaque achat —, le lancer répond `price-changed` sans rien débiter. Le `price` des balls
d'une apparition (`GET /api/spawn`) est celui du visiteur, et `GET /api/rules` donne `priceGrowth`
(`null` pour une ball au prix fixe).

Une action du parc avec un jeton périmé (déjà jouée, ici ou sur Discord) répond `409` sans rien
consommer. `outcome` vaut `CATCH`, `MISS`, `MISS_FLED`, `BAIT`, `BAIT_FLED`, `FLED` ou
`FLEE_FAILED`, et `message` est la phrase de l'éphémère Discord.

## Erreurs

`{ "error": "message lisible" }`, avec le statut qui va : `400` requête invalide, `401` connexion
requise, `403` origine refusée ou non-membre, `404` introuvable, `409` **le jeu refuse** (dernier
exemplaire, solde insuffisant…), `413` corps trop gros, `415` corps non JSON, `429` trop d'actions,
`502` Discord injoignable, `500` erreur interne (détail dans les logs, jamais dans la réponse).

## Sécurité

- Sessions : un jeton aléatoire de 32 octets dans le cookie, seule son empreinte SHA-256 en base.
  Aucun secret à garder : se déconnecter ou perdre l'accès ferme vraiment la session. Les
  sessions échues sont purgées chaque heure.
- `state` OAuth2 aléatoire, gardé dans un cookie lié au navigateur, valable 10 minutes.
- Écritures : corps JSON obligatoire, `Origin` vérifié quand il est présent, 16 Ko maximum, limite
  par minute et par dresseur.
- Le serveur est fait pour vivre derrière le proxy : réserver son port au proxy par le pare-feu.
- Le site est servi avec une politique de sécurité stricte (voir [site.md](site.md#fonctionnement)).
