use std::sync::Arc;

use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    Permissions,
};

use crate::app::AppState;
use crate::database::repositories::add_subscription;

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

    let categories = command
        .data
        .options()
        .iter()
        .find_map(|option| {
            if option.name == "category" {
                if let serenity::all::ResolvedValue::String(value) = option.value {
                    Some(value.to_string())
                } else {
                    None
                }
            } else {
                None
            }
        })
        .unwrap_or_default();

    let categories: Vec<&str> = categories
        .split(',')
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .collect();
    let categories: Vec<String> = categories.iter().map(|c| c.to_string()).collect();
    let category_refs: Vec<&str> = categories.iter().map(|s| s.as_str()).collect();

    match add_subscription(
        &state.pool,
        &guild_id.to_string(),
        &command.channel_id.to_string(),
        &category_refs,
    )
    .await
    {
        Ok(()) => {
            command
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new().content(format!(
                            "Berita aktif di channel ini. Kategori: {}",
                            if category_refs.is_empty() {
                                "semua".to_string()
                            } else {
                                category_refs.join(", ")
                            }
                        )),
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
                            .content(format!("Gagal menyimpan pengaturan: {error}")),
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
