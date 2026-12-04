//! Les textes de l'évolution, repris de la v1 (`collection.js`, `commands/pk/evolution.js`,
//! `interactions.js`). Les refus n'ont pas de ❌ : l'écran cite certains d'entre eux dans une phrase,
//! et le cas d'usage l'ajoute en refusant ([`refused`]).

use std::fmt::Write as _;

use crate::format;

/// Un refus d'évolution tel qu'on le montre.
pub fn refused(text: &str) -> String {
    format!("❌ {text}")
}

pub const NOT_A_HELPER: &str = "Cet objet ne sert pas aux évolutions.";
pub const NO_STAGE_COST: &str = "Aucun coût configuré pour ce stade.";
pub const NO_DITTO: &str = "Métamorph n'est pas disponible dans cette génération.";
pub const CANCELLED: &str = "Évolution annulée : il reste tel quel.";
pub const FAILED: &str = "Erreur base de données : rien n'a bougé.";
pub const READ_FAILED: &str = "❌ Erreur base de données.";

fn bold_list(labels: &[impl AsRef<str>], separator: &str) -> String {
    labels
        .iter()
        .map(|label| format!("**{}**", label.as_ref()))
        .collect::<Vec<_>>()
        .join(separator)
}

fn plural(count: u32) -> &'static str {
    if count > 1 { "s" } else { "" }
}

fn n(value: u32) -> String {
    format::number(i64::from(value))
}

pub fn only_on(label: &str, names: &[&str]) -> String {
    let names = if names.is_empty() {
        "d'autres espèces".to_owned()
    } else {
        names.join(", ")
    };
    format!("**{label}** ne s'utilise que sur {names}.")
}

pub fn misconfigured(label: &str) -> String {
    format!("**{label}** est mal configuré.")
}

pub fn cannot_go_further(name: &str) -> String {
    format!("{name} ne peut pas évoluer davantage.")
}

pub fn no_evolution(name: &str) -> String {
    format!("{name} n'a pas d'évolution.")
}

pub fn only_with(name: &str, needs: &[String]) -> String {
    format!("{name} n'évolue qu'avec {}.", bold_list(needs, " ou "))
}

pub fn not_yet_with(name: &str, label: &str) -> String {
    format!("{name} ne peut pas encore évoluer avec **{label}**.")
}

pub fn single_form(label: &str, name: &str) -> String {
    format!("**{label}** fait évoluer {name} en une seule forme.")
}

pub fn form_needs(needs: &[&str]) -> String {
    format!("Pour cette forme, il faut {}.", bold_list(needs, " ou "))
}

pub fn not_this_form(name: &str) -> String {
    format!("{name} ne peut pas évoluer en cette forme.")
}

/// Combien on en a, et combien sont verrouillés : un verrouillé garde l'entrée mais ne se sacrifie
/// pas. `None` : la lecture a échoué, on omet plutôt que d'annoncer un faux zéro.
pub fn owned_text(owned: Option<(u32, u32)>) -> String {
    let Some((total, free)) = owned else {
        return String::new();
    };
    let locked = total.saturating_sub(free);
    let mut text = format!(" Tu en as **{}**", n(total));
    if locked > 0 {
        let _ = write!(
            text,
            ", dont **{}** verrouillé{} 🛡️",
            n(locked),
            plural(locked)
        );
    }
    text.push('.');
    text
}

/// Ce qui manque à une évolution, avec les chiffres (`owned` : total et non verrouillés).
pub fn shortage(name: &str, required: u32, sacrifices: u32, owned: Option<(u32, u32)>) -> String {
    let part = if sacrifices > 0 {
        let s = plural(sacrifices);
        format!("{sacrifices} sacrifice{s} non verrouillé{s} ")
    } else {
        String::new()
    };
    format!(
        "Il te faut **{}** {name}, shiny ou non : celui qui évolue, {part}et un qui reste.{}",
        n(required),
        owned_text(owned)
    )
}

pub fn too_poor(points: u32) -> String {
    format!(
        "Solde insuffisant : cette évolution coûte **{}** points.",
        n(points)
    )
}

pub fn missing_item(quantity: u32, emoji: &str, label: &str) -> String {
    format!(
        "Il te faut **{}** {emoji} {label} pour cette évolution.",
        n(quantity)
    )
}

