use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::bot::commands::locale_for_guild;
use crate::database::repositories::upsert_guild_settings;
use crate::error::AppError;
use crate::i18n::texts;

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

    let Some(guild_id) = command.guild_id else {
        return command
            .create_response(
                &ctx.http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(text.guild_only)
                        .ephemeral(true),
                ),
            )
            .await;
    };

    let max_age = integer_option(command, "max_article_age_hours");
    let max_posts = integer_option(command, "max_posts_per_cycle");

    let result: Result<(), AppError> =
        upsert_guild_settings(&state.pool, &guild_id.to_string(), max_age, max_posts).await;

    let content = match result {
        Ok(()) => {
            let max_age_display = max_age.unwrap_or(state.config.max_article_age_hours);
            let max_posts_display = max_posts.unwrap_or(state.config.max_posts_per_cycle as i64);
            format!(
                "{}\n{}: {} {}\n{}: {}\n{}\n{}: {}\n\n{}",
                text.settings_title,
                text.settings_max_age,
                max_age_display,
                text.hours_unit,
                text.settings_max_posts,
                max_posts_display,
                text.settings_auto_send,
                text.settings_language,
                locale.display_name(),
                text.settings_hint
            )
        }
        Err(error) => format!("{}: {error}", text.settings_failed),
    };

    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await
}

fn integer_option(command: &CommandInteraction, name: &str) -> Option<i64> {
    command.data.options().iter().find_map(|option| {
        if option.name == name {
            if let serenity::all::ResolvedValue::Integer(value) = option.value {
                Some(value)
            } else {
                None
            }
        } else {
            None
        }
    })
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
