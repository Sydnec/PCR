//! Les rubriques du bilan, une par chiffre, dans l'ordre et avec les mots de la v1.

use super::{
    Section, ball_name, format, item_name, mention, n, one_in, percent, plural, plural_s, podium,
    section, species_list, species_name,
};
use crate::config::Pokemon;
use crate::pokemon::season::{Luck, PokemonStats, SpeciesCount, TrainerStats};

#[allow(clippy::too_many_lines)] // une rubrique par chiffre, dans l'ordre de la v1
pub(super) fn pokemon_sections(config: &Pokemon, p: &PokemonStats) -> Vec<Section> {
    let mut out = Vec::new();
    if let Some(spawns) = p.spawns.filter(|s| *s > 0) {
        let verb = if spawns > 1 {
            "Pokémon sont apparus"
        } else {
            "Pokémon est apparu"
        };
        out.extend(section(
            "Apparitions",
            vec![format!(
                "**{}** {verb}, touches de pêche comprises.",
                n(spawns)
            )],
        ));
    }
    if let Some(throws) = p.throws.filter(|t| t.total > 0) {
        let safari = if throws.safari > 0 {
            format!(" (dont {} au safari)", n(throws.safari))
        } else {
            String::new()
        };
        let word = if throws.total > 1 {
            "lancers"
        } else {
            "lancer"
        };
        out.extend(section(
            "Lancers",
            vec![format!("**{}** {word}{safari}", n(throws.total))],
        ));
    }
    if let Some(spending) = p.spending.filter(|s| s.total > 0) {
        let parts = spending.parts;
        let mut lines = vec![format!("**{}** points", n(spending.total))];
        // Seules les sources qui ont coûté quelque chose : « boutique : 0 » ne dit rien.
        lines.extend(
            [
                ("lancers", parts.throws),
                ("évolutions", parts.fusions),
                ("safari", parts.safari),
                ("pêche", parts.fishing),
                ("boutique", parts.shop),
            ]
            .into_iter()
            .filter(|(_, amount)| *amount > 0)
            .map(|(label, amount)| format!("▫️ {label} : {}", n(amount))),
        );
        out.extend(section("Points dépensés", lines));
    }
    if let Some(evolutions) = p.evolutions.filter(|e| *e > 0) {
        let word = if evolutions > 1 {
            "évolutions"
        } else {
            "évolution"
        };
        out.extend(section(
            "Évolutions",
            vec![format!("**{}** {word}", n(evolutions))],
        ));
    }
    let count = |one: &'static str| move |e: &SpeciesCount| plural_s(e.count, one);
    out.extend(section(
        "Les plus apparus",
        species_list(p.most_seen.as_ref(), |e| e.species, count("apparition")),
    ));
    out.extend(section(
        "Les plus timides",
        species_list(p.shyest.as_ref(), |e| e.species, count("apparition")),
    ));
    out.extend(section(
        "Les plus capturés",
        species_list(p.most_caught.as_ref(), |e| e.species, count("capture")),
    ));
    #[allow(clippy::cast_precision_loss)] // des comptes d'apparitions
    out.extend(section(
        "Les plus boudés",
        species_list(
            p.most_fled.as_ref(),
            |e| e.species,
            |e| {
                format!(
                    "{} ({}/{})",
                    percent(e.fled as f64 / e.seen as f64, 1),
                    e.fled,
                    e.seen
                )
            },
        ),
    ));
    out.extend(section(
        "Les plus vendus",
        species_list(p.most_sold.as_ref(), |e| e.species, count("vendu")),
    ));
    if let Some(rare) = &p.rare {
        let mut lines = Vec::new();
        if rare.shiny > 0 {
            let word = if rare.shiny > 1 {
                "shiny capturés"
            } else {
                "shiny capturé"
            };
            lines.push(format!("✨ **{}** {word}", n(rare.shiny)));
        }
        if rare.legendary > 0 {
            let word = if rare.legendary > 1 {
                "légendaires capturés"
            } else {
                "légendaire capturé"
            };
            lines.push(format!("🟠 **{}** {word}", n(rare.legendary)));
        }
        lines.extend(rare.legendaries.iter().map(|e| {
            format!(
                "▫️ {} — {}",
                species_name(e.species, e.shiny),
                mention(e.user)
            )
        }));
        out.extend(section("Shiny et légendaires de la saison", lines));
    }
    if let Some(l) = &p.luckiest_catch {
        out.extend(section(
            "La capture la plus chanceuse",
            vec![format!(
                "{} a attrapé **{}** avec seulement {} de chances.",
                mention(Some(l.user)),
                species_name(l.species, false),
                percent(l.probability, 2)
            )],
        ));
    }
    if let Some(s) = &p.unluckiest_streak {
        out.extend(section(
            "La malchance de la saison",
            vec![format!(
                "{} a raté **{}** {} fois : 1 chance sur {}.",
                mention(Some(s.user)),
                species_name(s.species, false),
                n(s.misses),
                one_in(1.0 / s.chance)
            )],
        ));
    }
    if let Some(f) = &p.longest_fight {
        let outcome = match f.status.as_str() {
            "CAUGHT" => "il a fini capturé",
            "FLED" => "il s'est enfui",
            _ => "il est toujours là",
        };
        out.extend(section(
            "La plus longue résistance",
            vec![format!(
                "**{}** a encaissé {} : {outcome}.",
                species_name(f.species, false),
                plural_s(f.throws, "lancer")
            )],
        ));
    }
    if let Some(b) = &p.favorite_ball {
        out.extend(section(
            "La ball préférée du serveur",
            vec![format!(
                "{} — {}",
                ball_name(config, &b.ball),
                plural_s(b.count, "lancer")
            )],
        ));
    }
    out
}

