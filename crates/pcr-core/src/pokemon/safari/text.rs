//! Les textes du parc, repris de la v1 (`safari.js`, `embeds.js`, `interactions.js`,
//! `/pk safari`, `/admin safarispawn`) : les embeds deviennent des panneaux, `/pk safari` devient
//! le bouton du Centre.

use super::Outcome;
use crate::{config::Safari, format};

pub const ALREADY_ENTERED: &str =
    "❌ Tu es déjà entré dans ce parc safari : c'est une visite par dresseur.";
pub const REPLAYED: &str = "❌ Cette action a déjà été jouée.";
pub const NOT_YOURS: &str = "❌ Cette visite du parc n'est pas la tienne.";
pub const OVER: &str = "❌ Ta visite du parc safari est terminée.";
pub const NOT_FINISHED: &str = "❌ Ta visite n'est pas terminée.";
pub const ALREADY_SHARED: &str = "❌ Ce bilan a déjà été partagé.";
pub const LIVE_ALREADY: &str = "❌ Ta visite est déjà partagée.";
pub const PARK_CLOSED: &str = "❌ Ce parc safari a fermé ses portes.";
pub const RESERVED: &str = "❌ Ce parc safari est réservé à un autre dresseur.";
pub const DISABLED: &str = "❌ Le parc safari est fermé pour le moment.";
pub const EMPTY_POOL: &str = "❌ Aucune espèce disponible pour le parc safari.";
pub const PARK_BLOCKED: &str =
    "❌ Un parc safari est déjà ouvert, ou le délai entre deux parcs n'est pas écoulé.";
pub const LIVE_IN_DM: &str = "❌ Le partage en direct se fait dans un salon du serveur.";
pub const NO_CHANNEL: &str = "❌ Salon introuvable.";
pub const RESUMED: &str = "🏕️ Tu reprends ta visite là où tu l'avais laissée.";
pub const CANCELLED: &str = "↩️ Entrée annulée : rien n'a été débité.";

/// Le bot ne peut pas publier dans le salon du clic : rien n'est consommé.
pub fn cannot_post(channel: i64) -> String {
    format!("❌ Je ne peux pas publier dans <#{channel}>.")
}

pub fn shared_in(channel: i64) -> String {
    format!("✅ Bilan partagé dans <#{channel}>.")
}

pub fn live_in(channel: i64) -> String {
    format!("📡 Ta visite est en direct dans <#{channel}>.")
}

/// Un direct se clôt sur le bilan : sans cette phrase, l'absence du bouton « Partager mon bilan »
/// ressemblerait à un oubli.
pub fn live_recap(channel: i64) -> String {
    format!("📡 Ton bilan remplace le direct dans <#{channel}>.")
}

/// L'appât refusé avant de consommer l'action : seul un clic sur un écran périmé arrive ici.
pub fn not_hungry(name: &str) -> String {
    format!("❌ **{name}** n'a plus faim, un appât de plus ne changerait rien.")
}

pub fn cooldown(retry_at_ms: i64) -> String {
    format!(
        "⏳ Tu as déjà visité le parc récemment. Prochaine entrée possible <t:{}:R>.",
        retry_at_ms.div_euclid(1000)
    )
}

pub fn too_expensive(price: i64, balance: i64) -> String {
    format!(
        "❌ L'entrée du parc safari coûte **{}** points, tu en as **{}**.",
        format::number(price),
        format::number(balance)
    )
}

/// Une visite offerte attend : on ne fait pas payer la même chose sans le dire.
pub fn free_park(safari: &Safari) -> String {
    format!(
        "🏕️ Un parc safari est ouvert en ce moment et **ton entrée est offerte** !\nUtilise le \
         bouton *« Entrer dans le parc »* sur son message plutôt que de payer **{}** points.",
        format::number(i64::from(safari.entry_price))
    )
}

/// Ce que l'entrée payante consomme : un Ticket Safari s'il en reste, sinon le prix et ce qu'il
/// restera.
pub fn cost_line(tickets: i64, price: i64, balance: i64) -> String {
    if tickets > 0 {
        format!(
            "🎟️ Un **Ticket Safari** sera utilisé (tu en as **{}**), aucun point débité.",
            format::number(tickets)
        )
    } else {
        format!(
            "**{}** points seront débités : il t'en restera **{}**.",
            format::number(price),
            format::number(balance - price)
        )
    }
}

