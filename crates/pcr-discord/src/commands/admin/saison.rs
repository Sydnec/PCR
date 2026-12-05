//! `/admin saison` : l'aperçu du bilan de la saison en cours, de son ouverture à maintenant. C'est
//! le bilan que le bot publiera à l'ouverture de la génération suivante, calculé tel quel : de quoi
//! vérifier ce qu'il dira, ou régler ses seuils (`pokemon.seasonRecap`), avant l'heure. Rien n'est
//! publié ni enregistré.

use twilight_interactions::command::{CommandModel, CreateCommand};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "saison",
    desc = "Aperçu du bilan de la saison en cours (rien n'est publié ni enregistré)"
)]
pub struct SaisonCommand;
