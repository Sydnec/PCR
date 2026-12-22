[← README](../README.md)

# 🖥️ Site web

Première ébauche de l'interface web du jeu Pokémon, sur **pokepcr.simonbourlier.fr**. Il suffit de
se connecter avec son compte Discord ; seuls les membres du serveur qui portent le **rôle par
défaut** (`DEFAULT_ROLE_ID`, celui que reçoit tout nouveau membre) entrent. Un membre qui perd ce
rôle, ou quitte le serveur, perd l'accès aussitôt, sans attendre la fin de sa session. Le bouton
**🖥️ Site** du Centre Pokémon et de `/pokemon` en ouvre le lien.

| Page | Contenu |
|---|---|
| **Capture** (accueil) | Le Pokémon qui apparaît dans le salon Discord, en direct, avec son sexe et ses balls juste en dessous : rareté, types et difficulté en couleur, chances par ball (ton solde et tes balls en poche restent dans la colonne des onglets), et sa lignée avec ce que tu en possèdes (la fiche du bouton « Infos du Pokémon »). Une ball hors de portée est grisée, sauf si tu en as en poche. On lui **lance ses balls** comme depuis Discord ; une capture s'annonce dans une notification, avec l'objet qu'il tenait. Un Zarbi dit si tu as déjà sa lettre, et ses lettres (26, 28 dès la 3ᵉ génération) s'affichent sous sa lignée, la sienne cerclée. Une apparition qui ne brille que pour les porteurs du [Charme Chroma](pokemon/charme.md) le dit, et s'affiche shiny pour eux. Ce qu'un Pokémon a laissé tomber s'affiche **au sol**, sous les balls (ou sous le dernier Pokémon parti), à **ramasser**. Sur le côté : le journal des lancers, la **Pêche** (2ᵉ génération) et le bouton du **parc safari**. Quand ça mord, la touche réservée à toi passe en tête de page, avec le temps qu'il lui reste. |
| **Parc safari** | La visite du parc, ouverte depuis la Capture : la rencontre, ses chances et le risque qu'elle détale, la lignée du Pokémon avec ce que tu en possèdes (comme sur la Capture, lettre de Zarbi comprise), et les trois actions de Discord (Safari Ball, appât, fuite). Tes prises s'affichent sur le côté, et le bilan à la fin. |
| **Boîte** | Ton PC : des boîtes de cases où tu ranges tes Pokémon comme tu veux. Une case ne montre que le sprite ; un clic ouvre la fiche (provenance, place, lignée, valeur), d'où l'on **surnomme**, **déplace**, **verrouille**, **expose en vitrine**, **revend** ou **fait évoluer** le Pokémon. |
| **Pokédex** | Toutes les espèces des générations ouvertes, celles qu'on possède en couleur, avec une recherche et des **filtres** (rareté, génération, type, obtention, shiny possédé) rangés sous le bouton « Filtres », qui dit combien sont posés, et qui restent dans l'adresse. La fiche d'une espèce montre sa lignée, ce que tu en possèdes et les sexes que tu en as déjà ; une espèce déjà dans ton Pokédex, shiny ou non, a un bouton **Shiny** qui montre sa version chromatique. |
| **Boutique** | Les balls spéciales (Appât Ball, Catalyseur Ball), comme la Boutique du Centre Pokémon : prix, effet, ce que tu en as sur le maximum, ce que tu en as acheté aujourd'hui sur le quota du jour, et l'achat par quantité. L'onglet n'apparaît qu'à l'ouverture de la 2ᵉ génération. Sur la Capture, toutes les balls s'affichent d'un coup, sans le bouton **Balls spéciales** de Discord, dans le même ordre : les ordinaires, la Master Ball, puis ces balls. |
| **Sac** | Le solde, la **loterie du jour** (le tirage du bouton Loterie du Centre ; l'onglet porte une pastille tant qu'il reste à jouer) et les objets. Un objet qui se revend montre son prix à l'unité et un bouton **Revendre** : on choisit la quantité, le total s'affiche avant de confirmer, comme le menu **💰 Revendre un objet** du Sac sur Discord. |
| **Quêtes** | Les [quêtes](pokemon/quetes.md) du jour et de la semaine, leur avancée et leur récompense, et le bouton qui réclame tout ce qui est fini. L'onglet porte le nombre de récompenses qui attendent. |
| **Œuf** | L'œuf qui couve, ou le formulaire pour en **pondre** un. |
| **Échanges** | Les offres encore ouvertes : celles qui t'attendent (l'onglet en porte le compte), celles ouvertes à tous et les tiennes, chacune avec ce que chaque côté donne et son échéance. On y **accepte**, **refuse**, **annule** ou **contre-propose** comme avec les boutons du message de l'offre, et on y **propose un échange** : avec qui (ou ouvert à tous), ce que tu donnes (un Pokémon de ta boîte, des points, un objet de ton sac) et ce que tu demandes (une espèce, des points, un objet, ou « à son choix » pour une offre ouverte à tous). Voir [Échanges](#échanges). |
| **Vitrine** | Ta vitrine, comme `/pk vitrine` : les Pokémon que tu exposes, à ranger en glissant l'un sur l'autre (ou « Déplacer » puis la place voulue, au doigt) ou à retirer. Les vitrines des autres se regardent dans **Dresseurs**. Un Pokémon s'expose depuis sa fiche dans la boîte, avec l'étoile. La publier dans un salon se fait sur Discord. |
| **Dresseurs** | Tous les dresseurs — ceux qui ont au moins un Pokémon —, du plus grand Pokédex au plus petit, avec une recherche. Un clic ouvre le profil : son **Pokédex** et sa **vitrine**. Rien que de la lecture, que Discord montre aussi avec un membre (`/pokedex membre:`, clic droit › Pokédex, `/pk vitrine voir`). Le dresseur et l'onglet ouverts sont dans l'adresse (`/dresseurs?user=…&onglet=vitrine`), pour partager un lien. |
| **Infos** | Les règles en bref, rangées par thème avec un sommaire : gagner des points (points, loterie), attraper (apparitions et raretés, chances de capture par ball et par difficulté, boutique, Charme Chroma), safari et pêche (cannes et leurs prises les plus probables), faire grandir sa collection (starter de génération, évolution, œufs, verrou, objets), échanger et revendre, et les commandes `/pk` par thème. Chaque carte donne d'abord ses chiffres clés, puis le détail. Une génération programmée est annoncée avec sa date ; ses règles (pêche, boutique, starter) n'apparaissent qu'à son ouverture. Chaque chiffre vient des réglages en cours. |

