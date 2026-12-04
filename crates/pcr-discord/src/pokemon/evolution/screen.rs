//! L'écran de l'évolution (l'embed de `/pk evolution` en v1) et celui du choix de la forme. Les
//! boutons ne proposent que ce que le dresseur peut payer ; sans rien à proposer, l'écran dit ce qui
//! manque, avec les chiffres, plutôt qu'une rangée de boutons qui refuseraient tous.

use pcr_app::pokemon::evolution::View;
use pcr_core::{
    config::Pokemon,
    pokemon::{
        display::{self, display_name},
        evolution::{self as rules, Button, Path, Plan, Target},
        items, lineage,
        pc::Button as Pc,
        species::{self, Sex},
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ButtonBuilder, ContainerBuilder, SectionBuilder, TextDisplayBuilder,
};

use super::{PURPLE, Subject};
use crate::{interactions::Edit, pokemon::pc::thumbnail, ui};

type TwButton = twilight_model::channel::message::component::Button;

fn run(subject: Subject, target: Target, path: Path<'_>) -> String {
    Button::Run {
        pokemon: subject.pokemon,
        species: subject.species,
        filter: subject.from.species,
        page: subject.from.page,
        target,
        path,
        confirmed: false,
    }
    .encode()
}

fn button(custom_id: String, label: String, style: ButtonStyle, emoji: Option<&str>) -> TwButton {
    let mut button = ButtonBuilder::new(style).custom_id(custom_id).label(label);
    if let Some(emoji) = emoji.and_then(ui::emoji) {
        button = button.emoji(emoji);
    }
    button.build()
}

/// Le retour à la fiche.
fn back(subject: Subject, user: i64) -> TwButton {
    button(
        Pc::Individual {
            user,
            pokemon: subject.pokemon,
            species: subject.from.species,
            page: subject.from.page,
        }
        .encode(),
        "◀ Fiche".to_owned(),
        ButtonStyle::Secondary,
        None,
    )
}

/// Le prix d'un choix de forme sur cette lignée, avec ou sans objet.
fn choice_points(config: &Pokemon, view: &View, plan: &Plan, helper: Option<&str>) -> u32 {
    plan.targets
        .first()
        .and_then(|first| {
            rules::plan(
                config,
                view.generation,
                view.species,
                Some(first.id),
                helper,
                false,
            )
            .ok()
        })
        .map_or(plan.points, |priced| priced.points)
}

/// L'écran de l'évolution d'un individu.
pub(super) fn panel(config: &Pokemon, view: &View, subject: Subject) -> Component {
    let individual = &view.individual;
    let species = view.species;
    let sex = individual.sex.as_deref().and_then(Sex::from_code);
    let base = rules::plan(config, view.generation, species, None, None, view.traded);
    let mut screen = Screen {
        lines: vec![
            format!(
                "### Évolution de #{} {}",
                individual.id,
                display_name(species, individual.shiny, sex, individual.form.as_deref())
            ),
            opening(config, view, &base),
        ],
        buttons: Vec::new(),
    };
    if individual.locked {
        screen.lines.push(rules::locked_note(individual.id));
    }
    if let Ok(plan) = &base {
        screen.base_way(config, view, subject, plan);
    }
    screen.item_ways(config, view, subject);
    if let Ok(plan) = &base {
        screen.ditto_way(config, view, subject, plan);
    }
    let Screen {
        mut lines,
        mut buttons,
    } = screen;
    if buttons.is_empty() {
        lines.push(shortage(config, view, &base));
    }
    buttons.push(back(subject, individual.user));
    let text = TextDisplayBuilder::new(lines.join("\n\n")).build();
    let mut container = ContainerBuilder::new()
        .accent_color(Some(display::color(species, individual.shiny)))
        .component(
            SectionBuilder::new(thumbnail(
                species.sprite_url(individual.shiny, individual.form.as_deref()),
            ))
            .component(text)
            .build(),
        );
    for row in ui::rows(buttons) {
        container = container.component(row);
    }
    container.build().into()
}

/// « **Évoli** peut évoluer en … », les formes que seul un objet donne, et ce qu'il garde.
fn opening(config: &Pokemon, view: &View, base: &Result<Plan, rules::Blocked>) -> String {
    let species = view.species;
    let mut opening = match base {
        Ok(plan) => {
            let names: Vec<&str> = plan.targets.iter().map(|target| target.name).collect();
            rules::can_evolve(species.name, &names, plan.branching)
        }
        Err(blocked) => {
            let rest = blocked
                .text
                .strip_prefix(species.name)
                .unwrap_or(&blocked.text)
                .trim_start();
            format!("**{}** {rest}", species.name)
        }
    };
    let gated = lineage::item_only_targets(species, config);
    for target in lineage::targets(species, view.generation) {
        if let Some(needs) = gated.get(&target.id) {
            opening.push('\n');
            opening.push_str(&rules::item_form_line(needs, target.name));
        }
    }
    opening.push('\n');
    opening.push_str(&rules::keeps(view.individual.shiny));
    opening
}

/// Le texte et les boutons de l'écran, à mesure qu'on les ajoute.
struct Screen {
    lines: Vec<String>,
    buttons: Vec<TwButton>,
}

impl Screen {
    /// L'évolution sans aide, si les exemplaires suffisent.
    fn base_way(&mut self, config: &Pokemon, view: &View, subject: Subject, plan: &Plan) {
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
    /// premier.
    fn item_ways(&mut self, config: &Pokemon, view: &View, subject: Subject) {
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
            if !rules::can_pay(&with, &stock) || item_lines.len() >= 5 {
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
    fn ditto_way(&mut self, config: &Pokemon, view: &View, subject: Subject, plan: &Plan) {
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

/// Rien à proposer : ce qui manque, avec les chiffres, et ce qui comblerait le manque.
fn shortage(config: &Pokemon, view: &View, base: &Result<Plan, rules::Blocked>) -> String {
    let stock = view.stock;
    // Les non verrouillés, celui qui évolue compris : ce que la v1 annonçait.
    let free = stock.sacrificeable + u32::from(!view.individual.locked);
    let owned = Some((stock.total, free));
    let plan = match base {
        Ok(plan) => plan,
        Err(blocked) => {
            // L'objet exigé est en poche : ce sont les exemplaires qui manquent.
            let held = view.usable.iter().flatten().find_map(|key| {
                rules::plan(
                    config,
                    view.generation,
                    view.species,
                    None,
                    Some(key),
                    false,
                )
                .ok()
            });
            return match held {
                Some(with) => rules::refused(&rules::shortage(
                    view.species.name,
                    with.required,
                    with.sacrifices,
                    owned,
                )),
                None if view.usable.is_some() && !blocked.needs.is_empty() => format!(
                    "{}{}",
                    rules::refused(&blocked.text),
                    rules::needs_hint(blocked.needs.len())
                ),
                None => rules::refused(&blocked.text),
            };
        }
    };
    let mut lines = vec![rules::refused(&rules::shortage(
        view.species.name,
        plan.required,
        plan.sacrifices,
        owned,
    ))];
    for item in items::all(config) {
        let Some(evolution) = item.item.evolution.as_ref() else {
            continue;
        };
        if evolution.targets.is_none()
            && evolution.choose.is_none()
            && item.open_in(config, view.generation)
        {
            lines.push(rules::helper_hint(
                evolution.quantity,
                item.emoji,
                item.label,
                evolution.copies,
            ));
        }
    }
    if species::ditto(view.generation).is_some() && stock.total >= 2 {
        let fill = rules::fill(config, plan.sacrifices, stock.total, stock.sacrificeable);
        if fill.dittos > 0 {
            lines.push(rules::ditto_hint(
                fill.dittos,
                stock.dittos,
                stock.dittos - stock.ditto_free,
            ));
        }
    }
    lines.join("\n")
}

/// L'écran du choix de la forme : un bouton par forme, au prix du choix (celui de l'objet qui le
/// laisse, ou avec Métamorph en renfort).
pub(super) fn choices(config: &Pokemon, generation: u8, subject: Subject, path: Path<'_>) -> Edit {
    let Some(species) = species::get(subject.species) else {
        return Edit::Notice(rules::READ_FAILED.to_owned());
    };
    let item = path.item().and_then(|key| items::get(config, key));
    let plan = match rules::plan(config, generation, species, None, None, false) {
        Ok(plan) => plan,
        Err(blocked) => return Edit::Notice(rules::refused(&blocked.text)),
    };
    let priced = plan.targets.first().and_then(|first| {
        rules::plan(
            config,
            generation,
            species,
            Some(first.id),
            path.item(),
            false,
        )
        .ok()
    });
    let reinforcement = match (item, path) {
        (Some(item), _) => Some(format!("{} {}", item.emoji, item.label)),
        (None, Path::Ditto) => Some("Métamorph en renfort".to_owned()),
        _ => None,
    };
    let (points, sacrifices) = priced.map_or((plan.points, plan.sacrifices), |priced| {
        (priced.points, priced.sacrifices)
    });
    let prompt = rules::choose_prompt(points, sacrifices, reinforcement.as_deref());
    let mut buttons: Vec<TwButton> = plan
        .targets
        .iter()
        .map(|target| {
            button(
                run(subject, Target::Form(target.id), path),
                target.name.to_owned(),
                ButtonStyle::Primary,
                None,
            )
        })
        .collect();
    buttons.push(button(
        Button::Open {
            pokemon: subject.pokemon,
            species: subject.species,
            filter: subject.from.species,
            page: subject.from.page,
        }
        .encode(),
        "◀ Retour".to_owned(),
        ButtonStyle::Secondary,
        None,
    ));
    let mut container = ContainerBuilder::new()
        .accent_color(Some(PURPLE))
        .component(TextDisplayBuilder::new(prompt).build());
    for row in ui::rows(buttons) {
        container = container.component(row);
    }
    Edit::Panel(vec![container.build().into()])
}
