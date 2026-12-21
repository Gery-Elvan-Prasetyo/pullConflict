use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::database::repositories::remove_subscription;

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> serenity::Result<()> {
    if !is_admin(command) {
        return command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Perintah ini hanya untuk administrator.")
                        .ephemeral(true),
                ),
            )
            .await;
    }

    let Some(guild_id) = command.guild_id else {
        return command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("Perintah ini hanya bisa dipakai di server Discord.")
                        .ephemeral(true),
                ),
            )
            .await;
    };

    match remove_subscription(
        &state.pool,
        &guild_id.to_string(),
        &command.channel_id.to_string(),
    )
    .await
    {
        Ok(()) => {
            command
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content("Berita dimatikan di channel ini."),
                    ),
                )
                .await
        }
        Err(error) => {
            command
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("Gagal memperbarui pengaturan: {error}")),
                    ),
                )
                .await
        }
    }
}

fn is_admin(command: &CommandInteraction) -> bool {
    command
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|permissions| {
            permissions.contains(Permissions::ADMINISTRATOR)
                || permissions.contains(Permissions::MANAGE_GUILD)
        })
        .unwrap_or(false)
}
