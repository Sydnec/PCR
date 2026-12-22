//! Le jeu Pokémon : apparitions (`spawn`), lancers (`throws`), objets au sol (`drops`), doublons (`duplicates`), collections
//! (`collection`), boîtes individu par individu (`pc`), sacs (`items`), balls de la boutique en
//! poche (`units`), évolutions (`evolution`), œufs (`eggs`), reventes (`sell`), échanges (`trades`), loterie (`lottery`), achats de la boutique (`shop`) et starters
//! de génération (`starter`).
//!
//! Toutes ces tables vivent dans `pcr.db` : une collection traverse les années. Les messages publics
//! du jeu sont dans `public_messages`.

pub mod collection;
pub mod drops;
pub mod duplicates;
pub mod eggs;
pub mod evolution;
pub mod items;
pub mod lottery;
pub mod pc;
pub mod pc_boxes;
pub mod quests;
pub mod safari;
pub mod season;
pub mod sell;
pub mod shop;
pub mod showcase;
pub mod spawn;
pub mod starter;
pub mod throws;
pub mod trade_drafts;
pub mod trades;
pub mod units;
