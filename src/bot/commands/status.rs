use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::bot::commands::locale_for_guild;
use crate::database::repositories::feed_summary;
use crate::i18n::texts;

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> serenity::Result<()> {
    let locale = locale_for_guild(&state.pool, command.guild_id).await;
    let text = texts(locale);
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
                        .content(text.admin_only)
                        .ephemeral(true),
                ),
            )
            .await;
    }

    let summary = feed_summary(&state.pool).await;
    let response = match summary {
        Ok(summary) => format!(
            "{}\n{}\n{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {:?}",
            text.status_title,
            text.discord_connected,
            text.feeds_configured,
            summary.total,
            text.feeds_healthy,
            summary.ok,
            text.feeds_failed,
            summary.failed,
            text.articles_discovered,
            summary.discovered_count,
            text.process_uptime,
            state.started_at.elapsed()
        ),
        Err(error) => format!("{}: {error}", text.status_failed),
    };
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(response)
                    .ephemeral(true),
            ),
        )
        .await
}
