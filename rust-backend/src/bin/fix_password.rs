use bcrypt::{hash, DEFAULT_COST};

#[tokio::main]
async fn main() {
    dotenvy::from_filename(".env").ok();
    let email = std::env::var("SEED_OWNER_EMAIL").unwrap_or_else(|_| "owner@avia.local".into());
    let password = std::env::var("SEED_OWNER_PASSWORD").unwrap_or_else(|_| "avia-test-123".into());
    let hashed = hash(&password, DEFAULT_COST).expect("hash password gagal");
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&db_url)
        .await
        .expect("koneksi gagal");
    let _ = sqlx::query("UPDATE users SET password=$2, is_active=true WHERE email=$1")
        .bind(&email)
        .bind(&hashed)
        .execute(&pool)
        .await;
    println!("password owner diperbarui untuk {email}");
}
