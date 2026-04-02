
mod config;
mod crypto;
mod error;
mod models;
mod modules;
mod routes;
mod services;

mod auth;
mod frontend;
mod frontend_studio;
mod migrate;

use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;

pub fn spawn_scheduler(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            match crate::modules::integrations::run_due_schedules(&pool).await {
                Ok(0) => {}
                Ok(n) => tracing::info!("scheduler memproses {n} jadwal jatuh tempo"),
                Err(e) => tracing::warn!("scheduler gagal: {e}"),
            }
        }
    });
}

async fn recover_stale_render_jobs(pool: &sqlx::PgPool) {
    match sqlx::query(
        "UPDATE video_render_jobs SET status='failed', stage='failed', \
         error_message='recovered-stale: job menggantung lebih dari 1 jam; silakan coba lagi (retry).', \
         completed_at=now(), updated_at=now() \
         WHERE status IN ('queued','preparing','rendering','finalizing') AND updated_at < now() - interval '1 hour'",
    )
    .execute(pool)
    .await
    {
        Ok(r) if r.rows_affected() > 0 => tracing::warn!("recovery: {} render job basi ditandai failed (recovered-stale)", r.rows_affected()),
        Ok(_) => {}
        Err(e) => tracing::warn!("recovery render job gagal: {e}"),
    }
}

#[tokio::main]
async fn main() {
    dotenvy::from_filename(".env").ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse().unwrap()))
        .init();

    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL wajib diisi (lihat .env.example)");
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&db_url)
        .await
        .expect("gagal koneksi PostgreSQL — jalankan migrasi dulu (sqlx migrate run)");

    migrate::run(&pool).await;


    recover_stale_render_jobs(&pool).await;

    spawn_scheduler(pool.clone());

    let app = routes::build_router(pool);
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8000);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!("AVIA Rust server berjalan di http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.expect("gagal bind");
    axum::serve(listener, app).await.expect("server gagal");
}
