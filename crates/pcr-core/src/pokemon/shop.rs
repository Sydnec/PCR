//! La boutique des balls spéciales (`/pk boutique` en v1) : ce que fait chaque ball, les refus de
//! l'achat avec leurs chiffres, et les boutons qui achètent. Une ball achetée ne sert qu'aux Pokémon
//! qui apparaissent après son achat ; un dresseur n'en garde que `maxHeld` de chaque et n'en achète
//! que `dailyLimit` de chaque par jour (celui de Paris en v2). Textes de la v1.

use super::{lineage, species};
use crate::{
    config::{Pokemon, SpecialBall},
    format, ids,
};

/// Ce que fait une ball spéciale, en une phrase lue dans son `bonus` : la boutique de Discord et
/// celle du site disent la même chose, et suivent la config. Seules les espèces des générations
/// ouvertes sont nommées.
pub fn effect(config: &Pokemon, ball: &SpecialBall, generation: u8) -> String {
    let times = format::decimal(ball.bonus.multiplier);
    let others = format::decimal(ball.multiplier);
    if ball.bonus.fished == Some(true) {
        return format!("×{times} sur les Pokémon pêchés, ×{others} sur les autres.");
    }
    if ball.bonus.item.is_some() {
        let names: Vec<&str> = lineage::item_only_evolvers(config)
            .into_iter()
            .filter_map(|id| species::available(id, generation))
            .map(|species| species.name)
            .collect();
        let names = if names.is_empty() {
            String::new()
        } else {
            format!(" ({})", names.join(", "))
        };
        return format!(
            "×{times} sur les Pokémon qui n'évoluent qu'avec un objet{names}, ×{others} sur les autres."
        );
    }
    format!("Capture ×{others}.")
}

pub const TITLE: &str = "Boutique des balls spéciales";
pub const EMPTY: &str = "La boutique n'a rien en vente pour l'instant.";
pub const NOT_FOR_SALE: &str = "❌ Cette ball n'est pas en vente.";
pub const BAD_QUANTITY: &str = "❌ La quantité doit être d'au moins 1.";
/// Une panne : la transaction a été annulée, rien n'est parti.
pub const FAILED: &str = "❌ Erreur base de données : rien n'a été débité.";
pub const READ_FAILED: &str = "❌ Impossible de lire la boutique.";
/// Ce que dit chaque achat réussi : on n'achète pas pour le Pokémon en cours.
pub const AFTER: &str =
    "Elles servent aux Pokémon qui apparaîtront à partir de maintenant — pas à celui en cours.";

/// La poche est pleine.
pub fn pocket_full(held: i64, limit: u32, quantity: i64) -> String {
    let room = (i64::from(limit) - held).max(0);
    format!(
        "❌ Tu en as {} sur {} : tu peux encore en acheter {}, pas {}.",
        format::number(held),
        format::number(i64::from(limit)),
        format::number(room),
        format::number(quantity)
    )
}

/// Le quota du jour est atteint. Le compteur repart au minuit de Paris (la v1 : minuit UTC).
pub fn daily_full(bought: i64, limit: u32, quantity: i64) -> String {
    let rest = (i64::from(limit) - bought).max(0);
    format!(
        "❌ Tu en as acheté {} sur {} aujourd'hui : tu peux encore en acheter {}, pas {}. Le \
         compteur repart à minuit.",
        format::number(bought),
        format::number(i64::from(limit)),
        format::number(rest),
        format::number(quantity)
    )
}

/// Le solde ne couvre pas l'achat.
pub fn too_expensive(cost: i64, balance: i64) -> String {
    format!(
        "❌ Il te faut {} points, tu en as {}.",
        format::number(cost),
        format::number(balance)
    )
}

/// L'achat conclu.
pub fn bought(emoji: &str, quantity: i64, label: &str, cost: i64) -> String {
    format!(
        "✅ {emoji} **{}× {label}** pour **{}** points.\n{AFTER}",
        format::number(quantity),
        format::number(cost)
    )
}

/// Les boutons de la boutique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button<'a> {
    /// `pk:shop|<ball>` : la modale de la quantité.
    Buy { ball: &'a str },
    /// `pk:shopm|<ball>` : cette modale, envoyée.
    BuyForm { ball: &'a str },
}

impl<'a> Button<'a> {
    pub fn parse(custom_id: &'a str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let ball = parsed.arg(0).filter(|ball| !ball.is_empty())?;
        match parsed.action {
            "pk:shop" => Some(Self::Buy { ball }),
            "pk:shopm" => Some(Self::BuyForm { ball }),
            _ => None,
        }
    }

    pub fn encode(self) -> String {
        match self {
            Self::Buy { ball } => ids::encode("pk:shop", &[&ball]),
            Self::BuyForm { ball } => ids::encode("pk:shopm", &[&ball]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ball_says_what_it_does() {
        let config = Pokemon::default();
        let balls = &config.capture.special_balls;
        assert_eq!(
            effect(&config, &balls.appat, 2),
            "×3 sur les Pokémon pêchés, ×1 sur les autres."
        );
        assert_eq!(
            effect(&config, &balls.catalyseur, 2),
            "×4 sur les Pokémon qui n'évoluent qu'avec un objet (Onix, Hypocéan, Insécateur, \
             Porygon), ×1 sur les autres."
        );
        assert_eq!(
            effect(&config, &balls.catalyseur, 3),
            "×4 sur les Pokémon qui n'évoluent qu'avec un objet (Onix, Hypocéan, Insécateur, \
             Porygon, Coquiperl), ×1 sur les autres."
        );
        let plain = SpecialBall {
            multiplier: 1.5,
            ..SpecialBall::default()
        };
        assert_eq!(effect(&config, &plain, 2), "Capture ×1,5.");
    }

    #[test]
    fn refusals_give_the_numbers() {
        assert_eq!(
            pocket_full(8, 10, 3),
            "❌ Tu en as 8 sur 10 : tu peux encore en acheter 2, pas 3."
        );
        assert_eq!(
            daily_full(7, 10, 4),
            "❌ Tu en as acheté 7 sur 10 aujourd'hui : tu peux encore en acheter 3, pas 4. Le \
             compteur repart à minuit."
        );
        assert_eq!(
            too_expensive(2_300, 450),
            "❌ Il te faut 2\u{202f}300 points, tu en as 450."
        );
    }

    #[test]
    fn buttons_read_back_as_written() {
        for button in [
            Button::Buy { ball: "appat" },
            Button::BuyForm { ball: "catalyseur" },
        ] {
            assert_eq!(Button::parse(&button.encode()), Some(button));
        }
        assert_eq!(Button::parse("pk:shop|"), None);
    }
}
