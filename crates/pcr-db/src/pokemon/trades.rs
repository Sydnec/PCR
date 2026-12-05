//! Les offres d'échange (`pokemon_trades`) : leur ligne, leurs statuts gardés (une seule issue par
//! offre, même sous deux clics simultanés), la famille d'une offre ouverte à tous et de ses
//! contre-offres, et le Pokémon qui change de dresseur sans cesser d'être lui-même.

use sqlx::SqliteConnection;

use crate::{DbError, pokemon::pc::Individual};

/// Un côté tel qu'il est rangé : exactement un de Pokémon, points, objet ou « à son choix ».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SideRow {
    pub pokemon: Option<i64>,
    pub species: Option<i64>,
    pub shiny: bool,
    pub sex: Option<String>,
    pub form: Option<String>,
    pub fertile: Option<bool>,
    pub points: Option<i64>,
    pub item: Option<String>,
    pub item_qty: Option<i64>,
    /// Seulement côté demandé.
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: i64,
    pub from: i64,
    pub to: Option<i64>,
    pub open_offer: bool,
    pub offer: SideRow,
    pub request: SideRow,
    pub status: String,
    pub counter_of: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
}

macro_rules! row {
    ($row:expr) => {{
        let row = $row;
        Row {
            id: row.id,
            from: row.from_user_id,
            to: row.to_user_id,
            open_offer: row.open_offer == 1,
            offer: SideRow {
                pokemon: row.offer_pokemon_id,
                species: row.offer_species_id,
                shiny: row.offer_is_shiny == 1,
                sex: row.offer_sex,
                form: row.offer_form,
                fertile: row.offer_fertile.map(|fertile| fertile == 1),
                points: row.offer_points,
                item: row.offer_item,
                item_qty: row.offer_item_qty,
                open: false,
            },
            request: SideRow {
                pokemon: row.request_pokemon_id,
                species: row.request_species_id,
                shiny: row.request_is_shiny == 1,
                sex: row.request_sex,
                form: row.request_form,
                fertile: row.request_fertile.map(|fertile| fertile == 1),
                points: row.request_points,
                item: row.request_item,
                item_qty: row.request_item_qty,
                open: row.request_open == 1,
            },
            status: row.status,
            counter_of: row.counter_of,
            created_at: row.created_at,
            expires_at: row.expires_at,
        }
    }};
}

pub async fn get(conn: &mut SqliteConnection, id: i64) -> Result<Option<Row>, DbError> {
    let row = sqlx::query!("SELECT * FROM pokemon_trades WHERE id = ?", id)
        .fetch_optional(conn)
        .await?;
    Ok(row.map(|row| row!(row)))
}

/// Les offres encore ouvertes de `from` à `to` (`None` : à tous) : une offre identique ne se publie
/// pas deux fois.
pub async fn pending_between(
    conn: &mut SqliteConnection,
    from: i64,
    to: Option<i64>,
) -> Result<Vec<Row>, DbError> {
    let rows = sqlx::query!(
        "SELECT * FROM pokemon_trades
          WHERE from_user_id = ? AND to_user_id IS ? AND status = 'PENDING' ORDER BY id",
        from,
        to
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| row!(row)).collect())
}

/// Les offres encore ouvertes qui regardent `user` au moment `now_ms` : les siennes, celles qui lui
/// sont adressées et celles ouvertes à tous, les plus récentes d'abord (au plus `limit`).
pub async fn pending_for(
    conn: &mut SqliteConnection,
    user: i64,
    now_ms: i64,
    limit: i64,
) -> Result<Vec<Row>, DbError> {
    let rows = sqlx::query!(
        "SELECT * FROM pokemon_trades
          WHERE status = 'PENDING' AND expires_at > ?
            AND (from_user_id = ? OR to_user_id = ? OR (open_offer = 1 AND to_user_id IS NULL))
          ORDER BY id DESC LIMIT ?",
        now_ms,
        user,
        user,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| row!(row)).collect())
}

/// Une offre à enregistrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTrade<'a> {
    pub from: i64,
    pub to: Option<i64>,
    pub open_offer: bool,
    pub offer: &'a SideRow,
    pub request: &'a SideRow,
    pub counter_of: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
}

