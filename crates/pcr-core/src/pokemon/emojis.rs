//! Les emojis d'application du bot : l'image de chaque objet et de chaque Zarbi, téléversée sur
//! l'application elle-même plutôt que sur un serveur. Ils s'affichent partout où le bot écrit, et
//! chaque bot (prod, dev) a les siens : une copie de la config prod → dev ne montre plus d'emoji
//! cassé.
//!
//! Le nom d'un emoji vient de l'image qu'il reprend (`poke_ball`, `zarbi_b`) : il se retrouve d'un
//! redémarrage à l'autre sans rien noter en base, et un emoji téléversé à la main sous ce nom (dans
//! le portail des développeurs) remplace l'image par défaut, jusqu'au prochain changement des
//! images du code ([`IMAGES_VERSION`]). Un réglage `….emoji` posé par un
//! administrateur garde toujours le dernier mot.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{items, species};

/// Le nom d'un emoji tient en 2 à 32 caractères (lettres, chiffres, `_`) chez Discord.
const MAX_NAME: usize = 32;
/// Les emojis des Zarbi, devant leur lettre (`zarbi_a`, `zarbi_exclamation`).
const UNOWN_PREFIX: &str = "zarbi_";

/// La génération des images d'emoji. La changer fait remplacer, au démarrage suivant, les emojis
/// déjà téléversés par le bot (sa valeur en service est notée dans `meta`) : un emoji existant
/// n'est sinon jamais retouché.
pub const IMAGES_VERSION: &str = "2";
/// La clé de `meta` qui garde la génération des images en service.
pub const IMAGES_META_KEY: &str = "emojis.images";

/// Un emoji que le bot veut avoir : son nom et les images à essayer dans l'ordre (la plus nette
/// d'abord, puis le sprite, qui existe toujours).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub name: String,
    pub urls: Vec<String>,
}

