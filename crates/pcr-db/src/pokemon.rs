//! Le jeu Pokémon : apparitions (`spawn`), lancers (`throws`), objets au sol (`drops`), collections
//! (`collection`), boîtes individu par individu (`pc`), sacs (`items`), balls de la boutique en
//! poche (`units`), reventes (`sell`), loterie (`lottery`) et achats de la boutique (`shop`).
//!
//! Toutes ces tables vivent dans `pcr.db` : une collection traverse les années. Les messages publics
//! du jeu sont dans `public_messages`.

pub mod collection;
pub mod drops;
pub mod items;
pub mod lottery;
pub mod pc;
pub mod sell;
pub mod shop;
pub mod spawn;
pub mod throws;
pub mod units;
