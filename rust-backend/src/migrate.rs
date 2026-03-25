pub async fn run(pool: &sqlx::PgPool) {
    let sql = include_str!("../migrations/20261124000001_full_schema.sql");
    for stmt in sql.split(';') {
        let stmt = stmt.trim();
        if stmt.is_empty() {
            continue;
        }
        if let Err(e) = sqlx::query(stmt).execute(pool).await {
            tracing::warn!("skip statement migrasi: {e}");
        }
    }
}