Le site ne fait rien que Discord ne fasse pas : tout reste faisable avec `/pk`, sauf le rangement
du PC (places, noms des boîtes, surnoms), réservé au site parce qu'il ne change rien au jeu.

Sur un écran large, les onglets et ton porte-monnaie (solde et balls en poche) tiennent dans une
colonne rouge à gauche, réduite à leurs pictogrammes sur un écran moyen ; sur un téléphone, le
porte-monnaie reste en haut et les onglets passent en barre en bas de l'écran.

## Échanges

Ce sont **les mêmes offres** que dans le salon : une offre proposée sur le site s'y publie comme
celles de Discord (dans le salon Pokémon), et une offre traitée d'un côté l'est de l'autre. Le
formulaire passe par le brouillon de Discord, donc par les mêmes contrôles et les mêmes refus
(stock, verrou, dernier de l'espèce, solde du destinataire, offre identique déjà ouverte) ; refusée,
l'offre ne part pas. Proposer ne débite rien : c'est l'acceptation qui déplace points, objets et
Pokémon, **tout d'un bloc ou rien**. Une offre qui demande une espèce sans désigner l'individu fait
choisir, à l'acceptation, lequel part (jamais un verrouillé ni le dernier). Une offre « à son
choix » ne s'accepte pas telle quelle : on y répond par une proposition, comme avec le bouton
Discord.

## Capture

C'est **la même apparition** que dans le salon, et la même course : un lancer du site passe par
le même chemin que les boutons Discord. Même prix, balls offertes utilisées d'abord, même
cooldown (alterner Discord et le site ne fait pas lancer plus vite), et un seul vainqueur quelle
que soit la porte. L'annonce du salon suit : le journal des lancers et la capture s'y affichent
comme d'habitude. La Master Ball demande une confirmation, comme sur Discord, et le site affiche son prix à
toi : il monte à chaque achat (voir [la capture](pokemon/capture.md)).

La page se met à jour **en direct** : dès qu'un Pokémon apparaît, est lancé, capturé ou s'enfuit, ou
qu'un objet tombe ou se ramasse, elle relit l'apparition. En secours, elle la relit aussi toutes les
`web.spawnRefreshSeconds` (5 par défaut), seulement quand elle est ouverte et visible, et avec elle
le solde et les balls en poche : des points gagnés sur Discord s'affichent sans recharger.
Changer de page relit aussi le solde. Les apparitions naissent toujours de l'activité du salon Discord.

## Parc safari

Le bouton du parc, sur le côté de la Capture, fait ce que fait `/pk safari` :

- une visite en cours se **reprend** ;
- un parc ouvert (l'événement public, ou un parc qui t'est réservé) s'**entre gratuitement**,
  comme avec le bouton de son message ;
- sinon, il propose d'**acheter une entrée**, après confirmation : avec un Ticket Safari s'il y en
  a un dans le sac, sinon avec des points. Il est grisé quand le solde ne suffit pas, ou pendant
  le délai entre deux entrées achetées.

Dès que plusieurs générations sont ouvertes, l'entrée (gratuite ou à sa confirmation) montre une
bascule par génération, toutes allumées : les rencontres ne viendront que des générations
laissées allumées, et la dernière ne s'éteint pas.

La visite est **la même** que sur Discord : une visite commencée sur le site se reprend avec
`/pk safari`, et inversement. Chaque action passe par le même chemin que les boutons, avec le même
jeton : un double clic ne joue qu'une fois, et une action déjà jouée ailleurs est refusée.

À la fin de la visite, le bouton **« Partager dans le salon Pokémon »** publie le bilan : c'est le bot
qui poste, signé de ton pseudo et de ton avatar, comme avec le bouton Discord. Le verrou est le même :
un bilan partagé d'un côté ne l'est plus de l'autre. Le bouton n'est là que sur l'écran de fin, un
rechargement de la page le fait disparaître.

L'écran de fin liste aussi les prises avec leur état dans la boîte (verrouillé, dernier de son
espèce, prix de revente). On coche celles qu'on veut, ou **Tout**, puis **Verrouiller**,
**Déverrouiller** ou **Revendre** (après confirmation) d'un coup, par les mêmes chemins que la boîte :
un verrouillé ou le dernier de son espèce reste, et les refus s'affichent sous la liste. Une prise
partie depuis (revendue, échangée) reste listée, grisée et sans case.

