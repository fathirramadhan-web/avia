
use crate::error::{AppError, AppResult};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tower_cookies::cookie::Cookie;
use tower_cookies::Cookies;

const CSRF_COOKIE: &str = "csrf_token";

async fn owns(pool: &PgPool, table: &str, user_id: i64, id: i64) -> AppResult<bool> {

    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL)");
    sqlx::query_scalar::<_, bool>(&sql)
        .bind(id)
        .bind(user_id)
        .fetch_one(pool)
        .await
        .map_err(AppError::Db)
}

pub async fn can_view_content(pool: &PgPool, user_id: i64, content_id: i64) -> AppResult<()> {
    if owns(pool, "generated_contents", user_id, content_id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("content {content_id} tidak ditemukan")))
    }
}

pub async fn can_view_project(pool: &PgPool, user_id: i64, project_id: i64) -> AppResult<()> {
    if owns(pool, "video_projects", user_id, project_id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("project {project_id} tidak ditemukan")))
    }
}

pub async fn can_view_product(pool: &PgPool, user_id: i64, product_id: i64) -> AppResult<()> {
    if owns(pool, "affiliate_products", user_id, product_id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("product {product_id} tidak ditemukan")))
    }
}

pub async fn can_view_account(pool: &PgPool, user_id: i64, account_id: i64) -> AppResult<()> {
    if owns(pool, "social_accounts", user_id, account_id).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("account {account_id} tidak ditemukan")))
    }
}

static RATE_LIMITS: OnceLock<Mutex<HashMap<String, (Instant, u32)>>> = OnceLock::new();

pub fn rate_limit(key: &str, max_per_minute: u32) -> bool {
    let state = RATE_LIMITS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = state.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let entry = map.entry(key.to_string()).or_insert((now, 0));
    if now.duration_since(entry.0) >= Duration::from_secs(60) {
        *entry = (now, 0);
    }
    if entry.1 >= max_per_minute {
        return false;
    }
    entry.1 += 1;
    true
}

pub fn new_csrf_token() -> String {
    use rand::Rng;
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..32).map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char).collect()
}

pub fn set_csrf_cookie(jar: &Cookies, token: &str) {
    let mut cookie = Cookie::new(CSRF_COOKIE, token.to_string());
    cookie.set_http_only(true);
    cookie.set_path("/");
    cookie.set_secure(false);
    cookie.set_same_site(tower_cookies::cookie::SameSite::Lax);
    jar.add(cookie);
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn verify_csrf(jar: &Cookies, form_token: Option<&str>) -> bool {
    match (jar.get(CSRF_COOKIE), form_token) {
        (Some(cookie), Some(form)) => constant_time_eq(cookie.value(), form),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_allows_up_to_max_then_blocks() {
        let key = "test-rate-limit-2-of-3";
        assert!(rate_limit(key, 2));
        assert!(rate_limit(key, 2));
        assert!(!rate_limit(key, 2));
    }

    #[test]
    fn csrf_tokens_are_32_chars_and_distinct() {
        let a = new_csrf_token();
        let b = new_csrf_token();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert_ne!(a, b);
    }

    #[test]
    fn csrf_verify_accepts_match_rejects_wrong_and_missing() {
        let jar = Cookies::default();
        let token = new_csrf_token();
        set_csrf_cookie(&jar, &token);
        assert!(jar.get(CSRF_COOKIE).unwrap().http_only().unwrap_or(false));
        assert!(verify_csrf(&jar, Some(&token)));
        assert!(!verify_csrf(&jar, Some("token-salah")));
        assert!(!verify_csrf(&jar, None));
        assert!(!verify_csrf(&Cookies::default(), Some(&token)));
    }
}
