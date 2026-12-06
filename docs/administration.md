[← README](../README.md)

# 🛡️ Modération & Administration

- ~~`/autodel`~~ : abandonnée en v2 (jamais utilisée).
- `/edit` : permet au bot d'éditer un de ses propres messages. Ouverte à l'auteur du sondage comme
  aux administrateurs, elle reste donc hors de `/admin`.
- **`/admin`** : toutes les commandes d'administration sont regroupées sous une commande unique, que
  Discord masque aux non-administrateurs (`setDefaultMemberPermissions`). Le masquage n'est que du
  confort — un serveur peut rouvrir la permission — et la vérification faite à l'exécution, écrite
  une seule fois dans le routeur, fait foi. Toutes les réponses sont privées.
  - `/admin points <cible> <montant>` : crédite, ou débite avec un montant négatif. La **cible** est
    un dresseur, ou un **rôle** pour servir d'un coup tous ceux qui le portent — `@everyone` pour
    tout le serveur, les bots toujours exclus. Pour un dresseur, la réponse rappelle l'ancien et le
    nouveau solde ; un solde négatif est autorisé — il bloque les achats jusqu'à ce qu'il remonte —
    et signalé comme tel. Pour un rôle, elle donne le nombre de bénéficiaires et le total distribué,
    en une seule transaction.
  - `/admin item <cible> <objet> [quantite]` : donne un objet, ou le retire avec une quantité
    négative, à un dresseur ou à tout un rôle, comme `/admin points`. Contrairement aux points, le
    retrait a un plancher : un inventaire ne descend pas sous zéro. Sur un dresseur, la commande
    refuse plutôt que de creuser ; sur un rôle, elle épargne ceux qui n'en ont pas assez et les
    compte.
  - `/admin config <cle> <valeur>` : modifie un réglage **à chaud**, sans redémarrage.
    L'autocomplétion propose les chemins avec leur valeur courante et leur type ; le type attendu
    vient de la valeur par défaut (un compteur, un prix, des minutes ou des heures sont des entiers ;
    un poids, une chance ou un multiplicateur peuvent être fractionnaires), une clé hors
    schéma est refusée et les réglages dangereux sont bornés. Une liste se saisit séparée par des
    virgules, ou en JSON (`[…]`) quand ses éléments sont des structures (les paliers de starter). Le
    réglage est enregistré en base puis appliqué d'un bloc : aucune action ne voit une configuration
    à moitié modifiée.
  - `/admin poids [table]` : convertit les poids de tirage en probabilités réelles — apparitions
    sauvages, rencontres du parc, butin des Pokémon, loterie. Un poids n'est pas un pourcentage mais
    une part d'un total qui bouge à chaque ligne ajoutée, et la table se construit avec les
    **mêmes** fonctions que les tirages : elle ne peut pas diverger de ce qu'elle décrit. Les objets
    hors tirage (charmes, objets d'une génération fermée) sont nommés sous le titre plutôt que listés.
    Les quatre tables ne tiennent pas dans un message (4 000 caractères) : elles se répartissent en
    plusieurs, et un tableau trop long se poursuit dans un bloc « suite », en-tête répété.
  - `/admin config-voir [cle]` : valeur courante face à la valeur par défaut. Sans clé, tous les
    réglages. Un réglage en base qui ne convient plus (disparu, ou d'une valeur refusée) est signalé
    en tête : sa valeur par défaut s'applique. Le [site](site.md#administration) offre les deux en
    arbre, pour `SYDNEC_USER_ID`.
  - `/admin potcommun [simulation]` : déclenche un pot commun hors calendrier, ou simule le
    prochain sans toucher aux soldes. L'échéance hebdomadaire n'en est pas décalée.
  - `/admin purge [lien] [nombre]` : supprime les `nombre` derniers messages du salon (100 au plus),
    ou ceux qui suivent le message d'un `lien` (100 au plus par passage, la réponse prévient quand il
    en reste). Le lien doit désigner un message de **ce** salon : il se vérifie avant de supprimer
    quoi que ce soit. Comme en v1, les messages de plus de 14 jours restent (Discord ne les supprime
    pas par lots).
  - `/admin purge-membre <id>` : supprime tous les messages d'un membre, même parti, sur tout le
    serveur : salons textuels, annonces, chats vocaux, fils actifs et archivés, posts de forum. Rien
    n'est publié : la réponse privée confirme le lancement, puis le bilan arrive en MP à
    l'administrateur, avec le décompte par salon, ceux ignorés faute de droits et ceux en erreur.
    Plusieurs salons sont parcourus en même temps (`purgeMember.concurrency`, 6 par défaut), et les
    messages du membre sont supprimés au fil de la lecture, page par page ; les fils archivés
    s'inventorient pendant que les premiers salons se purgent. Les messages de moins de 14 jours
    partent par lots, les plus anciens un par un, comme Discord l'impose : sur un gros serveur, ça
    reste long. Un fil archivé n'est rouvert que s'il contient des messages du membre, puis refermé ;
    de même pour un fil qui s'archive de lui-même en cours de purge. Un salon que le bot ne peut pas
    lire est cité comme ignoré (une seule fois avec ses fils), une suppression refusée est comptée
    « impossible ». Le suivi va au journal du bot, jamais sur Discord : un point d'étape toutes les
    `purgeMember.progressLogSeconds` secondes (salons parcourus, messages lus et supprimés), et toute
    requête que Discord a fait attendre d'au moins `purgeMember.rateLimitLogSeconds` secondes. Refusée
    pour un identifiant qui n'en est pas un (17 à 20 chiffres), inconnu de Discord, pour celui du bot,
    ou si une purge du même membre tourne déjà : le refus dit alors où elle en est. Un redémarrage
    l'interrompt sans bilan : la relancer reprend ce qui reste. Le bot a besoin de « Voir le salon »,
    « Voir l'historique » et « Gérer les messages », plus « Gérer les fils » pour les fils privés et
    verrouillés.
  - `/admin pokespawn [espece] [shiny] [annonce] [ping]` : déclenche une apparition tout de suite (voir
    [Pokémon](pokemon/README.md)), même pendant un parc safari et même à la place d'un légendaire. Le
    compteur de messages et le délai repartent de zéro, pour qu'une apparition naturelle ne chasse pas
    aussitôt le Pokémon annoncé. L'autocomplétion propose les espèces jouables, hors pool comprises
    (marquées « (hors pool) », légendaires ⭐) ; une espèce d'une génération encore fermée est refusée
    avec la raison. `shiny` le rend shiny (ou non) pour tout le salon, `annonce` (1 000 caractères au
    plus) s'affiche en tête du message, et `ping` force ou supprime la mention du rôle Pokémon. Il
    faut `pokemon_channel_id` dans `instance.toml`.
  - `/admin safarispawn [joueur] [pause]` : ouvre un parc safari (voir [Parc Safari](pokemon/safari.md)).
  - `/admin saison` : l'aperçu du bilan de la saison en cours, tel que le bot le publiera à l'ouverture
    de la génération suivante (voir [Bilan de saison](pokemon/README.md#bilan-de-saison)). Il ne publie
    ni n'enregistre rien.
  - `/admin recap-annuel apercu` : le récap annuel de l'année en cours, tel qu'il partirait maintenant
    (voir [Récap annuel](communaute.md#récap-annuel)). Il ne publie ni n'enregistre rien.
  - `/admin restart` : redémarre le bot. Il s'arrête proprement (tâches en cours finies, stats
    écrites, base fermée), et systemd le relance (`Restart=always`).