/// Le nom de l'emoji d'une image d'objet (`poke-ball` → `poke_ball`), `None` pour un nom d'image
/// que Discord refuserait.
pub fn sprite_name(sprite: &str) -> Option<String> {
    let name = sprite.replace('-', "_");
    let valid = (2..=MAX_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    valid.then_some(name)
}

/// Le nom de l'emoji d'une forme de Zarbi.
pub fn unown_name(form: &str) -> String {
    format!("{UNOWN_PREFIX}{form}")
}

/// Un emoji d'application tel qu'il s'écrit dans un message.
pub fn mention(name: &str, id: u64, animated: bool) -> String {
    let a = if animated { "a" } else { "" };
    format!("<{a}:{name}:{id}>")
}

/// Ce qui, dans l'arbre des réglages, porte une icône et une image : chemin de l'objet (sans
/// `.emoji`) et nom de l'image. Balls, balls spéciales, objets du catalogue, Safari Ball : tout ce
/// que la config illustre, sans liste à tenir à jour.
pub fn slots(tree: &Value) -> Vec<(String, String)> {
    fn walk(node: &Value, path: &str, out: &mut Vec<(String, String)>) {
        let Value::Object(map) = node else { return };
        if let (Some(Value::String(_)), Some(Value::String(sprite))) =
            (map.get("emoji"), map.get("sprite"))
        {
            out.push((path.to_owned(), sprite.clone()));
        }
        for (key, child) in map {
            let child_path = if path.is_empty() {
                key.clone()
            } else {
                format!("{path}.{key}")
            };
            walk(child, &child_path, out);
        }
    }
    let mut out = Vec::new();
    walk(tree, "", &mut out);
    out
}

/// Les emojis que le bot veut : un par image d'objet (deux objets de même image en partagent un),
/// puis un par forme de Zarbi, toutes générations confondues (une génération ouverte n'attend pas
/// un redémarrage).
pub fn wanted(tree: &Value) -> Vec<Wanted> {
    let mut out: Vec<Wanted> = Vec::new();
    for (_, sprite) in slots(tree) {
        let (Some(name), Some(url)) = (sprite_name(&sprite), items::image_url(Some(&sprite)))
        else {
            continue;
        };
        if out.iter().all(|wanted| wanted.name != name) {
            let urls = items::artwork_url(Some(&sprite)).into_iter().chain([url]);
            out.push(Wanted {
                name,
                urls: urls.collect(),
            });
        }
    }
    if let Some(unown) = species::unown() {
        out.extend(unown.forms.iter().map(|form| Wanted {
            name: unown_name(form.key),
            urls: vec![
                unown.home_url(Some(form.key)),
                unown.icon_url(false, Some(form.key)),
            ],
        }));
    }
    out
}

/// Pose l'emoji d'application de chaque objet illustré dans `tree`, sauf là où un administrateur a
/// choisi l'icône (`overridden` : les chemins surchargés en base). `emojis` : nom → mention. Rend
/// vrai si l'arbre a changé.
pub fn apply(tree: &mut Value, overridden: &[String], emojis: &BTreeMap<String, String>) -> bool {
    let mut changed = false;
    for (path, sprite) in slots(tree) {
        let emoji_path = format!("{path}.emoji");
        if overridden.contains(&emoji_path) {
            continue;
        }
        let Some(mention) = sprite_name(&sprite).and_then(|name| emojis.get(&name)) else {
            continue;
        };
        let slot = path
            .split('.')
            .try_fold(&mut *tree, |node, segment| node.get_mut(segment))
            .and_then(|node| node.get_mut("emoji"));
        if let Some(slot) = slot
            && slot.as_str() != Some(mention.as_str())
        {
            *slot = Value::String(mention.clone());
            changed = true;
        }
    }
    changed
}

/// L'icône à écrire là où Discord ne rend pas un emoji personnalisé (le nom d'un choix
/// d'autocomplétion) : un emoji Unicode reste, un `<:nom:id>` disparaît.
pub fn unicode_only(emoji: &str) -> Option<&str> {
    (!emoji.is_empty() && !emoji.starts_with('<')).then_some(emoji)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::edit;

    #[test]
    fn names_follow_the_image() {
        for (sprite, name) in [
            ("poke-ball", Some("poke_ball")),
            ("kings-rock", Some("kings_rock")),
            ("pass", Some("pass")),
            ("x", None),
            ("../a", None),
            ("Poke-Ball", None),
            ("a-very-long-sprite-name-over-thirty-two", None),
        ] {
            assert_eq!(sprite_name(sprite).as_deref(), name, "{sprite}");
        }
        assert_eq!(unown_name("exclamation"), "zarbi_exclamation");
        assert_eq!(mention("poke_ball", 12, false), "<:poke_ball:12>");
        assert_eq!(mention("x", 3, true), "<a:x:3>");
    }

    #[test]
    fn every_illustrated_item_and_every_unown_form_is_wanted_once() {
        let wanted = wanted(edit::defaults());
        let names: Vec<&str> = wanted.iter().map(|w| w.name.as_str()).collect();
        for name in [
            "poke_ball",
            "safari_ball",
            "rare_candy",
            "shiny_charm",
            "lure_ball",
        ] {
            assert!(names.contains(&name), "{name}");
        }
        // Les deux Charmes Chroma partagent une image : un seul emoji.
        assert_eq!(names.iter().filter(|n| **n == "shiny_charm").count(), 1);
        assert_eq!(
            names.iter().filter(|n| n.starts_with(UNOWN_PREFIX)).count(),
            28
        );
        assert!(
            wanted
                .iter()
                .find(|w| w.name == "zarbi_b")
                .is_some_and(|w| w.urls[0].ends_with("/other/home/201-b.png")
                    && w.urls[1].ends_with("/pokemon/201-b.png"))
        );
        assert!(
            wanted
                .iter()
                .find(|w| w.name == "poke_ball")
                .is_some_and(|w| w.urls[0].ends_with("/items/dream-world/poke-ball.png")
                    && w.urls[1].ends_with("/items/poke-ball.png"))
        );
        // Bien loin des 2 000 emojis qu'une application peut avoir.
        assert!(wanted.len() < 100);
    }

    #[test]
    fn an_application_emoji_replaces_the_default_but_not_an_admin_choice() {
        let mut tree = edit::defaults().clone();
        let emojis = BTreeMap::from([
            ("poke_ball".to_owned(), "<:poke_ball:1>".to_owned()),
            ("rare_candy".to_owned(), "<:rare_candy:2>".to_owned()),
        ]);
        let overridden = vec!["pokemon.items.super_bonbon.emoji".to_owned()];
        assert!(apply(&mut tree, &overridden, &emojis));
        assert_eq!(
            edit::get(&tree, "pokemon.capture.balls.poke.emoji"),
            Some(&json!("<:poke_ball:1>"))
        );
        assert_eq!(
            edit::get(&tree, "pokemon.items.super_bonbon.emoji"),
            Some(&json!("🍬"))
        );
        // Sans emoji téléversé, l'icône de la config reste.
        assert_eq!(
            edit::get(&tree, "pokemon.items.pepite.emoji"),
            Some(&json!("💎"))
        );
        assert!(!apply(&mut tree, &overridden, &emojis));
    }

    #[test]
    fn a_custom_emoji_is_dropped_where_discord_would_print_it_raw() {
        assert_eq!(unicode_only("🍬"), Some("🍬"));
        assert_eq!(unicode_only("<:poke_ball:1>"), None);
        assert_eq!(unicode_only(""), None);
    }
}
