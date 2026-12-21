use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::scheduler::worker::{Trigger, run_cycle};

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
    command.defer_ephemeral(&ctx.http).await?;
    match run_cycle(state, Trigger::Manual).await {
        Ok(report) => command
            .edit_response(
                &ctx.http,
                serenity::builder::EditInteractionResponse::new().content(format!(
                    "Collection selesai. {} artikel baru, {} berhasil dikirim.",
                    report.inserted, report.published
                )),
            )
            .await
            .map(|_| ()),
        Err(error) => {
            let text = if error.to_string().contains("masih berjalan") {
                "Collection lain sedang berjalan. Coba lagi beberapa saat.".to_string()
            } else {
                format!("Collection gagal: {error}")
            };
            command
                .edit_response(
                    &ctx.http,
                    serenity::builder::EditInteractionResponse::new().content(text),
                )
                .await
                .map(|_| ())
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
