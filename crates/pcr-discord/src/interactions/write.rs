//! L'écriture d'une réponse différée : le texte, le panneau, l'image jointe ou l'avis qui la
//! remplace, selon l'`Edit` rendu par le handler.

use twilight_http::client::InteractionClient;
use twilight_model::{
    application::interaction::Interaction,
    channel::message::{AllowedMentions, MessageFlags},
    http::attachment::Attachment,
};

use super::Edit;

/// Écrit la réponse différée (ou sa suite, pour un avis) selon `edit`.
pub(super) async fn write(
    client: &InteractionClient<'_>,
    interaction: &Interaction,
    edit: &Edit,
    update: bool,
    visibility: MessageFlags,
) -> Result<twilight_http::Response<twilight_model::channel::Message>, twilight_http::Error> {
    // Personne n'est notifié par une réponse : un classement ou un récapitulatif cite des
    // membres sans les appeler.
    let silent = AllowedMentions::default();
    let request = client
        .update_response(&interaction.token)
        .allowed_mentions(Some(&silent));
    match edit {
        // Le message du composant reste tel quel : l'avis part à sa suite.
        Edit::Notice(text) => {
            client
                .create_followup(&interaction.token)
                .allowed_mentions(Some(&silent))
                .content(text)
                .flags(visibility)
                .await
        }
        // Le menu qui a servi disparaît avec le texte qui le remplace.
        Edit::Text(text) if update => request.content(Some(text)).components(Some(&[])).await,
        Edit::Text(text) | Edit::Content(text) => request.content(Some(text)).await,
        Edit::Classic {
            content,
            components,
        } => {
            request
                .content(Some(content))
                .components(Some(components))
                .await
        }
        Edit::Embed { embed, components } => {
            request
                .content(None)
                .embeds(Some(std::slice::from_ref(embed.as_ref())))
                .components(Some(components))
                .await
        }
        // Un panneau qui en remplace un autre efface l'image jointe de l'ancien (une vitrine) : sans
        // composant qui la cite, elle resterait collée au message.
        Edit::Panel(components) if update => {
            request
                .components(Some(components))
                .attachments(&[])
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Panel(components) => {
            request
                .components(Some(components))
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Panels(panels) => {
            request
                .components(Some(panels.first().map_or(&[], Vec::as_slice)))
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Image {
            components,
            name,
            png,
        } => {
            let file = [Attachment::from_bytes(name.clone(), png.clone(), 0)];
            let request = request.attachments(&file);
            if components.is_empty() {
                request.await
            } else {
                request
                    .components(Some(components))
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .await
            }
        }
        // La suite part après coup (`complete`) : ici, la réponse elle-même.
        Edit::Followed { edit, .. } => {
            Box::pin(write(client, interaction, edit, update, visibility)).await
        }
        Edit::Withdraw(text) => {
            if let Err(error) = client.delete_response(&interaction.token).await {
                tracing::warn!(?error, "could not withdraw a public answer");
            }
            client
                .create_followup(&interaction.token)
                .allowed_mentions(Some(&silent))
                .content(text)
                .flags(MessageFlags::EPHEMERAL)
                .await
        }
    }
}
