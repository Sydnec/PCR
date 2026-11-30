//! Le Centre Pokémon : le message permanent du salon du Centre (`pokemon_center_channel_id`), d'où
//! chacun ouvre en privé son Pokédex ou son aventure (ADR 0007). Le worker des messages publics le
//! poste et le réécrit (type `center`) ; réveillé à chaque démarrage, son contenu suit la version du
//! bot, et il est reposté s'il a disparu ou changé de salon.

use pcr_db::{DbError, public_messages};

use crate::App;

/// Le type de message public du Centre.
pub const MESSAGE: &str = "center";
/// Il n'y a qu'un Centre.
const ENTITY: i64 = 1;

/// Déclare ou réveille le Centre, au démarrage ; `false` : pas de salon du Centre configuré.
pub async fn refresh(app: &App) -> Result<bool, DbError> {
    let Some(channel) = app
        .instance
        .discord
        .pokemon_center_channel_id
        .and_then(|id| i64::try_from(id).ok())
    else {
        return Ok(false);
    };
    let mut conn = app.db.writer().acquire().await?;
    let now = app.clock.now().as_millisecond();
    public_messages::refresh(&mut conn, MESSAGE, ENTITY, channel, now).await?;
    drop(conn);
    app.public_messages_changed();
    Ok(true)
}

/// Ce que montre le Centre : le fil des apparitions, à citer, et le site, à ouvrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub spawn_channel: Option<u64>,
    pub site: Option<String>,
}

/// Le site n'est proposé que sur une adresse web : Discord refuserait tout le message pour un lien
/// qu'il ne sait pas ouvrir.
pub fn view(app: &App) -> View {
    let url = &app.instance.web.public_url;
    View {
        spawn_channel: app.instance.discord.pokemon_channel_id,
        site: (url.starts_with("https://") || url.starts_with("http://")).then(|| url.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    /// Le message du Centre : salon, identifiant, version, disparu.
    async fn row(t: &TestApp) -> (i64, i64, i64, bool) {
        let channel = t
            .scalar("SELECT channel_id FROM public_messages WHERE kind = 'center'")
            .await;
        let message = t
            .scalar("SELECT coalesce(message_id, 0) FROM public_messages WHERE kind = 'center'")
            .await;
        let version = t
            .scalar("SELECT version FROM public_messages WHERE kind = 'center'")
            .await;
        let gone = t
            .scalar("SELECT gone_at IS NOT NULL FROM public_messages WHERE kind = 'center'")
            .await;
        (channel, message, version, gone == 1)
    }

    #[tokio::test]
    async fn the_center_is_declared_then_woken_and_reposted_when_lost() {
        let t = TestApp::new("center", "2026-11-27T12:00:00Z").await;
        let none = t.with_instance(|instance| instance.discord.pokemon_center_channel_id = None);
        assert!(!refresh(&none).await.expect("refresh"));
        let app =
            t.with_instance(|instance| instance.discord.pokemon_center_channel_id = Some(900));
        assert!(refresh(&app).await.expect("refresh"));
        assert_eq!(row(&t).await, (900, 0, 1, false));

        // Posté, puis réveillé au démarrage suivant : réécrit à sa place.
        t.sql(
            "UPDATE public_messages SET message_id = 55, synced_version = 1 WHERE kind = 'center'",
        )
        .await;
        refresh(&app).await.expect("refresh");
        assert_eq!(row(&t).await, (900, 55, 2, false));

        // Supprimé à la main : reposté.
        t.sql("UPDATE public_messages SET gone_at = 1, synced_version = 2 WHERE kind = 'center'")
            .await;
        refresh(&app).await.expect("refresh");
        assert_eq!(row(&t).await, (900, 0, 3, false));

        // Le salon change : reposté dans le nouveau.
        t.sql(
            "UPDATE public_messages SET message_id = 56, synced_version = 3 WHERE kind = 'center'",
        )
        .await;
        let moved =
            t.with_instance(|instance| instance.discord.pokemon_center_channel_id = Some(901));
        refresh(&moved).await.expect("refresh");
        assert_eq!(row(&t).await, (901, 0, 4, false));
        t.close().await;
    }
}