pub async fn insert(conn: &mut SqliteConnection, trade: &NewTrade<'_>) -> Result<i64, DbError> {
    let (offer, request) = (trade.offer, trade.request);
    let open_offer = i64::from(trade.open_offer);
    let (offer_shiny, request_shiny) = (i64::from(offer.shiny), i64::from(request.shiny));
    let offer_fertile = offer.fertile.map(i64::from);
    let request_fertile = request.fertile.map(i64::from);
    let request_open = i64::from(request.open);
    let id = sqlx::query_scalar!(
        "INSERT INTO pokemon_trades
           (from_user_id, to_user_id, open_offer,
            offer_pokemon_id, offer_species_id, offer_is_shiny, offer_sex, offer_form, offer_fertile,
            offer_points, offer_item, offer_item_qty,
            request_open, request_pokemon_id, request_species_id, request_is_shiny, request_sex,
            request_form, request_fertile, request_points, request_item, request_item_qty,
            counter_of, created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id",
        trade.from,
        trade.to,
        open_offer,
        offer.pokemon,
        offer.species,
        offer_shiny,
        offer.sex,
        offer.form,
        offer_fertile,
        offer.points,
        offer.item,
        offer.item_qty,
        request_open,
        request.pokemon,
        request.species,
        request_shiny,
        request.sex,
        request.form,
        request_fertile,
        request.points,
        request.item,
        request.item_qty,
        trade.counter_of,
        trade.created_at,
        trade.expires_at
    )
    .fetch_one(conn)
    .await?;
    Ok(id)
}

/// Clôt une offre encore ouverte (refusée, annulée, échouée, contrée) ; `false` : un autre clic
/// l'avait déjà close.
pub async fn resolve(
    conn: &mut SqliteConnection,
    id: i64,
    status: &str,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_trades SET status = ?, resolved_at = ? WHERE id = ? AND status = 'PENDING'",
        status,
        now_ms,
        id
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// L'offre adressée à `by` est contrée par lui : elle se ferme, une seule fois, si elle n'est pas
/// échue ; `false` : déjà close, échue, ou pas à lui.
pub async fn counter(
    conn: &mut SqliteConnection,
    id: i64,
    by: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_trades SET status = 'COUNTERED', resolved_at = ?
          WHERE id = ? AND status = 'PENDING' AND to_user_id = ? AND expires_at > ?",
        now_ms,
        id,
        by,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Une offre ouverte dont l'échéance est passée devient expirée ; `false` : elle n'était plus
/// ouverte, ou pas encore échue.
pub async fn expire(conn: &mut SqliteConnection, id: i64, now_ms: i64) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_trades SET status = 'EXPIRED', resolved_at = ?
          WHERE id = ? AND status = 'PENDING' AND expires_at <= ?",
        now_ms,
        id,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les offres ouvertes échues, pour le balayage.
pub async fn due(conn: &mut SqliteConnection, now_ms: i64) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM pokemon_trades WHERE status = 'PENDING' AND expires_at <= ? ORDER BY id",
        now_ms
    )
    .fetch_all(conn)
    .await?)
}

/// L'offre est acceptée par `to` (son destinataire, ou le premier venu d'une offre ouverte à tous).
pub async fn accept(
    conn: &mut SqliteConnection,
    id: i64,
    to: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_trades SET status = 'ACCEPTED', resolved_at = ?, to_user_id = ?
          WHERE id = ? AND status = 'PENDING'",
        now_ms,
        to,
        id
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Le Pokémon qui a vraiment changé de main, quand l'offre ne le désignait pas : le message final
/// dit lequel, plutôt que « un Roucool ».
pub async fn record_given(
    conn: &mut SqliteConnection,
    id: i64,
    request: bool,
    given: &Individual,
) -> Result<(), DbError> {
    let shiny = i64::from(given.shiny);
    if request {
        sqlx::query!(
            "UPDATE pokemon_trades
                SET request_pokemon_id = ?, request_is_shiny = ?, request_sex = ?, request_form = ?
              WHERE id = ?",
            given.id,
            shiny,
            given.sex,
            given.form,
            id
        )
        .execute(conn)
        .await?;
    } else {
        sqlx::query!(
            "UPDATE pokemon_trades
                SET offer_pokemon_id = ?, offer_is_shiny = ?, offer_sex = ?, offer_form = ?
              WHERE id = ?",
            given.id,
            shiny,
            given.sex,
            given.form,
            id
        )
        .execute(conn)
        .await?;
    }
    Ok(())
}

/// L'offre ouverte à tous d'où vient `id` (elle-même, ou en remontant ses contre-offres) : son
/// identifiant et son auteur.
pub async fn open_root(
    conn: &mut SqliteConnection,
    id: i64,
) -> Result<Option<(i64, i64)>, DbError> {
    let row = sqlx::query!(
        r#"WITH RECURSIVE chain(id, counter_of, open_offer, from_user_id) AS (
             SELECT id, counter_of, open_offer, from_user_id FROM pokemon_trades WHERE id = ?
             UNION
             SELECT t.id, t.counter_of, t.open_offer, t.from_user_id
               FROM pokemon_trades t JOIN chain c ON t.id = c.counter_of
           )
           SELECT id AS "id!: i64", from_user_id AS "from_user_id!: i64"
             FROM chain WHERE open_offer = 1 LIMIT 1"#,
        id
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| (row.id, row.from_user_id)))
}

