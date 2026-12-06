//! La boîte des dresseurs, individu par individu (`pokemon_owned`) : ce que la boîte et la fiche d'un
//! Pokémon en lisent, son verrou et son surnom.

use sqlx::SqliteConnection;

use crate::DbError;

/// Un Pokémon d'une boîte, avec ce qui le distingue des autres de son espèce.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Quatre colonnes indépendantes de `pokemon_owned`.
pub struct Individual {
    pub id: i64,
    pub user: i64,
    pub species: i64,
    pub shiny: bool,
    /// `M`, `F`.
    pub sex: Option<String>,
    pub form: Option<String>,
    pub ball: Option<String>,
    pub origin: String,
    /// A déjà pondu.
    pub sterile: bool,
    pub locked: bool,
    pub obtained_at: i64,
    pub nickname: Option<String>,
    pub showcase: bool,
}

/// Combien `user` a de Pokémon (de l'espèce `species`, si elle est donnée).
pub async fn count(
    conn: &mut SqliteConnection,
    user: i64,
    species: Option<i64>,
) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM pokemon_owned
            WHERE user_id = ?1 AND (?2 IS NULL OR species_id = ?2)"#,
        user,
        species
    )
    .fetch_one(conn)
    .await?)
}

/// Une page de la boîte de `user` (de l'espèce `species`, si elle est donnée) : les plus récents
/// d'abord, l'identifiant départageant deux arrivées à la même milliseconde.
pub async fn page(
    conn: &mut SqliteConnection,
    user: i64,
    species: Option<i64>,
    offset: i64,
    limit: i64,
) -> Result<Vec<Individual>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned
            WHERE user_id = ?1 AND (?2 IS NULL OR species_id = ?2)
            ORDER BY obtained_at DESC, id DESC
            LIMIT ?4 OFFSET ?3"#,
        user,
        species,
        offset,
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