fn luck_line(e: &Luck) -> String {
    let attendue = if e.expected >= 2.0 {
        "attendues"
    } else {
        "attendue"
    };
    format!(
        "×{} ({} pour {} {attendue})",
        format!("{:.2}", e.ratio).replace('.', ","),
        plural_s(e.catches, "capture"),
        format::max_decimals(e.expected, 1)
    )
}

pub(super) fn trainer_sections(config: &Pokemon, t: &TrainerStats) -> Vec<Section> {
    let mut out = Vec::new();
    if let Some(champions) = &t.champions {
        out.extend(section(
            "Les champions de la saison",
            podium(
                Some(&champions.entries),
                |e| e.user,
                |e| format!("{}/{} espèces", e.owned, champions.total),
            ),
        ));
    }
    out.extend(section(
        "Les plus chanceux",
        podium(t.lucky.as_ref(), |e| e.user, luck_line),
    ));
    out.extend(section(
        "Les moins chanceux",
        podium(t.unlucky.as_ref(), |e| e.user, luck_line),
    ));
    out.extend(section(
        "Les plus chanceux en objets",
        podium(
            t.item_luck.as_ref(),
            |e| e.user,
            |e| {
                let rarest = e.rarest.as_ref().map_or_else(String::new, |r| {
                    format!(
                        " · le plus rare : {} (1 sur {})",
                        item_name(config, &r.item),
                        one_in(r.rarity)
                    )
                });
                format!(
                    "{}, score {}{rarest}",
                    plural_s(e.items, "objet"),
                    format::max_decimals(e.score.round(), 0)
                )
            },
        ),
    ));
    out.extend(section(
        "Les moins chanceux à la loterie",
        podium(
            t.lottery.as_ref(),
            |e| e.user,
            |e| format!("{}/{} tirages gagnés", e.wins, e.draws),
        ),
    ));
    out.extend(section(
        "Les meilleurs nettoyeurs",
        podium(
            t.cleaners.as_ref(),
            |e| e.user,
            |e| plural(e.count, "objet ramassé", "objets ramassés"),
        ),
    ));
    out.extend(section(
        "Les plus gros visiteurs du safari",
        podium(
            t.safari.as_ref(),
            |e| e.user,
            |e| {
                format!(
                    "{}, {}",
                    plural_s(e.count, "visite"),
                    plural_s(e.catches, "capture")
                )
            },
        ),
    ));
    out.extend(section(
        "Le meilleur pêcheur",
        podium(
            t.fishers.as_ref(),
            |e| e.user,
            |e| format!("{} à la pêche", plural_s(e.count, "capture")),
        ),
    ));
    out.extend(section(
        "Le plus gros échangeur",
        podium(
            t.traders.as_ref(),
            |e| e.user,
            |e| plural_s(e.count, "échange"),
        ),
    ));
    out
}