/// La question de l'entrée payante quand une seule génération est ouverte.
pub fn confirm(actions: u32, cost_line: &str) -> String {
    format!(
        "🏕️ **Entrer dans le parc safari ?** {actions} actions, et plus rien à débourser \
         ensuite.\n{cost_line}"
    )
}

/// Le message du choix des générations ; `cost_line` pour l'entrée payante.
pub fn picker(cost_line: Option<&str>) -> String {
    let after = cost_line.map_or_else(
        || "\nTon entrée est offerte.".to_owned(),
        |line| format!("\n{line}"),
    );
    format!(
        "🌿 **Quelles générations vises-tu ?** Les rencontres de ta visite ne viendront que \
         d'elles.{after}"
    )
}

pub const PICKER_PLACEHOLDER: &str = "Les générations que tu vises";

pub fn generation_label(ordinal: &str) -> String {
    format!("{ordinal} génération")
}

pub fn generation_species(count: usize) -> String {
    format!(
        "{} espèces à croiser",
        format::number(i64::try_from(count).unwrap_or(i64::MAX))
    )
}

pub const ENTER_LABEL: &str = "Entrer dans le parc";
pub const TICKET_LABEL: &str = "Utiliser mon Ticket et entrer";
pub const CANCEL_LABEL: &str = "Annuler";
pub const BAIT_LABEL: &str = "Appâter";
pub const FLEE_LABEL: &str = "Essayer de fuir";
pub const LIVE_LABEL: &str = "Partager en direct";
pub const SHARE_LABEL: &str = "Partager mon bilan";

pub fn pay_label(price: i64) -> String {
    format!("Payer {} points et entrer", format::number(price))
}

pub fn entered_with_ticket(label: &str, safari: &Safari) -> String {
    format!(
        "🎟️ Tu présentes ton **{label}** à l'entrée et franchis les grilles du parc safari. \
         **{} actions**, et pas un point dépensé.",
        safari.actions_per_session
    )
}

pub fn entered_paying(safari: &Safari) -> String {
    format!(
        "🏕️ Tu paies **{}** points et franchis les grilles du parc safari. **{} actions**, et \
         plus rien à débourser.",
        format::number(i64::from(safari.entry_price)),
        safari.actions_per_session
    )
}

// ---------------------- Message du parc ----------------------

pub fn park_title(reserved: bool) -> &'static str {
    if reserved {
        "🏕️ Un parc safari privé vient d'ouvrir"
    } else {
        "🏕️ Le Parc Safari ouvre ses portes !"
    }
}

pub fn park_intro(reserved_for: Option<i64>) -> String {
    reserved_for.map_or_else(
        || "Les grilles sont ouvertes à **tout le monde**, et l'entrée est offerte.".to_owned(),
        |user| format!("Ce parc est réservé à <@{user}>."),
    )
}

pub const PARK_AWAITS: &str = "Ce qui t'attend";

pub fn park_awaits(safari: &Safari) -> String {
    format!(
        "**{} actions**, et pas un point dépensé.\nLes évolutions, les Pokémon rares et les \
         légendaires y sont bien plus fréquents qu'à l'état sauvage, et les shinies deux fois plus \
         (1/{}).",
        safari.actions_per_session, safari.shiny_odds
    )
}

pub const PARK_PLAYS: &str = "Trois façons de jouer";

pub fn park_plays(safari: &Safari) -> String {
    format!(
        "{} **{}** — tenter la capture\n🍎 **Appâter** — il baisse sa garde, tes chances montent\n\
         🏃 **Essayer de fuir** — passer au Pokémon suivant",
        safari.ball.emoji, safari.ball.label
    )
}

pub fn park_closes(expires_at_ms: i64) -> String {
    format!("**Fermeture** <t:{}:R>", expires_at_ms.div_euclid(1000))
}

pub fn park_entries(entries: i64) -> String {
    format!("**Dresseurs entrés** {}", format::number(entries))
}

pub fn park_footer(park: i64, reserved: bool) -> String {
    if reserved {
        format!("Parc #{park} · une seule visite")
    } else {
        format!("Parc #{park} · une seule visite par dresseur")
    }
}

pub const PARK_CLOSED_TITLE: &str = "🏕️ Le parc safari a fermé ses portes";

