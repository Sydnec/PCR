//! `/echange` avec ses options (`/pk echange` en v1) : chaque côté tient en une option, remplie par
//! l'autocomplétion. Ses valeurs encodent le choix (`pk:16`, `item:pepite:3`, `pts:3000`, `open`) ;
//! un nombre tapé sans choisir vaut des points, comme en v1.

use super::Choice;

/// La valeur d'une ligne d'aide de l'autocomplétion : choisie, elle est refusée.
pub const HINT_VALUE: &str = "hint";
pub const HINT_POINTS: &str = "Pour des points, tape un nombre (ex. 3000)";
pub const NOTHING_GIVEN: &str = "Rien (0 point)";
pub const NOTHING_ASKED: &str = "Rien (0 point : un cadeau)";
pub const NOTHING_TO_GIVE: &str =
    "Tu n'as rien à échanger : il reste toujours un Pokémon de chaque espèce";
pub const TARGET_HAS_NOTHING: &str = "Ce dresseur n'a rien à échanger";
pub const NOTHING_NAMED: &str = "Rien de ce nom dans le Pokédex ni les objets";
pub const TOO_BIG: &str = "Ce nombre est trop grand";
pub const PICK_SPECIES_FIRST: &str = "⚠️ Choisis d'abord l'espèce dans l'option « je_donne »";
pub const GIVE_MISSING: &str = "❌ Dis ce que tu donnes (`je_donne`) : un Pokémon, un objet ou un nombre de points (0 pour ne rien donner).";
pub const PICK_FROM_LIST: &str =
    "❌ Choisis dans la liste d'autocomplétion, ou tape un nombre pour des points.";
pub const INDIVIDUAL_WITHOUT_POKEMON: &str =
    "❌ `mon_individu` ne va qu'avec un Pokémon (`je_donne`).";

/// « Aucun objet « bonbon » à échanger ».
pub fn no_item_named(typed: &str) -> String {
    format!("Aucun objet « {typed} » à échanger")
}

/// « Aucun Roucool à échanger : verrouillés, ou il n'en reste qu'un ».
pub fn no_individual(species: &str) -> String {
    format!("Aucun {species} à échanger : verrouillés, ou il n'en reste qu'un")
}

/// La valeur d'autocomplétion d'un choix.
pub fn encode(choice: &Choice) -> String {
    match choice {
        Choice::Points(amount) => format!("pts:{amount}"),
        Choice::Item { key, quantity } => format!("item:{key}:{quantity}"),
        Choice::Pokemon { species, .. } => format!("pk:{species}"),
        Choice::Open => "open".to_owned(),
    }
}

/// Un choix relu d'une option : sa valeur d'autocomplétion, ou un nombre tapé (des points).
/// `None` : ni l'un ni l'autre (une ligne d'aide, un texte libre).
pub fn decode(value: &str) -> Option<Choice> {
    let value = value.trim();
    if let Some((amount, rest)) = typed_number(value)
        && rest.is_empty()
    {
        return Some(Choice::Points(amount));
    }
    let mut parts = value.splitn(3, ':');
    match (parts.next()?, parts.next(), parts.next()) {
        ("pts", Some(amount), None) => amount.parse().ok().map(Choice::Points),
        ("item", Some(key), Some(quantity)) => Some(Choice::Item {
            key: key.to_owned(),
            quantity: quantity
                .parse()
                .ok()
                .filter(|quantity: &i64| *quantity > 0)?,
        }),
        ("pk", Some(species), None) => Some(Choice::Pokemon {
            species: species.parse().ok()?,
            individual: None,
        }),
        ("open", None, None) => Some(Choice::Open),
        _ => None,
    }
}

/// Une saisie qui commence par un nombre : `(nombre, reste)`. « 3000 » vaut des points, « 3 bonbon »
/// trois de cet objet. Les espaces des milliers (« 3 000 ») ne se lisent pas : « 000 » serait le
/// reste, comme en v1.
pub fn typed_number(typed: &str) -> Option<(i64, &str)> {
    let typed = typed.trim();
    let end = typed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(typed.len());
    if end == 0 {
        return None;
    }
    let amount = typed[..end].parse().ok()?;
    Some((amount, typed[end..].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip() {
        for choice in [
            Choice::Points(3000),
            Choice::Item {
                key: "pepite".to_owned(),
                quantity: 3,
            },
            Choice::Pokemon {
                species: 16,
                individual: None,
            },
            Choice::Open,
        ] {
            assert_eq!(decode(&encode(&choice)), Some(choice));
        }
    }

    #[test]
    fn typed_input() {
        assert_eq!(decode("3000"), Some(Choice::Points(3000)));
        assert_eq!(decode(HINT_VALUE), None);
        assert_eq!(decode("roucool"), None);
        assert_eq!(typed_number("3 bonbon"), Some((3, "bonbon")));
        assert_eq!(typed_number("bonbon"), None);
    }
}
