//! Les lignées : vers quoi une espèce évolue, ce qu'un objet est seul à donner, ce qu'un échange
//! fait évoluer. Les données relient les générations entre elles (Onix → Steelix, Pichu → Pikachu),
//! mais une évolution vers une génération fermée n'existe pas encore pour les joueurs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::species::{self, Species};
use crate::config::Pokemon;

/// Les évolutions jouables d'une espèce : une cible d'une génération fermée serait une porte
/// dérobée vers une espèce qu'on ne peut pas même consulter.
pub fn targets(species: &Species, generation: u8) -> Vec<&'static Species> {
    species
        .evolves_into
        .iter()
        .filter_map(|id| species::available(*id, generation))
        .collect()
}

/// Les formes qu'un objet est seul à donner (Joliflor, Steelix…), toutes lignées confondues : le
/// catalogue le dit (`evolution.targets`), jamais une liste écrite ici.
pub fn item_only_species(config: &Pokemon) -> BTreeSet<u16> {
    config
        .items
        .entries()
        .into_iter()
        .filter(|(_, item)| item.label.is_some())
        .filter_map(|(_, item)| item.evolution.as_ref()?.targets.as_ref())
        .flat_map(|targets| targets.values().copied())
        .collect()
}

/// Les formes qu'un objet est seul à donner pour cette espèce, avec le nom des objets : la Roche
/// Royale fait de Têtarte un Tarpaud. Sans l'objet, elles sont hors de portée.
pub fn item_only_targets<'a>(
    species: &Species,
    config: &'a Pokemon,
) -> BTreeMap<u16, Vec<&'a str>> {
    let mut gated: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for (_, item) in config.items.entries() {
        let Some(label) = item.label.as_deref() else {
            continue;
        };
        let target = item
            .evolution
            .as_ref()
            .and_then(|evolution| evolution.targets.as_ref()?.get(&species.id));
        if let Some(target) = target {
            gated.entry(*target).or_default().push(label);
        }
    }
    gated
}

/// Les espèces que l'objet `key` fait évoluer (le Catalyseur pour Onix, Insécateur, Hypocéan et
/// Porygon), lues dans le catalogue.
pub fn species_evolving_with(config: &Pokemon, key: &str) -> BTreeSet<u16> {
    config
        .items
        .entries()
        .into_iter()
        .find(|(k, _)| *k == key)
        .and_then(|(_, item)| item.evolution.as_ref()?.targets.as_ref())
        .map(|targets| targets.keys().copied().collect())
        .unwrap_or_default()
}

/// Les espèces qui n'évoluent qu'avec un objet : chacune de leurs évolutions est donnée par un
/// objet (Onix et le Catalyseur, Coquiperl et la Dent ou l'Écaille Océan). Évoli, Ortide, Têtarte
/// ou Ramoloss évoluent aussi sans objet : ils n'en sont pas. C'est la cible de la Catalyseur Ball.
pub fn item_only_evolvers(config: &Pokemon) -> BTreeSet<u16> {
    let mut gated: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
    for (_, item) in config.items.entries() {
        if item.label.is_none() {
            continue;
        }
        let targets = item.evolution.as_ref().and_then(|e| e.targets.as_ref());
        for (from, to) in targets.into_iter().flatten() {
            gated.entry(*from).or_default().insert(*to);
        }
    }
    gated
        .into_iter()
        .filter(|(from, by_item)| {
            species::get(*from)
                .is_some_and(|species| species.evolves_into.iter().all(|to| by_item.contains(to)))
        })
        .map(|(from, _)| from)
        .collect()
}

/// La cible d'une évolution par échange : Kadabra, Machopeur, Gravalanch et Spectrum. Les
/// données marquent aussi six formes de 2ᵉ génération et deux de 3ᵉ, mais il leur faut un objet :
/// c'est lui qui les donne, l'échange ne les fait pas évoluer. Le marqueur est sur la cible, la source se déduit.
pub fn trade_evolution_target(
    species: &Species,
    generation: u8,
    config: &Pokemon,
) -> Option<&'static Species> {
    let gated = item_only_targets(species, config);
    targets(species, generation)
        .into_iter()
        .find(|target| target.trade_evolution && !gated.contains_key(&target.id))
}

