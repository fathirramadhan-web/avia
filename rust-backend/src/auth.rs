
use base64::Engine;
use bcrypt::verify;
use sqlx::PgPool;
use tower_cookies::Cookies;
use tower_cookies::cookie::Cookie;

pub async fn login(pool: &PgPool, email: &str, password: &str) -> Result<i64, &'static str> {
    let rec: (i64, String, bool) = sqlx::query_as(
        "SELECT id, password, is_active FROM users WHERE email=$1 LIMIT 1",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .map_err(|_| "user tidak ditemukan")?;

    let active = rec.2;
    if !active {
        return Err("akun tidak aktif");
    }
    let pw = &rec.1;
    match verify(password, pw.as_str()) {
        Ok(true) => Ok(rec.0),
        _ => Err("password salah atau akun tidak aktif"),
    }
}

use hmac::Mac;

fn session_secret() -> Vec<u8> {
    let s = std::env::var("APP_SECRET")
        .or_else(|_| std::env::var("APP_KEY"))
        .unwrap_or_else(|_| "avia-insecure-dev-secret".into());
    s.into_bytes()
}

type HmacSha256 = hmac::Hmac<sha2::Sha256>;

pub fn make_session_value(secret: &[u8], uid: i64, ts: i64) -> String {
    let payload = format!("{ts}.{uid}");
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC menerima kunci ukuran berapa pun");
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{payload}.{sig}"))
}

pub fn verify_session_value(secret: &[u8], value: &str) -> Option<i64> {
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(value).ok()?;
    let s = std::str::from_utf8(&raw).ok()?;
    let (ts, uid, sig) = match s.split_once('.') {
        Some((ts, rest)) => match rest.split_once('.') {
            Some((uid, sig)) => (ts, uid, sig),
            None => return None,
        },
        None => return None,
    };
    let ts: i64 = ts.parse().ok()?;
    let uid: i64 = uid.parse().ok()?;
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(format!("{ts}.{uid}").as_bytes());
    let expect = hex::encode(mac.finalize().into_bytes());
    if !constant_time_eq(&expect, sig) {
        return None;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    if now - ts > 7 * 24 * 3600 {
        return None;
    }
    Some(uid)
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

pub fn set_session(jar: &Cookies, user_id: i64) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let val = make_session_value(&session_secret(), user_id, now);
    let mut c = Cookie::new("session", val);
    c.set_secure(false);
    c.set_path("/");
    jar.add(c);
}

pub fn clear_session(jar: &Cookies) {
    jar.remove(Cookie::named("session"));
}

pub fn get_user_id(jar: &Cookies) -> Option<i64> {
    jar.get("session").and_then(|c| verify_session_value(&session_secret(), c.value()))
}
