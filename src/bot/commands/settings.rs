use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::database::repositories::upsert_guild_settings;
use crate::error::AppError;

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

    let max_age = integer_option(command, "max_article_age_hours");
    let max_posts = integer_option(command, "max_posts_per_cycle");

    let result: Result<(), AppError> =
        upsert_guild_settings(&state.pool, &guild_id.to_string(), max_age, max_posts).await;

    let text = match result {
        Ok(()) => {
            let max_age_display = max_age.unwrap_or(state.config.max_article_age_hours);
            let max_posts_display = max_posts.unwrap_or(state.config.max_posts_per_cycle as i64);
            format!(
                "**Pengaturan server**\nUmur artikel maksimal: {max_age_display} jam\nMaksimal berita per siklus: {max_posts_display}\nKirim otomatis: aktif\n\nAtur: /settings max_article_age_hours:<angka> max_posts_per_cycle:<angka>"
            )
        }
        Err(error) => format!("Pengaturan gagal disimpan: {error}"),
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