Pendant la visite, **« Partager en direct »** (sur le côté) publie la partie dans le salon Pokémon et
la fait suivre à chaque action, comme le bouton Discord : même message, même verrou que le bilan,
qui finit par le remplacer.

## Boîte PC

Des boîtes de `pokemon.pc.slotsPerBox` cases (30), sur `columns` colonnes (6). Il y en a au moins
`minBoxes` (8), et toujours une vide, non archivée, après la dernière occupée, jusqu'à `maxBoxes` (60).

La fiche d'un Pokémon réunit ses actions en haut, sous son nom : le champ du surnom, l'interrupteur
du verrou, puis des boutons à icône (déplacer, revendre, faire évoluer, échanger, nommés dans leur bulle).
Revendre et faire évoluer ouvrent une bande qui dit ce qu'il en coûte, à valider ou annuler ; sur
une lignée à embranchement, la forme s'y choisit en cliquant sur son sprite, et un objet d'évolution
qu'on a en poche (Super Bonbon, Évolyte, Catalyseur…) en cliquant sur son image. Quand il manque
des exemplaires à sacrifier, **Métamorph en renfort** s'y propose comme sur Discord, avec ce qu'il en
part. Échanger ouvre la proposition d'échange avec ce Pokémon à donner. Un bouton grisé l'est
parce que le Pokémon est le dernier de son espèce, ou verrouillé : la note sous la barre le dit.