/// La lignée complète, de la forme de base aux évolutions les plus avancées : on remonte, puis on
/// redescend en largeur, si bien qu'on retrouve la même lignée de n'importe quel maillon. Les
/// garde-fous sur les identifiants vus protègent d'un cycle dans les données.
pub fn chain(species: &'static Species, generation: u8) -> Vec<&'static Species> {
    let mut root = species;
    let mut climbed = vec![root.id];
    while let Some(parent) = root
        .evolves_from
        .and_then(|id| species::available(id, generation))
    {
        if climbed.contains(&parent.id) {
            break;
        }
        climbed.push(parent.id);
        root = parent;
    }
    let mut chain = Vec::new();
    let mut queue = VecDeque::from([root]);
    while let Some(current) = queue.pop_front() {
        if chain.iter().any(|seen: &&Species| seen.id == current.id) {
            continue;
        }
        chain.push(current);
        queue.extend(targets(current, generation));
    }
    chain
}

/// Comment on obtient une espèce que l'on ne croise pas à l'état sauvage (🔒) : de quoi elle évolue,
/// avec quel objet quand l'objet est seul à la donner (la Roche Royale pour Tarpaud), et l'évolution
/// gratuite d'un individu reçu en échange. « Ou par échange » n'y figure pas : on le lirait comme
/// une évolution par échange, que seules les formes d'échange connaissent.
/// `None` : pas d'espèce dont elle évolue dans les générations ouvertes.
pub fn evolution_hint(species: &Species, generation: u8, config: &Pokemon) -> Option<String> {
    let parent = species
        .evolves_from
        .and_then(|id| species::available(id, generation))?;
    let gated = item_only_targets(parent, config);
    let how = match gated.get(&species.id) {
        Some(items) => format!(
            "en faisant évoluer {} avec l'objet {}",
            parent.name,
            items.join(" ou l'objet ")
        ),
        None if trade_evolution_target(parent, generation, config)
            .is_some_and(|target| target.id == species.id) =>
        {
            format!(
                "en faisant évoluer {} (gratuit pour un {} reçu en échange)",
                parent.name, parent.name
            )
        }
        None => format!("en faisant évoluer {}", parent.name),
    };
    Some(format!(
        "🔒 **{}** : introuvable à l'état sauvage, il s'obtient {how}.",
        species.name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> &'static Species {
        species::all_data()
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name}"))
    }

    fn names(list: &[&'static Species]) -> Vec<&'static str> {
        list.iter().map(|s| s.name).collect()
    }

    #[test]
    fn a_lineage_is_the_same_from_any_link() {
        let full = ["Bulbizarre", "Herbizarre", "Florizarre"];
        for name in full {
            assert_eq!(names(&chain(named(name), 1)), full, "{name}");
        }
        assert_eq!(
            names(&chain(named("Évoli"), 1)),
            ["Évoli", "Aquali", "Voltali", "Pyroli"]
        );
        assert_eq!(names(&chain(named("Tauros"), 1)), ["Tauros"]);
        // La 2ᵉ génération ajoute les bébés en amont et les nouvelles branches.
        assert_eq!(
            names(&chain(named("Raichu"), 2)),
            ["Pichu", "Pikachu", "Raichu"]
        );
    }

    #[test]
    fn every_lineage_is_well_formed() {
        for entry in species::all(3) {
            let ids = |s| {
                let mut ids: Vec<u16> = chain(s, 3).iter().map(|link| link.id).collect();
                ids.sort_unstable();
                ids
            };
            let own = ids(entry);
            assert!(own.contains(&entry.id), "{}", entry.name);
            assert!(own.windows(2).all(|w| w[0] < w[1]), "{}", entry.name);
            for link in chain(entry, 3) {
                assert_eq!(ids(link), own, "{} / {}", entry.name, link.name);
            }
            for target in targets(entry, 3) {
                assert!(
                    target.stage >= entry.stage,
                    "{} → {}",
                    entry.name,
                    target.name
                );
            }
        }
    }

    #[test]
    fn the_nine_item_only_forms_and_the_four_trade_evolutions() {
        let config = Pokemon::default();
        let mut gated: Vec<&str> = item_only_species(&config)
            .into_iter()
            .map(|id| species::get(id).expect("species").name)
            .collect();
        gated.sort_unstable();
        assert_eq!(
            gated,
            [
                "Cizayox", "Hyporoi", "Joliflor", "Porygon2", "Roigada", "Rosabyss", "Serpang",
                "Steelix", "Tarpaud"
            ]
        );
        for (from, to) in [
            ("Kadabra", "Alakazam"),
            ("Machopeur", "Mackogneur"),
            ("Gravalanch", "Grolem"),
            ("Spectrum", "Ectoplasma"),
        ] {
            let target = trade_evolution_target(named(from), 2, &config);
            assert_eq!(target.map(|s| s.name), Some(to));
        }
        // Barpau évolue par sacrifice, comme un stade 1 ordinaire : les données de la 5ᵉ génération
        // (échange avec la Bel'Écaille) sont écartées, faute de concours de beauté en 3ᵉ.
        assert!(trade_evolution_target(named("Barpau"), 3, &config).is_none());
        // Onix évolue avec le Catalyseur, pas par échange ; Coquiperl avec la Dent ou l'Écaille.
        assert!(trade_evolution_target(named("Onix"), 2, &config).is_none());
        assert!(trade_evolution_target(named("Coquiperl"), 3, &config).is_none());
        assert_eq!(
            item_only_targets(named("Têtarte"), &config).get(&186),
            Some(&vec!["Roche Royale"])
        );
        assert!(species_evolving_with(&config, "catalyseur").contains(&95));
    }

    #[test]
    fn only_item_gated_lineages_are_item_only_evolvers() {
        let config = crate::config::GameConfig::default().pokemon;
        let names: Vec<&str> = item_only_evolvers(&config)
            .into_iter()
            .filter_map(species::get)
            .map(|s| s.name)
            .collect();
        // Barpau évolue par sacrifice ; Évoli, Ortide, Têtarte et Ramoloss aussi sans objet.
        assert_eq!(
            names,
            ["Onix", "Hypocéan", "Insécateur", "Porygon", "Coquiperl"]
        );
    }

    #[test]
    fn an_evolution_hint_names_the_parent_and_the_item() {
        let config = crate::config::GameConfig::default();
        let hint = |name| evolution_hint(named(name), 2, &config.pokemon);
        assert_eq!(
            hint("Tarpaud").as_deref(),
            Some(
                "🔒 **Tarpaud** : introuvable à l'état sauvage, il s'obtient en faisant évoluer \
                 Têtarte avec l'objet Roche Royale."
            )
        );
        assert_eq!(
            hint("Alakazam").as_deref(),
            Some(
                "🔒 **Alakazam** : introuvable à l'état sauvage, il s'obtient en faisant évoluer \
                 Kadabra (gratuit pour un Kadabra reçu en échange)."
            )
        );
        assert_eq!(
            hint("Florizarre").as_deref(),
            Some(
                "🔒 **Florizarre** : introuvable à l'état sauvage, il s'obtient en faisant évoluer \
                 Herbizarre."
            )
        );
        assert_eq!(hint("Bulbizarre"), None);
    }
}
