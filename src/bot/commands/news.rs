use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::bot::commands::locale_for_guild;
use crate::i18n::{fill, texts};
use crate::scheduler::worker::{Trigger, run_cycle};

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> serenity::Result<()> {
    let locale = locale_for_guild(&state.pool, command.guild_id).await;
    let text = texts(locale);
    if !is_admin(command) {
        return command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(text.admin_only)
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
                serenity::builder::EditInteractionResponse::new().content(fill(
                    text.cycle_done,
                    &[report.inserted.to_string(), report.published.to_string()],
                )),
            )
            .await
            .map(|_| ()),
        Err(error) => {
            let response = if error.to_string().contains("masih berjalan") {
                text.cycle_running.to_string()
            } else {
                format!("{}: {error}", text.cycle_failed)
            };
            command
                .edit_response(
                    &ctx.http,
                    serenity::builder::EditInteractionResponse::new().content(response),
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
