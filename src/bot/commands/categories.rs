use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
};
use sqlx::{Row, SqlitePool};

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    pool: &SqlitePool,
) -> serenity::Result<()> {
    let rows = sqlx::query("SELECT DISTINCT category FROM news_sources ORDER BY category")
        .fetch_all(pool)
        .await;
    let text = match rows {
        Ok(rows) if rows.is_empty() => "Belum ada kategori yang dikonfigurasi.".to_string(),
        Ok(rows) => {
            let categories = rows
                .iter()
                .map(|row| row.try_get::<String, _>("category"))
                .collect::<Result<Vec<_>, _>>();
            match categories {
                Ok(categories) => format!(
                    "Kategori berita:\n{}",
                    categories
                        .iter()
                        .map(|c| format!("- {c}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
                Err(error) => format!("Gagal membaca kategori: {error}"),
            }
        }
        Err(error) => format!("Gagal membaca kategori: {error}"),
    };
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(text),
            ),
        )
        .await
}
