//! L'annonce d'une génération qui s'ouvre : ce qu'elle apporte, lu dans les données.

use crate::{
    config::Pokemon,
    format,
    pokemon::{charms, eggs, fishing, generation, items, species, starter},
};

fn n(value: i64) -> String {
    format::number(value)
}

/// « A, B et C ».
fn names(list: &[String]) -> String {
    match list.split_last() {
        Some((final_name, others)) if !others.is_empty() => {
            format!("{} et {final_name}", others.join(", "))
        }
        Some((only, _)) => only.clone(),
        None => String::new(),
    }
}

/// Le titre de l'annonce d'une génération.
pub fn opened_title(generation: u8) -> String {
    format!(
        "🎉 La {} génération est ouverte !",
        generation::ordinal(generation)
    )
}

/// Ce qu'apporte une génération, lu dans les données et le catalogue : rien n'est écrit à la main,
/// la suivante s'annoncera de la même façon. Les commandes `/pk` de la v1 deviennent les boutons
/// qui les remplacent.
pub fn opened_body(config: &Pokemon, generation: u8) -> String {
    let all: Vec<&species::Species> = species::all_data()
        .iter()
        .filter(|s| s.generation == generation)
        .collect();
    let bold = |s: &str| format!("**{s}**");
    let mut lines = vec![format!(
        "**{}** nouvelles espèces, de **{}** à **{}**, rejoignent le Pokédex dès maintenant.",
        n(i64::try_from(all.len()).unwrap_or(i64::MAX)),
        all.first().map_or("", |s| s.name),
        all.last().map_or("", |s| s.name)
    )];
    let legendaries: Vec<String> = all
        .iter()
        .filter(|s| s.is_legendary())
        .map(|s| s.name.to_owned())
        .collect();
    if !legendaries.is_empty() {
        lines.push(format!(
            "Parmi elles, des légendaires : {}.",
            names(&legendaries)
        ));
    }
    lines.extend(babies_line(config, generation, &all));
    // La Canne de base est donnée à tous : elle ne « tombe » pas, la pêche a sa ligne.
    let new_items: Vec<String> = items::all(config)
        .filter(|i| i.generation(config) == generation && !fishing::is_base(i))
        .map(|i| format!("{} **{}**", i.emoji, i.label))
        .collect();
    if !new_items.is_empty() {
        lines.push(format!(
            "🎁 Nouveaux objets, à la loterie et sur les Pokémon : {}.",
            names(&new_items)
        ));
    }
    if config.safari.enabled {
        lines.push("🌿 Au parc safari, choisis la ou les générations que tu vises.".to_owned());
    }
    lines.extend(new_fish_line(config, generation, &all));
    if config.fishing.generation == generation {
        lines.push(
            "🎣 La **pêche** ouvre : une canne t'est donnée, lance ta ligne depuis le Centre \
             Pokémon (🎣 Pêcher). Le Pokémon qui mord est pour toi seul."
                .to_owned(),
        );
    }
    let shop: Vec<String> = config
        .capture
        .special_balls
        .entries()
        .iter()
        .filter(|(_, ball)| ball.generation == generation)
        .map(|(_, ball)| bold(&ball.label))
        .collect();
    if !shop.is_empty() {
        lines.push(format!(
            "🛒 La **boutique** ouvre : {}, achetées en points depuis le Centre Pokémon (🛒 \
             Boutique).",
            names(&shop)
        ));
    }
    let starters: Vec<String> = starter::choices(config, generation)
        .iter()
        .map(|s| s.name.to_owned())
        .collect();
    if !starters.is_empty() {
        lines.push(format!(
            "🌱 Choisis ton starter parmi {} depuis Mon aventure (🌱 Starter) : tu le reçois tout \
             de suite, le choix est définitif, et compléter le Pokédex de la génération te donne \
             ensuite ses évolutions.",
            names(&starters)
        ));
    }
    if let Some(charm) = items::charm_item(config, generation) {
        lines.push(format!(
            "{} Le **{}** attend qui complétera ses {} espèces, hors légendaires.",
            charm.emoji,
            charm.label,
            n(i64::try_from(charms::required(generation).count()).unwrap_or(i64::MAX))
        ));
    }
    lines.join("\n\n")
}

/// Les bébés de la génération. Les œufs ne s'ouvrent qu'une fois : ceux des générations suivantes
/// rejoignent une ponte que les joueurs connaissent déjà.
fn babies_line(config: &Pokemon, generation: u8, all: &[&species::Species]) -> Option<String> {
    let babies: Vec<String> = all
        .iter()
        .filter(|s| s.baby)
        .map(|s| s.name.to_owned())
        .collect();
    if babies.is_empty() {
        None
    } else if eggs::open(config, generation.saturating_sub(1)) {
        Some(format!(
            "🥚 Nouveaux bébés : {} ne naissent que d'un œuf (🥚 Pondre, depuis la fiche d'un \
             parent).",
            names(&babies)
        ))
    } else {
        Some(format!(
            "🥚 Les œufs s'ouvrent : {} ne naissent que d'un œuf : pond depuis la fiche d'un \
             parent (🥚 Pondre), avec un couple de parents.",
            names(&babies)
        ))
    }
}

/// Les espèces de la génération qui mordent aux cannes, quand la pêche est déjà ouverte (sinon
/// c'est l'ouverture de la pêche qui s'annonce).
fn new_fish_line(config: &Pokemon, generation: u8, all: &[&species::Species]) -> Option<String> {
    let fished: Vec<String> = all
        .iter()
        .filter(|s| fishing::is_fishable(s.id))
        .map(|s| s.name.to_owned())
        .collect();
    (config.fishing.generation < generation && !fished.is_empty()).then(|| {
        format!(
            "🎣 De nouvelles prises au bout des cannes : {}.",
            names(&fished)
        )
    })
}
