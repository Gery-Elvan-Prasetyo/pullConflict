use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use sqlx::{Row, SqlitePool};

use crate::bot::commands::locale_for_guild;
use crate::i18n::{fill, texts};

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    pool: &SqlitePool,
) -> serenity::Result<()> {
    let locale = locale_for_guild(pool, command.guild_id).await;
    let text = texts(locale);
    let rows = sqlx::query("SELECT DISTINCT category FROM news_sources ORDER BY category")
        .fetch_all(pool)
        .await;
    let content = match rows {
        Ok(rows) if rows.is_empty() => text.no_categories.to_string(),
        Ok(rows) => {
            let categories = rows
                .iter()
                .map(|row| row.try_get::<String, _>("category"))
                .collect::<Result<Vec<_>, _>>();
            match categories {
                Ok(categories) => fill(
                    text.category_list,
                    &[categories
                        .iter()
                        .map(|category| format!("- {category}"))
                        .collect::<Vec<_>>()
                        .join("\n")],
                ),
                Err(error) => format!("{}: {error}", text.categories_failed),
            }
        }
        Err(error) => format!("{}: {error}", text.categories_failed),
    };
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(content),
            ),
        )
        .await
}