pub fn ditto_shortage(dittos: u32, name: &str, owned: Option<(u32, u32)>) -> String {
    format!(
        "Il te faut **{}** {name} pour compléter cette évolution : {dittos} à sacrifier, non \
         verrouillé{}, et un qui reste.{}",
        n(dittos + 1),
        plural(dittos),
        owned_text(owned)
    )
}

/// L'individu désigné n'est plus là, plus de cette espèce, ou c'est le dernier.
pub fn gone(id: i64, name: &str) -> String {
    format!(
        "Le Pokémon #{id} ne peut pas évoluer : ce n'est plus un de tes {name}, ou c'est le dernier."
    )
}

/// La confirmation d'un verrouillé (sans ❌ : ce n'est pas un refus).
pub fn locked(id: i64, name: &str, shiny: bool) -> String {
    let shiny = if shiny { " ✨" } else { "" };
    format!(
        "#{id} {name}{shiny} est verrouillé 🛡️. Il ne quittera pas ta boîte, mais veux-tu vraiment \
         le faire évoluer ?"
    )
}

/// Ce qu'une évolution a coûté, pour le message de réussite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spent<'a> {
    pub sacrifices: u32,
    pub dittos: u32,
    pub shinies: u32,
    /// Quantité et libellé de l'objet consommé.
    pub item: Option<(u32, &'a str)>,
    pub points: u32,
}

/// La réussite : `from` et `to` sont les noms affichés (shiny, sexe, forme).
pub fn evolved(id: i64, from: &str, to: &str, species: &str, spent: Spent<'_>) -> String {
    let mut paid = Vec::new();
    if spent.sacrifices > 0 {
        paid.push(format!("-{} {species}", n(spent.sacrifices)));
    }
    if spent.dittos > 0 {
        paid.push(format!("-{} Métamorph", n(spent.dittos)));
    }
    if spent.shinies > 0 {
        paid.push(format!("dont {} ✨", n(spent.shinies)));
    }
    if let Some((quantity, label)) = spent.item {
        paid.push(format!("-{} {label}", n(quantity)));
    }
    if spent.points > 0 {
        paid.push(format!("-{} points", n(spent.points)));
    }
    let paid = if paid.is_empty() {
        String::new()
    } else {
        format!(" ({})", paid.join(", "))
    };
    format!("✨ Félicitations ! Ton #{id} **{from}** a évolué en **{to}** !{paid}")
}

/// L'invite du choix de la forme : son prix, ses sacrifices et le renfort (objet ou Métamorph).
pub fn choose_prompt(points: u32, sacrifices: u32, reinforcement: Option<&str>) -> String {
    let price = if points > 0 {
        format!("**{}** points, ", n(points))
    } else {
        "gratuit, ".to_owned()
    };
    let reinforcement = reinforcement.map_or(String::new(), |text| format!(", {text}"));
    format!(
        "🎯 Choisis l'évolution ({price}{sacrifices} sacrifice{}{reinforcement}) :",
        plural(sacrifices)
    )
}

/// Combien de shiny partiraient parmi `count` sacrifices, quand `normals` normaux peuvent partir
/// avant eux : un shiny sacrifié ne se rattrape pas, l'écran le dit avant le clic.
pub fn shiny_note(count: u32, normals: u32) -> String {
    let shinies = count.saturating_sub(normals);
    if shinies > 0 {
        format!(", dont **{}** ✨ faute de normaux", n(shinies))
    } else {
        String::new()
    }
}

/// « **Évoli** peut évoluer en … » : la phrase d'ouverture de l'écran.
pub fn can_evolve(name: &str, targets: &[&str], branching: bool) -> String {
    if branching {
        format!(
            "**{name}** peut évoluer en {}.\n\nTu peux laisser le hasard décider, ou payer plus \
             cher pour choisir.",
            bold_list(targets, ", ")
        )
    } else {
        format!(
            "**{name}** peut évoluer en **{}**.",
            targets.first().copied().unwrap_or("")
        )
    }
}

/// Une forme qu'un objet est seul à donner : « Avec **Pierre Soleil** : **Joliflor**. »
pub fn item_form_line(needs: &[&str], target: &str) -> String {
    format!("Avec {} : **{target}**.", bold_list(needs, " ou "))
}