/// L'offre ouverte à tous, conclue par une contre-offre avec `partner`.
pub async fn settle(
    conn: &mut SqliteConnection,
    id: i64,
    partner: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_trades SET status = 'SETTLED', resolved_at = ?, to_user_id = ?
          WHERE id = ? AND status = 'PENDING'",
        now_ms,
        partner,
        id
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les contre-offres encore ouvertes sous `root`, sauf `except`.
pub async fn pending_counters(
    conn: &mut SqliteConnection,
    root: i64,
    except: i64,
) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        r#"WITH RECURSIVE tree(id) AS (
             SELECT id FROM pokemon_trades WHERE counter_of = ?
             UNION
             SELECT t.id FROM pokemon_trades t JOIN tree ON t.counter_of = tree.id
           )
           SELECT p.id AS "id!: i64" FROM pokemon_trades p JOIN tree ON p.id = tree.id
            WHERE p.status = 'PENDING' AND p.id <> ? ORDER BY p.id"#,
        root,
        except
    )
    .fetch_all(conn)
    .await?)
}

/// Le Pokémon qu'un côté céderait : le moins précieux du groupe (même ordre que `pc::take`), jamais un
/// verrouillé, jamais le dernier de l'espèce. Rien ne bouge encore : la transaction de l'échange le
/// transfère ensuite (`transfer`).
#[allow(clippy::too_many_arguments)] // Les filtres d'un groupe, chacun facultatif.
pub async fn pick(
    conn: &mut SqliteConnection,
    user: i64,
    species: i64,
    shiny: Option<bool>,
    id: Option<i64>,
    sex: Option<&str>,
    fertile: Option<bool>,
) -> Result<Option<Individual>, DbError> {
    let shiny = shiny.map(i64::from);
    let sterile = fertile.map(|fertile| i64::from(!fertile));
    let row = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned o
            WHERE o.user_id = ?1 AND o.species_id = ?2 AND o.locked = 0
              AND (?3 IS NULL OR o.is_shiny = ?3) AND (?4 IS NULL OR o.id = ?4)
              AND (?5 IS NULL OR o.sex = ?5) AND (?6 IS NULL OR o.sterile = ?6)
              AND (SELECT COUNT(*) FROM pokemon_owned WHERE user_id = ?1 AND species_id = ?2) >= 2
            ORDER BY o.showcase_pos IS NOT NULL, o.is_shiny, o.sterile DESC, o.obtained_at DESC,
                     o.id DESC
            LIMIT 1"#,
        user,
        species,
        shiny,
        id,
        sex,
        sterile
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| Individual {
        id: row.id,
        user: row.user_id,
        species: row.species_id,
        shiny: row.is_shiny == 1,
        sex: row.sex,
        form: row.form,
        ball: row.ball,
        origin: row.origin,
        sterile: row.sterile == 1,
        locked: row.locked == 1,
        obtained_at: row.obtained_at,
        nickname: row.nickname,
        showcase: row.showcase,
    }))
}

/// Les Pokémon de `species` que `user` peut céder, les plus récents d'abord (le menu du
/// destinataire) : libres, et jamais le dernier de l'espèce.
pub async fn candidates(
    conn: &mut SqliteConnection,
    user: i64,
    species: i64,
    limit: i64,
) -> Result<Vec<Individual>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned
            WHERE user_id = ?1 AND species_id = ?2 AND locked = 0
              AND (SELECT COUNT(*) FROM pokemon_owned WHERE user_id = ?1 AND species_id = ?2) >= 2
            ORDER BY obtained_at DESC, id DESC
            LIMIT ?3"#,
        user,
        species,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Individual {
            id: row.id,
            user: row.user_id,
            species: row.species_id,
            shiny: row.is_shiny == 1,
            sex: row.sex,
            form: row.form,
            ball: row.ball,
            origin: row.origin,
            sterile: row.sterile == 1,
            locked: row.locked == 1,
            obtained_at: row.obtained_at,
            nickname: row.nickname,
            showcase: row.showcase,
        })
        .collect())
}

/// Le Pokémon change de dresseur sans cesser d'être lui-même (numéro, sexe, ball, surnom) : il
/// arrive « reçu en échange », à la date de l'échange, verrouillé d'office s'il le faut, à la
/// première place libre du PC et hors vitrine. Gardé sur son ancien dresseur et son verrou.
pub async fn transfer(
    conn: &mut SqliteConnection,
    id: i64,
    from: i64,
    to: i64,
    locked: bool,
    now_ms: i64,
) -> Result<bool, DbError> {
    let locked = i64::from(locked);
    let done = sqlx::query!(
        "UPDATE pokemon_owned
            SET user_id = ?, origin = 'echange', obtained_at = ?, locked = ?, pc_pos = NULL,
                showcase_pos = NULL
          WHERE id = ? AND user_id = ? AND locked = 0",
        to,
        now_ms,
        locked,
        id,
        from
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