pub fn park_closed(entries: i64) -> String {
    match entries {
        0 => "Personne n'est venu. Les Pokémon rares peuvent souffler.".to_owned(),
        1 => "**1** dresseur l'a visité.".to_owned(),
        n => format!("**{}** dresseurs l'ont visité.", format::number(n)),
    }
}

pub fn park_opened(park: i64, target: Option<&str>, paused: bool, resumed: bool) -> String {
    let whom = target
        .map(|name| format!(" pour **{name}**"))
        .unwrap_or_default();
    let pause = if paused {
        " Les apparitions sont suspendues."
    } else if resumed {
        " Les apparitions reprennent immédiatement."
    } else {
        ""
    };
    format!("✅ Parc safari **#{park}** ouvert{whom}.{pause}")
}

// ---------------------- La visite ----------------------

/// Le récit de la dernière action, en tête de la rencontre : la seule trace qu'en garde le joueur.
/// Après un raté, on dit que c'est le même Pokémon : l'écran se redessine à l'identique et passait
/// pour une nouvelle rencontre. `finished` : la visite s'arrête là, il n'y a plus rien à retenter.
pub fn outcome_line(outcome: Outcome, name: &str, safari: &Safari, finished: bool) -> String {
    match outcome {
        Outcome::Catch => format!("🎉 **{name}** est capturé ! Il rejoint ton Pokédex."),
        Outcome::Miss if finished => format!(
            "❌ Raté ! **{name}** s'est dégagé de ta {}.",
            safari.ball.label
        ),
        Outcome::Miss => format!(
            "❌ Raté ! Ta {} n'a pas suffi, mais **{name}** est toujours là !",
            safari.ball.label
        ),
        Outcome::MissFled => format!("❌ Raté — et **{name}** en a profité pour détaler !"),
        Outcome::Bait => {
            format!("🍎 Tu jettes de l'appât. **{name}** se régale et baisse sa garde.")
        }
        Outcome::BaitFled => format!("🍎 **{name}** engloutit la baie... et détale aussitôt !"),
        Outcome::Fled => "🏃 Tu t'éclipses sans demander ton reste.".to_owned(),
        Outcome::FleeFailed => {
            format!("🏃 Tu tentes de filer... mais **{name}** te barre la route !")
        }
    }
}

/// Une action passée, racontée au public : la troisième personne et le passé.
pub fn event_line(outcome: Outcome, name: &str, safari: &Safari) -> String {
    match outcome {
        Outcome::Catch => format!("🎉 **{name}** capturé !"),
        Outcome::Miss => format!("❌ {} ratée sur **{name}**", safari.ball.label),
        Outcome::MissFled => format!("❌ Raté, et **{name}** a détalé"),
        Outcome::Bait => format!("🍎 Appât lancé à **{name}**"),
        Outcome::BaitFled => format!("🍎 **{name}** a mangé l'appât et détalé"),
        Outcome::Fled => format!("🏃 Fuite devant **{name}**"),
        Outcome::FleeFailed => format!("🏃 Fuite ratée, **{name}** barre la route"),
    }
}

/// Le Pokédex du dresseur pour la variante rencontrée (`normal`, `shiny` : ses exemplaires) ;
/// `them` la raconte aux spectateurs du direct.
pub fn owned_line(normal: i64, shiny: i64, encounter_shiny: bool, them: bool) -> String {
    let mine = if encounter_shiny { shiny } else { normal };
    if mine > 0 {
        let times = if mine > 1 {
            format!(" (×{})", format::number(mine))
        } else {
            String::new()
        };
        let what = if encounter_shiny {
            "Déjà en shiny"
        } else {
            "Déjà capturé"
        };
        return format!("✅ {what}{times}");
    }
    match (encounter_shiny, them) {
        (false, _) if shiny > 0 => "✅ Déjà capturé (en shiny)".to_owned(),
        (false, true) => "🆕 Il lui manque !".to_owned(),
        (false, false) => "🆕 Il te manque !".to_owned(),
        (true, true) if normal > 0 => "🆕 Shiny inédit ! (la normale est déjà là)".to_owned(),
        (true, false) if normal > 0 => "🆕 Shiny inédit ! (tu as la normale)".to_owned(),
        (true, true) => "🆕 Shiny inédit, et l'espèce lui manque !".to_owned(),
        (true, false) => "🆕 Shiny inédit, et l'espèce te manque !".to_owned(),
    }
}

