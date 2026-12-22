//! Le Centre Pokémon : le message permanent du salon du jeu (ADR 0007), d'où chacun ouvre en privé
//! son Pokédex, son aventure, son tirage du jour, la boutique, ses cannes, un échange ou le parc safari. Ses boutons ne portent personne : ils
//! répondent à celui qui clique.

use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:hub|dex` : le Pokédex de celui qui clique.
    Pokedex,
    /// `pk:hub|adv` : son aventure.
    Adventure,
    /// `pk:hub|lot` : son tirage du jour (aussi depuis Mon aventure).
    Lottery,
    /// `pk:hub|shop` : la boutique des balls spéciales.
    Shop,
    /// `pk:hub|fish` : ses cannes, pour lancer sa ligne.
    Fishing,
    /// `pk:hub|trade` : un brouillon d'échange, ouvert à tous tant qu'il ne choisit personne.
    Trades,
    /// `pk:hub|safari` : le parc safari (sa visite en cours, un parc offert, ou une entrée à acheter :
    /// l'ancienne `/pk safari`).
    Safari,
    /// `pk:hub|quest` : ses quêtes du jour et de la semaine (aussi depuis Mon aventure).
    Quests,
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        if parsed.action != "pk:hub" {
            return None;
        }
        match parsed.arg(0)? {
            "dex" => Some(Self::Pokedex),
            "adv" => Some(Self::Adventure),
            "lot" => Some(Self::Lottery),
            "shop" => Some(Self::Shop),
            "fish" => Some(Self::Fishing),
            "trade" => Some(Self::Trades),
            "safari" => Some(Self::Safari),
            "quest" => Some(Self::Quests),
            _ => None,
        }
    }

    pub fn encode(self) -> String {
        let target = match self {
            Self::Pokedex => "dex",
            Self::Adventure => "adv",
            Self::Lottery => "lot",
            Self::Shop => "shop",
            Self::Fishing => "fish",
            Self::Trades => "trade",
            Self::Safari => "safari",
            Self::Quests => "quest",
        };
        ids::encode("pk:hub", &[&target])
    }
}
