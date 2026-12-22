use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions, ResolvedValue,
};

use crate::app::AppState;
use crate::bot::commands::locale_for_guild;
use crate::database::repositories::set_guild_locale;
use crate::i18n::{Locale, fill, texts};

pub fn language_message(ui_locale: Locale, current: Locale, selected: Option<Locale>) -> String {
    match selected {
        Some(new_locale) => fill(
            texts(new_locale).language_set,
            &[new_locale.display_name().to_string()],
        ),
        None => fill(
            texts(ui_locale).language_current,
            &[current.display_name().to_string()],
        ),
    }
}

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    state: &Arc<AppState>,
) -> serenity::Result<()> {
    let locale = locale_for_guild(&state.pool, command.guild_id).await;
    let text = texts(locale);
    if !is_admin(command) {
        return respond(ctx, command, text.admin_only).await;
    }

    let Some(guild_id) = command.guild_id else {
        return respond(ctx, command, text.guild_only).await;
    };

    let selected = command.data.options().iter().find_map(|option| {
        if option.name == "language" {
            if let ResolvedValue::String(value) = option.value {
                Some(Locale::from_code(value))
            } else {
                None
            }
        } else {
            None
        }
    });

    let message = match selected {
        Some(new_locale) => {
            match set_guild_locale(&state.pool, &guild_id.to_string(), new_locale).await {
                Ok(()) => language_message(locale, locale, Some(new_locale)),
                Err(error) => format!("{}: {error}", text.language_failed),
            }
        }
        None => language_message(locale, locale, None),
    };
    respond(ctx, command, message).await
}

async fn respond(
    ctx: &Context,
    command: &CommandInteraction,
    text: impl Into<String>,
) -> serenity::Result<()> {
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