/// Un Pokémon, quel que soit son dresseur.
pub async fn get(conn: &mut SqliteConnection, id: i64) -> Result<Option<Individual>, DbError> {
    let row = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned WHERE id = ?"#,
        id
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

/// Verrouille un Pokémon ouvert, ouvre un verrouillé ; `None` : il n'est pas (ou plus) à `user`.
/// Une seule instruction : deux clics simultanés basculent deux fois, sans jamais se perdre.
pub async fn toggle_lock(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
) -> Result<Option<bool>, DbError> {
    Ok(sqlx::query_scalar!(
        "UPDATE pokemon_owned SET locked = 1 - locked WHERE id = ? AND user_id = ? RETURNING locked",
        id,
        user
    )
    .fetch_optional(conn)
    .await?
    .map(|locked| locked == 1))
}

/// Verrouille (ou ouvre) les Pokémon `ids` de `user` ; rend ceux qui sont bien à lui. Un seul
/// verrou pour tous, comme `/pk verrou` en v1, qui ne bascule pas : il pose.
pub async fn set_lock(
    conn: &mut SqliteConnection,
    user: i64,
    ids: &[i64],
    locked: bool,
) -> Result<Vec<i64>, DbError> {
    let locked = i64::from(locked);
    let mut touched = Vec::new();
    for id in ids {
        let done = sqlx::query!(
            "UPDATE pokemon_owned SET locked = ? WHERE id = ? AND user_id = ?",
            locked,
            id,
            user
        )
        .execute(&mut *conn)
        .await?;
        if done.rows_affected() == 1 {
            touched.push(*id);
        }
    }
    Ok(touched)
}

/// Pose (ou retire, `None`) le surnom d'un Pokémon de `user` ; `false` : il n'est pas à lui.
pub async fn set_nickname(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
    nickname: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_owned SET nickname = ? WHERE id = ? AND user_id = ?",
        nickname,
        id,
        user
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les individus d'un groupe : une espèce, et ce qui le restreint (shiny ou non, un individu
/// précis, un sexe, fertile ou non). `None` : sans restriction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group<'a> {
    pub species: i64,
    pub shiny: Option<bool>,
    pub id: Option<i64>,
    pub sex: Option<&'a str>,
    pub fertile: Option<bool>,
    /// Un verrouillé peut partir (l'individu qui évolue ne quitte pas vraiment la boîte).
    pub with_locked: bool,
}

/// Retire `quantity` individus du groupe en gardant **toujours** un individu de l'espèce, shiny ou
/// non : l'invariant du Pokédex. Aucun n'est réservé pour autant : n'importe lequel peut partir,
/// pourvu qu'il ne soit pas le dernier. Parmi les candidats, ce qui vaut le moins d'abord : un ouvert
/// avant un verrouillé, hors vitrine, normal avant shiny, stérile avant fertile, puis le plus récent.
///
/// Une seule instruction, qui compte et retire d'un même geste : c'est tout ou rien, et deux retraits
/// simultanés ne passent jamais à deux sur le même individu. Rend les individus retirés (vide :
/// refusé).
pub async fn take(
    conn: &mut SqliteConnection,
    user: i64,
    group: Group<'_>,
    quantity: i64,
) -> Result<Vec<Individual>, DbError> {
    let with_locked = i64::from(group.with_locked);
    let shiny = group.shiny.map(i64::from);
    let sterile = group.fertile.map(|fertile| i64::from(!fertile));
    let rows = sqlx::query!(
        r#"DELETE FROM pokemon_owned
            WHERE id IN (
                    SELECT o.id FROM pokemon_owned o
                     WHERE o.user_id = ?1 AND o.species_id = ?2 AND (?3 OR o.locked = 0)
                       AND (?4 IS NULL OR o.is_shiny = ?4) AND (?5 IS NULL OR o.id = ?5)
                       AND (?6 IS NULL OR o.sex = ?6) AND (?7 IS NULL OR o.sterile = ?7)
                     ORDER BY o.locked, o.showcase_pos IS NOT NULL, o.is_shiny, o.sterile DESC,
                              o.obtained_at DESC, o.id DESC
                     LIMIT ?8)
              AND (SELECT COUNT(*) FROM pokemon_owned o
                    WHERE o.user_id = ?1 AND o.species_id = ?2 AND (?3 OR o.locked = 0)
                      AND (?4 IS NULL OR o.is_shiny = ?4) AND (?5 IS NULL OR o.id = ?5)
                      AND (?6 IS NULL OR o.sex = ?6) AND (?7 IS NULL OR o.sterile = ?7)) >= ?8
              AND (SELECT COUNT(*) FROM pokemon_owned WHERE user_id = ?1 AND species_id = ?2)
                  >= ?8 + 1
           RETURNING id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                     obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool""#,
        user,
        group.species,
        with_locked,
        shiny,
        group.id,
        group.sex,
        sterile,
        quantity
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

/// Ce qu'un dresseur a d'un groupe, pour dire un refus avec les vrais chiffres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroupCount {
    pub owned: i64,
    pub locked: i64,
    /// Ce qui peut partir : les ouverts, moins le dernier de l'espèce.
    pub spare: i64,
}

pub async fn count_group(
    conn: &mut SqliteConnection,
    user: i64,
    group: Group<'_>,
) -> Result<GroupCount, DbError> {
    let shiny = group.shiny.map(i64::from);
    let sterile = group.fertile.map(|fertile| i64::from(!fertile));
    let row = sqlx::query!(
        r#"SELECT COUNT(*) AS "owned!: i64", COALESCE(SUM(locked = 0), 0) AS "free!: i64",
                  (SELECT COUNT(*) FROM pokemon_owned WHERE user_id = ?1 AND species_id = ?2)
                      AS "total!: i64"
             FROM pokemon_owned
            WHERE user_id = ?1 AND species_id = ?2
              AND (?3 IS NULL OR is_shiny = ?3) AND (?4 IS NULL OR id = ?4)
              AND (?5 IS NULL OR sex = ?5) AND (?6 IS NULL OR sterile = ?6)"#,
        user,
        group.species,
        shiny,
        group.id,
        group.sex,
        sterile
    )
    .fetch_one(conn)
    .await?;
    Ok(GroupCount {
        owned: row.owned,
        locked: row.owned - row.free,
        spare: row.free.min((row.total - 1).max(0)),
    })
}

/// Un Pokémon de la boîte du site : `last` s'il est le dernier de son espèce chez son dresseur (lui
/// seul ne peut pas partir), et sa place dans le PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boxed {
    pub individual: Individual,
    pub last: bool,
    pub pc_pos: Option<i64>,
}

/// Tous les Pokémon de `user`, triés par espèce, shiny puis ancienneté : le site filtre et pagine
/// lui-même, comme la v1.
pub async fn all(conn: &mut SqliteConnection, user: i64) -> Result<Vec<Boxed>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT o.id, o.user_id, o.species_id, o.is_shiny, o.sex, o.form, o.ball, o.origin,
                  o.sterile, o.locked, o.obtained_at, o.nickname, o.pc_pos,
                  o.showcase_pos IS NOT NULL AS "showcase!: bool",
                  (SELECT COUNT(*) FROM pokemon_owned k
                    WHERE k.user_id = o.user_id AND k.species_id = o.species_id) = 1
                    AS "last!: bool"
             FROM pokemon_owned o
            WHERE o.user_id = ?
            ORDER BY o.species_id, o.is_shiny, o.obtained_at, o.id"#,
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Boxed {
            individual: Individual {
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
            },
            last: row.last,
            pc_pos: row.pc_pos,
        })
        .collect())
}
