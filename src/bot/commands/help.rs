use serenity::all::{
    CommandInteraction, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
};

use super::{help_text, locale_for_guild};

pub async fn execute(
    ctx: &Context,
    command: &CommandInteraction,
    pool: &sqlx::SqlitePool,
) -> serenity::Result<()> {
    let locale = locale_for_guild(pool, command.guild_id).await;
    command
        .create_response(
            &ctx.http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().content(help_text(locale)),
            ),
        )
        .await
}