- **Ranger** : glisser un Pokémon sur une case, ou choisir « Déplacer » dans sa fiche puis
  toucher la case voulue (au doigt, le glisser-déposer n'existe pas). Sur une case occupée, les
  deux échangent leur place. Glisser sur une flèche change de boîte.
- **Chercher** dans toutes les boîtes : nom, forme (« Zarbi B »), surnom, numéro du Pokédex ou
  `#numéro` de l'individu, et les mêmes filtres que le Pokédex, plus le sexe, le shiny et l'état
  (verrouillé, fertile, en vitrine). Ce qui ne répond pas s'estompe, le menu des boîtes dit combien
  chacune a de résultats, et les flèches du bandeau sautent d'une boîte de résultats à l'autre. Les
  filtres s'ouvrent sous le bouton « Filtres » et restent dans l'adresse. Sur un écran large, la
  recherche, les outils (sélection, rang de la boîte) et leurs bandeaux tiennent dans une colonne à
  droite de la boîte ; sur un téléphone, ils passent au-dessus.
- **Agir sur plusieurs Pokémon** : « Sélectionner plusieurs », puis toucher les Pokémon à cocher, dans
  une ou plusieurs boîtes — ou « Toute la boîte », ou « Tout sélectionner » sur les résultats d'une
  recherche. Une barre reste collée en bas de l'écran avec le compte et les actions groupées :
  - **Ranger** dans la boîte choisie : ils prennent ses cases libres, dans l'ordre où ils étaient
    rangés, puis **débordent dans les boîtes suivantes**, archivées exceptées ; ceux qui y sont déjà
    restent. Faute de place jusqu'au plafond, rien ne bouge et le refus donne les chiffres.
  - **Verrouiller** ou **Déverrouiller** les cochés d'un coup.
  - **Revendre** : le bouton dit ce que rapporteraient ceux qui peuvent partir (ni verrouillés, ni
    derniers de leur espèce), à confirmer. Chacun part par le chemin de la revente : un refus n'arrête
    pas les autres, et le message dit combien sont restés et pourquoi.
  - **Échanger**, avec un seul Pokémon coché (et pas verrouillé) : le formulaire d'offre s'ouvre, ce
    Pokémon déjà dans « Tu donnes ».
- **Déplacer une boîte** : « Déplacer la boîte » puis son nouveau rang. Elle y part **entière**, avec
  son nom, son archivage et ses Pokémon (chacun garde sa case), et celles d'entre les deux se
  décalent d'un cran, comme des onglets.
- **Ranger par numéro** : le bouton du même nom, à confirmer, range tout le PC dans l'ordre du
  Pokédex, le normal avant le shiny, sans trou depuis la première case. Les boîtes archivées sont
  sautées et gardent leurs Pokémon ; les autres boîtes gardent leur nom. Ce n'est jamais fait
  d'office : sans ce bouton, chacun range comme il veut.
- **Nommer une boîte** : un clic sur son nom (`boxNameLength` caractères, 20) ; vide, elle reprend
  son nom par défaut.
- **Archiver une boîte** : le bouton au carton, à côté de son nom, la range à part. Elle passe en
  fin de liste, dans le groupe « Archivées » du menu, qui est le seul chemin vers elle : les flèches
  passent d'une boîte ordinaire à l'autre, et d'une archivée à l'autre. Sans boîte dans l'adresse, la
  page s'ouvre sur la première qui n'est pas archivée. Les nouveaux Pokémon n'y
  arrivent pas d'eux-mêmes — sauf si toutes les autres cases sont prises jusqu'au plafond, plutôt
  que d'en perdre un —, mais on peut toujours y en ranger. Une boîte vide ne s'archive pas, et une
  archivée garde son nom et ses Pokémon ; elle compte dans le plafond de `maxBoxes`.
- **Surnommer un Pokémon** depuis sa fiche (`nicknameLength` caractères, 20) ; vide, il reprend le
  nom de son espèce.
- Surnom comme nom de boîte s'enregistrent **en sortant du champ**, ou sur Entrée, sans bouton ;
  Échap abandonne.
- **Verrouiller un Pokémon** depuis sa fiche, comme sur Discord (`/pokemon` › Boîte) : il ne part plus (ni revente, ni
  échange, ni sacrifice) et porte un bouclier dans sa case. Il peut encore évoluer : la bande
  d'évolution le rappelle, et la valider vaut confirmation.

La fiche d'une espèce à formes, comme Zarbi, montre toutes ses lettres sous la lignée : celles qu'on
possède en couleur, les autres en silhouette. Chaque Zarbi a son image, dans sa case comme sur sa
fiche.

Un Pokémon garde sa place et son surnom quand il évolue. Reçu en échange, il garde son surnom et
prend la première case libre hors des boîtes archivées ; une capture ou une éclosion aussi. Le
Pokédex ouvre la boîte sur une espèce (`/boite?species=25`) et en surligne les exemplaires, en
signalant ceux qui dorment dans une boîte archivée.

## Administration

Pour `SYDNEC_USER_ID` seulement, un onglet **Admin** montre la courbe des points puis la
configuration.

**Points.** La courbe des soldes, lue dans le [journal des points](economie.md#journal-des-points),
sur 24 h, 7, 30 ou 90 jours, ou depuis le début du journal. Les dresseurs se cochent un à un, du
plus riche au plus pauvre (un filtre et « Tout cocher / Tout décocher » agissent sur ceux qu'il
montre) : **Somme** additionne leurs soldes en une courbe — tout le monde coché, ce sont les points
en circulation —, **Séparées** trace une courbe par dresseur, huit au plus, chacune gardant sa
couleur quand les autres vont et viennent. Survoler (ou toucher) la courbe donne la valeur de
chacun à cet instant ; un tableau reprend les valeurs en chiffres.

**Configuration.** La configuration du bot en arbre : les
branches se déplient, chaque réglage montre sa valeur courante et, s'il en a changé, sa valeur par
défaut. Un filtre cherche dans les chemins (`shiny`, `price`…), et « Modifiés seulement » ne garde
que ce qui s'écarte des défauts. Un réglage s'enregistre par le même chemin que `/admin config`,
avec les mêmes refus (type, bornes, clé inconnue), et s'applique aussitôt. L'API vérifie
l'identifiant à chaque requête : le lien masqué n'est qu'un confort.

## Fonctionnement

- Des fichiers statiques dans `web/`, sans compilation ni dépendance : `git pull` le met à jour en
  même temps que le bot.
- C'est le bot qui les sert, sur le port de l'API : tout ce qui n'est pas sous `/api/` vient de
  `web/`, et une adresse de page (`/boite`, `/pokedex`…) renvoie `index.html`.
- Aucune règle de jeu dans le site : il affiche ce que renvoie l'[API](api.md) et lui confie
  chaque action, avec les mêmes refus que les commandes.
- Des images plutôt que des emojis : sprites et objets de PokéAPI (le nom de l'image d'un objet
  est son `sprite` dans la configuration), pictogrammes dessinés en SVG. Seuls les emoji du
  serveur Discord (les balls) restent des emoji.
- Politique de sécurité stricte : seuls les scripts et styles du site s'exécutent. Les images
  viennent du dépôt de sprites de PokéAPI et du CDN de Discord (avatars, emoji des balls). Aucun
  HTML n'est injecté : un pseudo ne peut rien exécuter.

## Mise en ligne

```
Navigateur → Cloudflare → VM cloudflared → VM Nginx Proxy Manager → VM du bot (web.listen)
```

1. **Discord** (portail développeur → OAuth2) : noter le *Client Secret* et ajouter la redirection
   `https://pokepcr.simonbourlier.fr/api/auth/callback`.
2. **VM du bot** : dans `/etc/pcr/instance.toml`,
   ```
   [web]
   listen = "<IP locale de la VM du bot>:8787"
   public_url = "https://pokepcr.simonbourlier.fr"
   ```
   et dans `/etc/pcr/pcr.env`, `DISCORD_CLIENT_SECRET=<Client Secret>`. L'IP locale est
   indispensable ici : Nginx Proxy Manager est sur une autre machine. Redémarrer ensuite le bot.
   Ouvrir ce port **à la seule VM du proxy** (avec ufw, par exemple :
   `sudo ufw allow from <IP de la VM NPM> to any port 8787 proto tcp`).
3. **Nginx Proxy Manager**, un *Proxy Host* :
   - *Domain* `pokepcr.simonbourlier.fr` ;
   - *Scheme* `http`, *Forward* `<IP de la VM du bot>` : `8787` ;
   - pas de *Force SSL* si cloudflared parle en HTTP au proxy : Cloudflare s'occupe du HTTPS, et
     les deux redirections tourneraient en boucle.
4. **cloudflared**, un *Public hostname* : `pokepcr.simonbourlier.fr` vers
   `http://<IP de la VM NPM>:80`. N'exposer que ce nom, jamais l'administration de NPM (port 81).
5. **Cloudflare** : activer *Always Use HTTPS* et désactiver *Rocket Loader*, qui injecte un
   script que la politique de sécurité du site bloque. Aucune règle de cache à ajouter : le site
   se revalide à chaque visite, l'API répond `no-store`.

Pour vérifier : `https://pokepcr.simonbourlier.fr/api/health` répond `{"ok":true,…}`.

## Sécurité du montage

- L'API ne se fie à aucun en-tête du proxy (ni IP ni `X-Forwarded-*`) : tout passe par la
  connexion Discord et le cookie de session. Atteindre le port en direct ne donne rien de plus que le
  site. Le pare-feu le réserve quand même au proxy.
- Entre le proxy et le bot, le trafic passe en HTTP sur le réseau local, cookie de session
  compris. C'est acceptable sur un réseau de confiance ; sinon, isoler les VM dans un VLAN.
- Cloudflare déchiffre le trafic, c'est le principe du tunnel. En échange, aucun port entrant
  n'est ouvert.
