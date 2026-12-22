use std::sync::Arc;

use serenity::all::{Context, Interaction, Ready};

use crate::app::AppState;

use super::commands;

pub struct Handler {
    pub state: Arc<AppState>,
}

impl Handler {
    async fn handle(&self, ctx: &Context, interaction: Interaction) {
        let command = match interaction {
            Interaction::Command(command) => command,
            _ => return,
        };

        let token = command.token.clone();
        let result = match command.data.name.as_str() {
            "news" => commands::news::execute(ctx, &command, &self.state).await,
            "latest" => commands::latest::execute(ctx, &command, &self.state.pool).await,
            "status" => commands::status::execute(ctx, &command, &self.state).await,
            "help" => commands::help::execute(ctx, &command, &self.state.pool).await,
            "categories" => commands::categories::execute(ctx, &command, &self.state.pool).await,
            "subscribe" => commands::subscribe::execute(ctx, &command, &self.state).await,
            "unsubscribe" => commands::unsubscribe::execute(ctx, &command, &self.state).await,
            "settings" => commands::settings::execute(ctx, &command, &self.state).await,
            "language" => commands::language::execute(ctx, &command, &self.state).await,
            _ => Ok(()),
        };

        if let Err(error) = result {
            let message = error.to_string().replace(&token, "REDACTED");
            tracing::error!(
                command = %command.data.name,
                guild_id = ?command.guild_id,
                "Gagal menangani slash command: {message}"
            );
        }
    }
}

#[serenity::async_trait]
impl serenity::client::EventHandler for Handler {
    async fn ready(&self, ctx: Context, _ready: Ready) {
        tracing::info!(
            "Terhubung ke Discord sebagai {}",
            ctx.cache.current_user().name
        );

        if let Err(error) =
            serenity::all::Command::set_global_commands(&ctx.http, commands::definitions()).await
        {
            tracing::error!("Gagal mendaftarkan slash command: {error}");
        }

        crate::scheduler::worker::spawn(self.state.clone());
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        self.handle(&ctx, interaction).await;
    }
}