pub fn keeps(shiny: bool) -> String {
    let shiny = if shiny { ", et reste shiny" } else { "" };
    format!("Il garde son sexe, sa ball et sa fertilité{shiny}.")
}

pub fn locked_note(id: i64) -> String {
    format!(
        "🛡️ #{id} est verrouillé. Il peut évoluer, il ne quitte pas ta boîte, mais une confirmation \
         te sera demandée."
    )
}

pub fn traded_cost(required: u32, name: &str) -> String {
    format!(
        "🔁 Reçu en échange : l'évolution est **gratuite**, sans sacrifice ni points. Il t'en faut \
         **{}** en tout : celui qui évolue et un {name} qui reste.",
        n(required)
    )
}

pub fn cost(name: &str, sacrifices: u32, normals: u32, points: u32, required: u32) -> String {
    let part = if sacrifices > 0 {
        let note = shiny_note(sacrifices, normals);
        let note = if note.is_empty() {
            ", les normaux d'abord".to_owned()
        } else {
            note
        };
        format!(
            "**{}** {name} sacrifié{}{note},",
            n(sacrifices),
            plural(sacrifices)
        )
    } else {
        "Aucun sacrifice".to_owned()
    };
    format!(
        "{part} et **{}** points. Il t'en faut **{}** en tout, shiny ou non : celui qui évolue, \
         ses sacrifices et un qui reste.",
        n(points),
        n(required)
    )
}

/// Le prix d'un bouton : « 1 500 pts », ou « gratuit ».
pub fn price(points: u32) -> String {
    if points > 0 {
        format!("{} pts", n(points))
    } else {
        "gratuit".to_owned()
    }
}

/// Une ligne du champ « Tes objets ».
pub fn item_line(
    emoji: &str,
    quantity: u32,
    label: &str,
    target: &str,
    required: u32,
    shiny_note: &str,
    price: &str,
) -> String {
    format!(
        "{emoji} **{}× {label}**{target} — {} exemplaire{} requis{shiny_note}, {price}",
        n(quantity),
        n(required),
        plural(required)
    )
}

/// Le champ de Métamorph : ce qu'il remplace, et ce qui part avec lui.
pub fn ditto_line(
    name: &str,
    dittos: u32,
    ditto_note: &str,
    missing: u32,
    real: u32,
    real_note: &str,
    owned: u32,
) -> String {
    let verb = if dittos > 1 { "tiennent" } else { "tient" };
    let s = plural(missing);
    let also = if real > 0 {
        format!(" ; **{}** {name}{real_note} partent aussi", n(real))
    } else {
        String::new()
    };
    format!(
        "**{}** Métamorph{ditto_note} {verb} lieu de **{}** sacrifice{s} manquant{s}, les normaux \
         d'abord{also}. Tu en as **{}**, un reste toujours.",
        n(dittos),
        n(missing),
        n(owned)
    )
}

/// Ce que les objets pour toutes les espèces remplacent : « 3× 🍬 Super Bonbon tiennent lieu d'un
/// sacrifice. »
pub fn helper_hint(quantity: u32, emoji: &str, label: &str, copies: u32) -> String {
    let verb = if quantity > 1 { "tiennent" } else { "tient" };
    let what = if copies > 1 {
        format!("de {} sacrifices", n(copies))
    } else {
        "d'un sacrifice".to_owned()
    };
    format!("{}× {emoji} {label} {verb} lieu {what}.", n(quantity))
}

/// Métamorph pourrait combler le manque.
pub fn ditto_hint(dittos: u32, owned: u32, locked: u32) -> String {
    let locked = if locked > 0 {
        format!(", dont **{}** verrouillé{} 🛡️", n(locked), plural(locked))
    } else {
        String::new()
    };
    format!(
        "Ou **{}** Métamorph ({dittos} sacrifié{} + 1 qui reste), tu en as **{}**{locked}.",
        n(dittos + 1),
        plural(dittos),
        n(owned)
    )
}

/// L'objet exigé manque : où il se gagne.
pub fn needs_hint(count: usize) -> &'static str {
    if count > 1 {
        " Tu n'en as pas : ils se gagnent à la loterie ou sur les Pokémon qui en tiennent."
    } else {
        " Tu n'en as pas : il se gagne à la loterie ou sur les Pokémon qui en tiennent."
    }
}
