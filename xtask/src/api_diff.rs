//! `cargo xtask api-diff <v1> <v2>` : interroge les mêmes routes GET du site v1 et du site v2 (sur
//! la même base : la v2 lancée sur une copie migrée par `pcr migrate-v1`) et dit où leurs réponses
//! JSON divergent. Par défaut la forme seule (clés, types) ; `--values` compare aussi les valeurs.
//!
//! Les cookies de session viennent de l'environnement (`PCR_V1_COOKIE`, `PCR_V2_COOKIE`, la valeur de
//! l'en-tête `Cookie`, copiée depuis un navigateur connecté) : ni l'un ni l'autre ne s'écrit dans un
//! fichier. L'appel passe par `curl`, déjà présent partout où l'outil sert.

use std::{env, process::Command};

use serde_json::Value;

/// Les lectures du site, `me` désignant le dresseur connecté. Les écritures ne se comparent pas :
/// elles changeraient la base de l'un sans l'autre.
const ROUTES: &[&str] = &[
    "/api/me",
    "/api/species",
    "/api/catalogue",
    "/api/rules",
    "/api/users/me/pokedex",
    "/api/users/me/box",
    "/api/users/me/inventory",
    "/api/users/me/showcase",
    "/api/me/egg",
    "/api/me/egg/parents",
    "/api/me/pc",
    "/api/trainers",
    "/api/shop",
    "/api/spawn",
    "/api/safari",
    "/api/admin/config",
    "/api/admin/points?days=30",
];

/// Au-delà, les écarts d'une route se résument : le premier dit déjà où regarder.
const SHOWN_PER_ROUTE: usize = 20;

pub fn run(args: &[&str]) -> Result<bool, String> {
    let values = args.contains(&"--values");
    let rest: Vec<&str> = args.iter().copied().filter(|a| *a != "--values").collect();
    let (v1, v2, routes): (&str, &str, Vec<&str>) = match rest.as_slice() {
        [v1, v2] => (v1, v2, ROUTES.to_vec()),
        [v1, v2, routes @ ..] => (v1, v2, routes.to_vec()),
        _ => return Err(USAGE.to_owned()),
    };
    let cookies = (
        env::var("PCR_V1_COOKIE").ok(),
        env::var("PCR_V2_COOKIE").ok(),
    );
    let mut same = true;
    for route in routes {
        let old = fetch(v1, route, cookies.0.as_deref())?;
        let new = fetch(v2, route, cookies.1.as_deref())?;
        let mut found = Vec::new();
        if old.0 != new.0 {
            found.push(format!("statut {} → {}", old.0, new.0));
        }
        compare("", &old.1, &new.1, values, &mut found);
        if found.is_empty() {
            eprintln!("ok   {route}");
            continue;
        }
        same = false;
        eprintln!("DIFF {route} ({} écart(s))", found.len());
        for line in found.iter().take(SHOWN_PER_ROUTE) {
            eprintln!("     {line}");
        }
        if found.len() > SHOWN_PER_ROUTE {
            eprintln!("     …");
        }
    }
    Ok(same)
}

pub const USAGE: &str = "usage: cargo xtask api-diff <url v1> <url v2> [--values] [route…]  \
                         (cookies : PCR_V1_COOKIE, PCR_V2_COOKIE)";

fn fetch(base: &str, route: &str, cookie: Option<&str>) -> Result<(u16, Value), String> {
    let url = format!("{}{route}", base.trim_end_matches('/'));
    let mut curl = Command::new("curl");
    curl.args(["-sS", "--max-time", "30", "-w", "\n%{http_code}"]);
    if let Some(cookie) = cookie {
        curl.args(["-H", &format!("Cookie: {cookie}")]);
    }
    let output = curl
        .arg(&url)
        .output()
        .map_err(|error| format!("curl : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{url} : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let (body, status) = text.rsplit_once('\n').unwrap_or(("", &text));
    let status = status.trim().parse().unwrap_or(0);
    // Une réponse qui n'est pas du JSON (page d'erreur d'un proxy) se compare comme du texte.
    let body = serde_json::from_str(body).unwrap_or_else(|_| Value::String(body.to_owned()));
    Ok((status, body))
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "booléen",
        Value::Number(_) => "nombre",
        Value::String(_) => "texte",
        Value::Array(_) => "liste",
        Value::Object(_) => "objet",
    }
}

/// Les écarts entre `old` (v1) et `new` (v2) sous `path`. Un `null` face à une valeur n'est un écart
/// de forme qu'avec `values` : un champ facultatif vaut `null` d'un côté selon les données.
fn compare(path: &str, old: &Value, new: &Value, values: bool, found: &mut Vec<String>) {
    let at = if path.is_empty() { "(racine)" } else { path };
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                let child = format!("{path}.{key}");
                match b.get(key) {
                    Some(other) => compare(&child, value, other, values, found),
                    None => found.push(format!("{child} : absent en v2")),
                }
            }
            for key in b.keys().filter(|key| !a.contains_key(*key)) {
                found.push(format!("{path}.{key} : absent en v1"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if values && a.len() != b.len() {
                found.push(format!("{at} : {} → {} éléments", a.len(), b.len()));
            }
            for (index, (x, y)) in a.iter().zip(b).enumerate() {
                compare(&format!("{path}[{index}]"), x, y, values, found);
            }
        }
        (Value::Null, _) | (_, Value::Null) if !values => {}
        (a, b) if kind(a) != kind(b) => {
            found.push(format!("{at} : {} → {}", kind(a), kind(b)));
        }
        (a, b) if values && !same_value(a, b) => found.push(format!("{at} : {a} → {b}")),
        _ => {}
    }
}

/// `1` et `1.0` sont le même nombre pour le front.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < f64::EPSILON,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::compare;

    fn diff(old: &serde_json::Value, new: &serde_json::Value, values: bool) -> Vec<String> {
        let mut found = Vec::new();
        compare("", old, new, values, &mut found);
        found
    }

    #[test]
    fn shapes_and_values_are_told_apart() {
        let old = json!({ "a": 1, "b": [{ "x": "t" }], "c": null, "gone": true });
        let new = json!({ "a": 2.0, "b": [{ "x": 3 }, { "x": "u" }], "c": 5, "new": 1 });
        assert_eq!(
            diff(&old, &new, false),
            [
                ".b[0].x : texte → nombre",
                ".gone : absent en v2",
                ".new : absent en v1"
            ]
        );
        let found = diff(&old, &new, true);
        assert!(found.contains(&".a : 1 → 2.0".to_owned()), "{found:?}");
        assert!(
            found.contains(&".b : 1 → 2 éléments".to_owned()),
            "{found:?}"
        );
        assert!(
            found.contains(&".c : null → nombre".to_owned()),
            "{found:?}"
        );
        assert!(diff(&json!({ "n": 1 }), &json!({ "n": 1.0 }), true).is_empty());
    }
}
