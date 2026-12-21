use serenity::all::{
    CommandInteraction, Context, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage,
};
use serenity::model::application::ResolvedValue;

use crate::database::repositories::list_recent;
use crate::news::publisher::build_embed;

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    pool: &sqlx::SqlitePool,
) -> serenity::Result<()> {
    let page = command
        .data
        .options()
        .iter()
        .find_map(|option| {
            if option.name == "page" {
                if let ResolvedValue::Integer(value) = option.value {
                    Some(value.max(1))
                } else {
                    None
                }
            } else {
                None
            }
        })
        .unwrap_or(1);
    let start = (page - 1) * 5;
    let rows = list_recent(pool, start + 5).await;
    let embeds = match rows {
        Ok(rows) => rows
            .into_iter()
            .skip(start as usize)
            .take(5)
            .map(|row| build_embed(&row.to_article()))
            .collect::<Vec<CreateEmbed>>(),
        Err(error) => {
            command
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("Artikel gagal dibaca: {error}")),
                    ),
                )
                .await?;
            return Ok(());
        }
    };

    let response = if embeds.is_empty() {
        CreateInteractionResponseMessage::new().content("Belum ada artikel untuk ditampilkan.")
    } else {
        CreateInteractionResponseMessage::new()
            .content(format!("Artikel terbaru, halaman {page}."))
            .embeds(embeds)
    };
    command
        .create_response(&ctx.http, CreateInteractionResponse::Message(response))
        .await
}
