use std::sync::Arc;

use serenity::all::{Client, GatewayIntents};

use crate::app::AppState;
use crate::bot::events::Handler;
use crate::error::AppResult;

pub async fn start(state: AppState) -> AppResult<()> {
    let intents = GatewayIntents::GUILDS;
    let mut client = Client::builder(&state.config.discord_token, intents)
        .event_handler(Handler {
            state: Arc::new(state),
        })
        .await?;

    let shard_manager = client.shard_manager.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            tracing::info!("Shutdown dimulai, menghentikan shard...");
            shard_manager.shutdown_all().await;
        }
    });

    client.start().await?;
    Ok(())
}
