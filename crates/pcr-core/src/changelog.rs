//! Changelog joueur : versions publiées (embarquées) et entrées en attente.
//!
//! Règle d'annonce : seules les entrées `announce = true` partent sur Discord ; une version qui n'en a
//! aucune est marquée annoncée en silence. Les titres et la description reprennent ceux de la v1.

use serde::{Deserialize, Serialize};

/// `changelog/releases.toml`, embarqué : le binaire annonce sa propre version.
pub const RELEASES: &str = include_str!("../../../changelog/releases.toml");

mod unreleased {
    include!(concat!(env!("OUT_DIR"), "/unreleased.rs"));
}
pub use unreleased::UNRELEASED;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Feature,
    Enhancement,
    Fix,
    Chore,
}

impl Kind {
    /// Titre de section, repris de la v1 (`chore` y tombait dans « Autres »).
    fn title(self) -> &'static str {
        match self {
            Self::Feature => "✨ Nouvelles Fonctionnalités",
            Self::Enhancement => "🔧 Améliorations",
            Self::Fix => "🐛 Corrections",
            Self::Chore => "📋 Autres",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub name: String,
    pub description: String,
    pub announce: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub version: String,
    pub date: String,
    #[serde(default, rename = "entry")]
    pub entries: Vec<Entry>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changelog {
    #[serde(default)]
    pub release: Vec<Release>,
}

impl Changelog {
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn find(&self, version: &str) -> Option<&Release> {
        self.release
            .iter()
            .find(|release| release.version == version)
    }
}

pub fn parse_entry(text: &str) -> Result<Entry, toml::de::Error> {
    toml::from_str(text)
}

/// Ce qu'on poste sur Discord pour une version : des champs dans l'ordre des types, chacun sous la
/// limite d'un champ d'embed. Une section trop longue continue sur les champs suivants, sans titre.
#[derive(Debug, PartialEq, Eq)]
pub struct Announcement {
    pub count: usize,
    pub sections: Vec<(&'static str, String)>,
}

/// Limite d'un champ d'embed Discord.
const FIELD_MAX: usize = 1024;
/// Limites d'un message : 6 000 caractères pour tous ses embeds réunis, 25 champs par embed.
const MESSAGE_MAX: usize = 6000;
const FIELDS_MAX: usize = 25;
/// Le titre d'un champ qui continue la section du dessus : Discord en exige un.
const CONTINUED: &str = "\u{200b}";

/// `None` quand aucune entrée n'est à annoncer.
pub fn announcement(entries: &[Entry]) -> Option<Announcement> {
    let announced: Vec<&Entry> = entries.iter().filter(|entry| entry.announce).collect();
    if announced.is_empty() {
        return None;
    }
    let mut sections = Vec::new();
    for kind in [Kind::Feature, Kind::Enhancement, Kind::Fix, Kind::Chore] {
        let mut title = kind.title();
        let mut field = String::new();
        for entry in announced.iter().filter(|entry| entry.kind == kind) {
            let line = truncate(&format!("• **{}**: {}", entry.name, entry.description));
            // Une ligne ne se coupe jamais entre deux champs : le champ plein part, la ligne ouvre
            // le suivant.
            if !field.is_empty() && field.chars().count() + 1 + line.chars().count() > FIELD_MAX {
                sections.push((title, std::mem::take(&mut field)));
                title = CONTINUED;
            }
            if !field.is_empty() {
                field.push('\n');
            }
            field.push_str(&line);
        }
        if !field.is_empty() {
            sections.push((title, field));
        }
    }
    Some(Announcement {
        count: announced.len(),
        sections,
    })
}

/// Les champs répartis en messages : le premier porte aussi l'en-tête (`header` caractères : titre,
/// description, pied), chacun tient dans les limites d'un message. Une grosse version (la 2.0.0)
/// part ainsi en plusieurs messages au lieu d'être tronquée.
pub fn pages(
    sections: &[(&'static str, String)],
    header: usize,
) -> Vec<Vec<(&'static str, String)>> {
    let mut pages = vec![Vec::new()];
    let mut used = header;
    for (name, value) in sections {
        let size = name.chars().count() + value.chars().count();
        let page = pages.last_mut().expect("at least one page");
        if !page.is_empty() && (used + size > MESSAGE_MAX || page.len() == FIELDS_MAX) {
            pages.push(Vec::new());
            used = 0;
        }
        pages
            .last_mut()
            .expect("at least one page")
            .push((*name, value.clone()));
        used += size;
    }
    pages
}

/// Coupe comme la v1 (1020 caractères puis « ... »), sans jamais couper un caractère en deux.
fn truncate(text: &str) -> String {
    if text.chars().count() <= FIELD_MAX {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(FIELD_MAX - 4).collect();
    cut.push_str("...");
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: Kind, name: &str, announce: bool) -> Entry {
        Entry {
            kind,
            name: name.into(),
            description: "d".into(),
            announce,
        }
    }

    #[test]
    fn only_announced_entries_are_posted_grouped_by_type() {
        let entries = [
            entry(Kind::Fix, "Correctif", true),
            entry(Kind::Feature, "Site seulement", false),
            entry(Kind::Feature, "Loterie", true),
        ];
        let announcement = announcement(&entries).expect("two announced entries");
        assert_eq!(announcement.count, 2);
        assert_eq!(
            announcement.sections,
            vec![
                (
                    "✨ Nouvelles Fonctionnalités",
                    "• **Loterie**: d".to_owned()
                ),
                ("🐛 Corrections", "• **Correctif**: d".to_owned()),
            ]
        );
        assert_eq!(super::announcement(&[entry(Kind::Fix, "x", false)]), None);
    }

    #[test]
    fn embedded_changelog_and_fragments_parse() {
        Changelog::parse(RELEASES).expect("releases.toml parses");
        for text in UNRELEASED {
            parse_entry(text).expect("unreleased entry parses");
        }
    }

    /// L'annonce de la prochaine version, toutes entrées comprises, tient dans les limites de
    /// Discord sans rien tronquer.
    #[test]
    fn the_pending_announcement_fits_without_truncation() {
        let entries: Vec<Entry> = UNRELEASED
            .iter()
            .map(|text| parse_entry(text).expect("entry"))
            .collect();
        let Some(announcement) = announcement(&entries) else {
            return;
        };
        for entry in entries.iter().filter(|entry| entry.announce) {
            let line = format!("• **{}**: {}", entry.name, entry.description);
            assert!(
                line.chars().count() <= FIELD_MAX,
                "trop long : {}",
                entry.name
            );
            assert!(
                announcement
                    .sections
                    .iter()
                    .any(|(_, value)| value.contains(&line)),
                "manque : {}",
                entry.name
            );
        }
        for page in pages(&announcement.sections, 300) {
            assert!(page.len() <= FIELDS_MAX);
            let size: usize = page
                .iter()
                .map(|(name, value)| name.chars().count() + value.chars().count())
                .sum();
            assert!(size + 300 <= MESSAGE_MAX, "{size} caractères");
            for (_, value) in &page {
                assert!(value.chars().count() <= FIELD_MAX);
            }
        }
    }
}
