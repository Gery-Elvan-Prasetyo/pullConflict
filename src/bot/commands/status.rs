use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::database::repositories::feed_summary;

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> serenity::Result<()> {
    if !command
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|permissions| {
            permissions.contains(Permissions::ADMINISTRATOR)
                || permissions.contains(Permissions::MANAGE_GUILD)
        })
        .unwrap_or(false)
    {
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

    let summary = feed_summary(&state.pool).await;
    let text = match summary {
        Ok(summary) => format!(
            "**Status pullConflict**\nKoneksi Discord: aktif\nFeed dikonfigurasi: {}\nFeed sehat: {}\nFeed gagal: {}\nArtikel ditemukan: {}\nUptime proses: {:?}",
            summary.total,
            summary.ok,
            summary.failed,
            summary.discovered_count,
            state.started_at.elapsed()
        ),
        Err(error) => format!("Status database gagal dibaca: {error}"),
    };
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(text)
                    .ephemeral(true),
            ),
        )
        .await
}
