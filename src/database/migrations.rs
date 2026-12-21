use sqlx::SqlitePool;

use crate::error::AppResult;

pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}
