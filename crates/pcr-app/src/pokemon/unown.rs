//! `/zarbi` : écrire un message en Zarbi, avec les seules lettres qu'on possède. La vérification
//! (Zarbi jouable, longueur, lettres) se fait avant toute réponse publique : un refus reste privé.
//! Le dessin vient ensuite (`draw`), sans transaction : il ne fait que lire des illustrations.

use pcr_core::pokemon::{dex::unown_closed, emojis, species, unown as rules};
use pcr_db::{DbError, pokemon::collection};

use super::images;
use crate::{App, error::UseCaseError, outbox::Web};

/// Un message prêt à dessiner : une illustration par lettre distincte, et les lignes qui y
/// renvoient (`None` : un blanc entre deux mots).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// Le message tel qu'il a été tapé.
    pub text: String,
    /// Les lettres distinctes (clés de forme), dans l'ordre des `urls`.
    pub letters: Vec<String>,
    pub urls: Vec<String>,
    pub lines: Vec<Vec<Option<usize>>>,
}

/// Vérifie que `user` peut écrire `text` en Zarbi. Une collection illisible se dit telle quelle (la
/// v1 non plus ne publiait rien).
pub async fn prepare(app: &App, user: i64, text: &str) -> Result<Prepared, UseCaseError> {
    let generation = super::generation(app);
    let unown = species::unown();
    let Some(species) = unown.filter(|species| species.is_available(generation)) else {
        return Err(UseCaseError::refused(unown_closed(unown)));
    };
    let config = app.game_config();
    let words = rules::words(text);
    rules::check(&config.pokemon.unown_text, &words).map_err(UseCaseError::refused)?;
    let owned = {
        let read = async {
            let mut conn = app.db.reader().acquire().await?;
            collection::forms(&mut conn, user, i64::from(species.id)).await
        };
        read.await.map_err(|error: DbError| {
            tracing::error!(?error, "reading the unown letters failed");
            UseCaseError::refused(rules::READ_FAILED)
        })?
    };
    let needed = rules::needed(&words);
    let missing: Vec<char> = needed
        .iter()
        .copied()
        .filter(|letter| !owned.iter().any(|form| form.as_str() == letter.to_string()))
        .collect();
    if !missing.is_empty() {
        return Err(UseCaseError::refused(rules::missing(
            species,
            &missing,
            needed.len(),
        )));
    }
    let letters: Vec<char> = needed.into_iter().collect();
    let per_line = usize::try_from(config.pokemon.unown_text.letters_per_line).unwrap_or(1);
    let lines = rules::lines(&words, per_line)
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|letter| letter.and_then(|l| letters.iter().position(|known| *known == l)))
                .collect()
        })
        .collect();
    let urls = letters
        .iter()
        .map(|letter| species.sprite_url(false, Some(&letter.to_string())))
        .collect();
    let letters = letters.iter().map(char::to_string).collect();
    Ok(Prepared {
        text: text.to_owned(),
        letters,
        urls,
        lines,
    })
}

/// Le message tel qu'il a été tapé, ses lettres en emojis du bot ; `None` s'il manque l'emoji d'une
/// seule lettre (l'image prend alors le relais).
pub fn emoji_text(app: &App, prepared: &Prepared) -> Option<String> {
    let found = app.emojis.load();
    let emojis: Vec<&str> = prepared
        .letters
        .iter()
        .map(|letter| found.get(&emojis::unown_name(letter)).map(String::as_str))
        .collect::<Option<_>>()?;
    Some(rules::emoji_message(&prepared.text, |letter| {
        prepared
            .letters
            .iter()
            .position(|known| known.chars().eq(std::iter::once(letter)))
            .map(|at| emojis[at])
    }))
}

/// L'image du message, ou `None` si une seule lettre n'a pas pu se lire.
pub async fn draw(app: &App, web: &dyn Web, prepared: Prepared) -> Option<Vec<u8>> {
    images::unown(app, web, &prepared.urls, prepared.lines).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
        match result {
            Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn only_owned_letters_write() {
        let t = TestApp::new("unown", "2026-11-27T12:00:00Z").await;
        let unown = species::unown().expect("Zarbi").id;
        for form in ["a", "b", "c"] {
            t.sql(format!(
                "INSERT INTO pokemon_owned (user_id, species_id, form, origin, obtained_at)
                 VALUES (1, {unown}, '{form}', 'capture', 1)"
            ))
            .await;
        }
        let prepared = prepare(&t.app, 1, "Ab cab").await.expect("prepare");
        assert_eq!(prepared.urls.len(), 3);
        assert_eq!(
            prepared.lines,
            [vec![Some(0), Some(1), None, Some(2), Some(0), Some(1)]]
        );
        assert_eq!(
            refusal(prepare(&t.app, 1, "Bac à sable").await),
            "❌ Il te manque 3 lettres de Zarbi pour ce message : **E**, **L**, **S** (tu en as 3 \
             sur 6)."
        );
        let closed = t.at("2025-01-01T12:00:00Z");
        assert!(refusal(prepare(&closed, 1, "a").await).starts_with("❌ Zarbi n'est pas encore"));
        t.close().await;
    }
}
