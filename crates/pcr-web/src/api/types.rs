//! Les formes JSON que le front lit le plus, typées : le site les sérialise, et `ts-rs` en tire
//! `web/types/api.d.ts`, contre lequel `tsc` vérifie le JavaScript du front (ADR 0005). Un champ
//! renommé ici casse le test qui compare le fichier, puis le typecheck du site.

use serde::Serialize;
use serde_json::Value;

/// Le visiteur connecté.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct User {
    /// Un identifiant Discord, en chaîne : il dépasse la précision des nombres de JS.
    pub id: String,
    pub username: String,
    pub avatar: Option<String>,
    pub admin: bool,
}

/// Une ball en poche.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Ball {
    pub key: String,
    pub label: String,
    pub emoji: String,
    pub image: Option<String>,
    pub count: i64,
}

/// La forme d'un individu (la lettre d'un Zarbi), avec ses images.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Form {
    pub key: String,
    pub name: String,
    pub icon: String,
    pub sprite: String,
}

/// Un Pokémon de la boîte tel que le site le montre.
// La forme JSON de la v1, que le front lit telle quelle : ses drapeaux restent des booléens.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Individual {
    pub id: i64,
    pub species_id: i64,
    pub shiny: bool,
    /// `M`, `F`, ou rien.
    pub sex: Option<String>,
    pub form: Option<Form>,
    pub ball: Option<String>,
    pub origin: String,
    pub fertile: bool,
    /// Le dernier de son espèce : lui seul ne peut pas partir.
    pub last: bool,
    pub locked: bool,
    pub obtained_at: i64,
    pub nickname: Option<String>,
    pub showcased: bool,
}

/// `GET /api/me`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Me {
    pub user: User,
    pub balance: i64,
    pub balls: Vec<Ball>,
    /// L'œuf en couvaison (`egg_json`), ou `null`.
    #[cfg_attr(test, ts(type = "Record<string, unknown> | null"))]
    pub egg: Option<Value>,
    /// La boutique a des balls en vente.
    pub shop: bool,
}

/// Sérialise une forme typée ; elle ne contient que des types que `serde_json` sait écrire.
pub fn value(typed: &impl Serialize) -> Value {
    serde_json::to_value(typed).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use ts_rs::{Config, TS};

    use super::*;

    const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/types/api.d.ts");

    fn generated() -> String {
        let cfg = Config::new().with_large_int("number");
        let decls = [
            User::decl(&cfg),
            Ball::decl(&cfg),
            Form::decl(&cfg),
            Individual::decl(&cfg),
            Me::decl(&cfg),
        ];
        let mut out = String::from(
            "// Généré par `UPDATE_TYPES=1 cargo test -p pcr-web types` depuis \
             crates/pcr-web/src/api/types.rs : ne pas éditer.\n",
        );
        for decl in decls {
            out.push_str("\nexport ");
            out.push_str(&decl);
            out.push('\n');
        }
        out
    }

    #[test]
    fn the_front_types_match_the_api() {
        let expected = generated();
        if std::env::var_os("UPDATE_TYPES").is_some() {
            std::fs::write(FILE, &expected).expect("write the types");
        }
        let found = std::fs::read_to_string(FILE).unwrap_or_default();
        assert!(
            found == expected,
            "web/types/api.d.ts est périmé : UPDATE_TYPES=1 cargo test -p pcr-web types"
        );
    }
}