pub fn encounter_title(name: &str, shiny: bool) -> String {
    if shiny {
        format!("✨ Un {name} SHINY vous observe ! ✨")
    } else {
        format!("Un {name} sauvage vous observe...")
    }
}

/// Les chances, l'appât avalé et le risque de fuite : sans ce dernier chiffre, la nervosité gagnée
/// en appâtant serait invisible. Le risque s'arrondit à l'entier : un cran de réglage, pas une
/// probabilité dérivée.
pub fn chances(probability: f64, stacks: u32, factor: f64, flee: f64) -> String {
    let bait = if stacks > 0 {
        let plural = if stacks > 1 { "s" } else { "" };
        format!(" 🍎 ×{} ({stacks} appât{plural})", format::decimal(factor))
    } else {
        String::new()
    };
    format!(
        "{}{bait}\n💨 {} qu'il détale",
        crate::pokemon::display::chance(probability),
        format::percent(flee, 0)
    )
}

pub fn actions_left(left: i64, safari: &Safari) -> String {
    format!(
        "**{}** / {}",
        format::number(left),
        safari.actions_per_session
    )
}

pub fn encounter_footer(dex: u16, encounter_no: i64) -> String {
    format!("Parc safari · Pokédex n°{dex} · rencontre n°{encounter_no}")
}

// ---------------------- Direct et bilan ----------------------

pub const DEFAULT_AUTHOR: &str = "Un dresseur";
pub const RECENT_ACTIONS: &str = "Dernières actions";
pub const NO_ACTIONS: &str = "*La visite commence.*";
pub const NOTHING_YET: &str = "*Rien pour l'instant.*";
pub const THEIR_LINEAGE: &str = "Sa lignée";
pub const THEIR_DEX: &str = "Son Pokédex";

pub fn live_author(name: &str) -> String {
    format!("{name} · en direct du parc safari")
}

pub fn live_title(name: &str, shiny: bool) -> String {
    if shiny {
        format!("✨ Un {name} SHINY ! ✨")
    } else {
        format!("Un {name} sauvage")
    }
}

pub fn live_actions(left: i64, safari: &Safari) -> String {
    format!(
        "**{}** / {} actions restantes",
        format::number(left),
        safari.actions_per_session
    )
}

pub fn live_catches(count: usize) -> String {
    format!(
        "Prises ({})",
        format::number(i64::try_from(count).unwrap_or(i64::MAX))
    )
}

pub const RECAP_TITLE: &str = "🏕️ Fin de la visite";

/// Une visite expirée avant la fin le dit : un bilan à mi-parcours se lirait comme 25 actions jouées.
pub fn expired_before_end(left: i64) -> Option<String> {
    (left > 0).then(|| {
        let s = if left > 1 { "s" } else { "" };
        format!(
            "⌛ Les grilles ont fermé avant la fin : **{}** action{s} jamais jouée{s}.",
            format::number(left)
        )
    })
}

/// La phrase du bilan ; `author` le signe pour le salon.
pub fn recap_line(caught: usize, author: Option<&str>) -> String {
    let (who, verb) = author.map_or(("Tu".to_owned(), "ressors"), |name| {
        (format!("**{name}**"), "ressort")
    });
    if caught > 0 {
        format!(
            "{who} {verb} du parc avec **{}** Pokémon.",
            format::number(i64::try_from(caught).unwrap_or(i64::MAX))
        )
    } else {
        format!("{who} {verb} du parc les mains vides. Ça arrive.")
    }
}

pub fn recap_catches_title(public: bool) -> &'static str {
    if public { "Ses prises" } else { "Tes prises" }
}

pub const RECAP_NOTHING: &str = "*Rien du tout.*";

pub fn recap_actions_title(safari: &Safari) -> String {
    format!("{} actions", safari.actions_per_session)
}

pub fn recap_actions(safari: &Safari, balls: i64, baits: i64, flees: i64) -> String {
    let s = |n: i64| if n > 1 { "s" } else { "" };
    format!(
        "{} {balls} lancer{} · 🍎 {baits} appât{} · 🏃 {flees} fuite{}",
        safari.ball.emoji,
        s(balls),
        s(baits),
        s(flees)
    )
}

pub fn recap_footer(session: i64) -> String {
    format!("Session #{session}")
}
