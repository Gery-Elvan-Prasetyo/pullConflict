use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use serenity::model::application::ResolvedValue;

use crate::bot::commands::locale_for_guild;
use crate::database::repositories::list_recent;
use crate::i18n::{fill, texts};
use crate::news::publisher::build_latest_embeds;

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    pool: &sqlx::SqlitePool,
) -> serenity::Result<()> {
    let locale = locale_for_guild(pool, command.guild_id).await;
    let text = texts(locale);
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
        Ok(rows) => {
            let articles: Vec<_> = rows
                .into_iter()
                .skip(start as usize)
                .take(5)
                .map(|row| row.to_article())
                .collect();
            build_latest_embeds(&articles, page, locale)
        }
        Err(error) => {
            command
                .create_response(
                    &ctx.http,
                    CreateInteractionResponse::Message(
                        CreateInteractionResponseMessage::new()
                            .content(format!("{}: {error}", text.articles_read_failed)),
                    ),
                )
                .await?;
            return Ok(());
        }
    };

    let response = if embeds.is_empty() {
        CreateInteractionResponseMessage::new().content(text.latest_empty)
    } else {
        CreateInteractionResponseMessage::new()
            .content(fill(text.latest_page, &[page.to_string()]))
            .embeds(embeds)
    };
    command
        .create_response(&ctx.http, CreateInteractionResponse::Message(response))
        .await
}
