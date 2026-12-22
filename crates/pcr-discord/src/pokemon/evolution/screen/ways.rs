//! Les façons de payer qu'offre l'écran : sans aide, avec chaque objet du sac, puis avec Métamorph.
//! Chacune ajoute son texte et ses boutons, et n'apparaît que si le dresseur peut la payer.

use pcr_app::pokemon::evolution::View;
use pcr_core::{
    config::Pokemon,
    pokemon::{
        evolution::{self as rules, Path, Plan, Target},
        items, species,
    },
};
use twilight_model::channel::message::component::ButtonStyle;

use super::{TwButton, button, choice_points, run};
use crate::pokemon::evolution::Subject;

/// Les objets proposés au plus : une rangée de boutons Discord, comme la v1 (`slice(0, 5)`).
const ITEM_BUTTONS: usize = 5;

/// Le texte et les boutons de l'écran, à mesure qu'on les ajoute.
pub(super) struct Screen {
    pub lines: Vec<String>,
    pub buttons: Vec<TwButton>,
}

impl Screen {
    /// L'évolution sans aide, si les exemplaires suffisent.
    pub(super) fn base_way(
        &mut self,
        config: &Pokemon,
        view: &View,
        subject: Subject,
        plan: &Plan,
    ) {
        let (species, stock) = (view.species, view.stock);
        let normals = stock.sacrificeable_normal;
        let (lines, buttons) = (&mut self.lines, &mut self.buttons);
        if rules::can_pay(plan, &stock) {
            lines.push(if plan.traded {
                format!(
                    "**Coût**\n{}",
                    rules::traded_cost(plan.required, species.name)
                )
            } else {
                format!(
                    "**Coût**\n{}",
                    rules::cost(
                        species.name,
                        plan.sacrifices,
                        normals,
                        plan.points,
                        plan.required
                    )
                )
            });
            if plan.branching {
                let chosen = choice_points(config, view, plan, None);
                buttons.push(button(
                    run(subject, Target::Random, Path::Plain),
                    format!("Évolution aléatoire ({})", rules::price(plan.points)),
                    ButtonStyle::Primary,
                    Some("🎲"),
                ));
                buttons.push(button(
                    run(subject, Target::Choose, Path::Plain),
                    format!("Choisir l'évolution ({})", rules::price(chosen)),
                    ButtonStyle::Secondary,
                    Some("🎯"),
                ));
            } else {
                let label = if plan.traded {
                    "Faire évoluer (gratuit)".to_owned()
                } else {
                    format!("Faire évoluer ({})", rules::price(plan.points))
                };
                buttons.push(button(
                    run(subject, Target::Random, Path::Plain),
                    label,
                    ButtonStyle::Success,
                    Some("✨"),
                ));
            }
        }
    }

    /// Un bouton par objet utilisable : ce sont des chemins moins chers, pas des variantes du
    /// premier. À côté d'une évolution gratuite, un objet ne se propose que s'il donne une autre forme.
    pub(super) fn item_ways(
        &mut self,
        config: &Pokemon,
        view: &View,
        subject: Subject,
        base: Option<&Plan>,
    ) {
        let (species, stock) = (view.species, view.stock);
        let normals = stock.sacrificeable_normal;
        let (lines, buttons) = (&mut self.lines, &mut self.buttons);
        let mut item_lines = Vec::new();
        for key in view.usable.iter().flatten() {
            let Ok(with) = rules::plan(config, view.generation, species, None, Some(key), false)
            else {
                continue;
            };
            let (Some(helper), Some(item)) = (with.helper, items::get(config, key)) else {
                continue;
            };
            if base.is_some_and(|base| !base.admits(&helper)) {
                continue;
            }
            if !rules::can_pay(&with, &stock) || item_lines.len() >= ITEM_BUTTONS {
                continue;
            }
            let aim = if helper.choose {
                " · choisir".to_owned()
            } else if helper.target.is_some() {
                with.target
                    .map_or(String::new(), |t| format!(" → {}", t.name))
            } else {
                String::new()
            };
            let price = rules::price(with.points);
            let target = if helper.choose {
                Target::Choose
            } else {
                Target::Random
            };
            buttons.push(button(
                run(subject, target, Path::Item(item.key)),
                format!("{}{aim} ({price})", item.label),
                ButtonStyle::Secondary,
                Some(item.emoji),
            ));
            item_lines.push(rules::item_line(
                item.emoji,
                helper.quantity,
                item.label,
                &aim,
                with.required,
                &rules::shiny_note(with.sacrifices, normals),
                &price,
            ));
        }
        if !item_lines.is_empty() {
            lines.push(format!("**Tes objets**\n{}", item_lines.join("\n")));
        }
    }

    /// Métamorph ne remplace que des sacrifices : le choix de la forme reste possible avec lui.
    pub(super) fn ditto_way(
        &mut self,
        config: &Pokemon,
        view: &View,
        subject: Subject,
        plan: &Plan,
    ) {
        let (species, stock) = (view.species, view.stock);
        let normals = stock.sacrificeable_normal;
        let (lines, buttons) = (&mut self.lines, &mut self.buttons);
        let ditto = species::ditto(view.generation);
        if let Some(ditto) = ditto
            && let Some(fill) = rules::ditto_fill(config, plan, &stock)
        {
            let price = rules::price(plan.points);
            let label =
                |how: &str, price: &str| format!("{}× {}{how} ({price})", fill.dittos, ditto.name);
            if plan.branching {
                let chosen = rules::price(choice_points(config, view, plan, None));
                buttons.push(button(
                    run(subject, Target::Random, Path::Ditto),
                    label(" · hasard", &price),
                    ButtonStyle::Secondary,
                    None,
                ));
                buttons.push(button(
                    run(subject, Target::Choose, Path::Ditto),
                    label(" · choisir", &chosen),
                    ButtonStyle::Secondary,
                    None,
                ));
            } else {
                buttons.push(button(
                    run(subject, Target::Random, Path::Ditto),
                    label("", &price),
                    ButtonStyle::Secondary,
                    None,
                ));
            }
            lines.push(format!(
                "**{}**\n{}",
                ditto.name,
                rules::ditto_line(
                    species.name,
                    fill.dittos,
                    &rules::shiny_note(fill.dittos, stock.ditto_free_normal),
                    fill.missing,
                    fill.real,
                    &rules::shiny_note(fill.real, normals),
                    stock.dittos,
                )
            ));
        }
    }
}
