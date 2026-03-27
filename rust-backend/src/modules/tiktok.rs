use crate::config::AppConfig;
use crate::crypto::{encrypt, key_from_app_key, redact};
use crate::error::{AppError, AppResult};
use crate::modules::activity_logs;
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

pub fn random_state() -> String {
    use rand::Rng;
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..48).map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char).collect()
}

pub fn pkce_code_verifier() -> String {
    use rand::Rng;
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut rng = rand::thread_rng();
    (0..64).map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char).collect()
}

/// TikTok Desktop PKCE S256 uses Hex-encoded SHA-256 of code_verifier per TikTok Login Kit Desktop docs.
pub fn pkce_code_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn normalize_scopes(raw: &str) -> String {
    let mut out = Vec::new();
    for s in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !out.contains(&s.to_string()) {
            out.push(s.to_string());
        }
    }
    if out.is_empty() {
        "user.info.basic".to_string()
    } else {
        out.join(",")
    }
}

pub fn create_authorization_url(cfg: &AppConfig, client_key: &str, platform: &str) -> (String, String) {
    let state = random_state();
    let scopes = normalize_scopes(&cfg.tiktok_scopes);
    let plat = platform.trim().to_ascii_lowercase();
    let mut url = format!(
        "{}?client_key={}&response_type=code&scope={}&redirect_uri={}&state={}",
        cfg.tiktok_auth_base_url,
        urlencode(client_key),
        urlencode(&scopes),
        urlencode(&cfg.tiktok_redirect_uri),
        urlencode(&state),
    );
    let verifier = if plat == "desktop" {
        let v = pkce_code_verifier();
        url.push_str(&format!("&code_challenge={}", urlencode(&pkce_code_challenge(&v))));
        url.push_str("&code_challenge_method=S256");
        v
    } else {
        String::new()
    };
    (url, format!("{state}\u{0}{verifier}"))
}

pub fn validate_state(stored: &str, incoming: &str) -> bool {
    let expected = stored.split('\u{0}').next().unwrap_or("");
    !expected.is_empty() && incoming == expected
}

pub fn extract_verifier(stored: &str) -> Option<String> {
    stored
        .split('\u{0}')
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn allowed_user_info_fields(scopes: &[String]) -> Vec<&'static str> {
    let mut fields = Vec::new();
    if scopes.iter().any(|s| s == "user.info.basic") {
        fields.extend_from_slice(&["open_id", "union_id", "avatar_url", "display_name"]);
    }
    if scopes.iter().any(|s| s == "user.info.profile") {
        fields.extend_from_slice(&["username", "bio_description", "profile_deep_link", "is_verified"]);
    }
    if scopes.iter().any(|s| s == "user.info.stats") {
        fields.extend_from_slice(&["follower_count", "following_count", "likes_count", "video_count"]);
    }
    if fields.is_empty() {
        fields.extend_from_slice(&["open_id", "union_id", "avatar_url", "display_name"]);
    }
    fields
}

pub async fn exchange_and_store(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: i64,
    client_key: &str,
    client_secret: &str,
    code: &str,
) -> AppResult<i64> {
    exchange_and_store_with_verifier(pool, cfg, user_id, client_key, client_secret, code, None).await
}

pub async fn exchange_and_store_with_verifier(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: i64,
    client_key: &str,
    client_secret: &str,
    code: &str,
    code_verifier: Option<&str>,
) -> AppResult<i64> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let mut form_body = format!(
        "client_key={}&client_secret={}&code={}&grant_type=authorization_code&redirect_uri={}",
        urlencode(client_key),
        urlencode(client_secret),
        urlencode(code),
        urlencode(&cfg.tiktok_redirect_uri)
    );
    if let Some(v) = code_verifier.filter(|s| !s.trim().is_empty()) {
        form_body.push_str(&format!("&code_verifier={}", urlencode(v)));
    }

    let resp = client
        .post("https://open.tiktokapis.com/v2/oauth/token/")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal menukar token TikTok (HTTP {status}): {}",
            redact(body["error_description"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    let access = body["access_token"].as_str().unwrap_or("").to_string();
    let refresh = body["refresh_token"].as_str().unwrap_or("").to_string();
    let openid = body["open_id"].as_str().unwrap_or("").to_string();
    if access.is_empty() {
        return Err(AppError::Upstream("TikTok tidak mengembalikan access_token.".into()));
    }

    let expires_in = body["expires_in"].as_i64().unwrap_or(86400).max(0);
    let refresh_expires_in = body["refresh_expires_in"].as_i64().unwrap_or(31536000).max(0);
    let expires_at = Some(Utc::now() + Duration::seconds(expires_in));
    let refresh_expires_at = Some(Utc::now() + Duration::seconds(refresh_expires_in));

    let granted_scope_str = body["scope"]
        .as_str()
        .map(normalize_scopes)
        .unwrap_or_else(|| normalize_scopes(&cfg.tiktok_scopes));
    let scope_vec: Vec<String> = granted_scope_str
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let fields = allowed_user_info_fields(&scope_vec).join(",");

    let mut display_name: Option<String> = None;
    let mut handle: Option<String> = None;
    let mut avatar_url: Option<String> = None;
    let mut profile_stats = json!({});

    if let Ok(profile) = client
        .get("https://open.tiktokapis.com/v2/user/info/")
        .query(&[("fields", fields.as_str())])
        .header("Authorization", format!("Bearer {access}"))
        .send()
        .await
    {
        if profile.status().is_success() {
            if let Ok(p) = profile.json::<Value>().await {
                let u = &p["data"]["user"];
                display_name = u["display_name"].as_str().map(str::to_string);
                avatar_url = u["avatar_url"].as_str().map(str::to_string);
                handle = u["username"]
                    .as_str()
                    .map(|h| format!("@{}", h.trim_start_matches('@')))
                    .or_else(|| display_name.as_ref().map(|d| format!("@{d}")));
                profile_stats = json!({
                    "follower_count": u["follower_count"],
                    "following_count": u["following_count"],
                    "likes_count": u["likes_count"],
                    "video_count": u["video_count"],
                    "bio_description": u["bio_description"],
                    "profile_deep_link": u["profile_deep_link"],
                    "is_verified": u["is_verified"],
                    "union_id": u["union_id"],
                });
            }
        }
    }

    let app_key = std::env::var("APP_KEY").unwrap_or_default();
    let key = key_from_app_key(&app_key);
    let enc_access = encrypt(&key, &access);
    let enc_refresh = if refresh.is_empty() {
        None
    } else {
        Some(encrypt(&key, &refresh))
    };
    let scopes_json = json!(scope_vec);
    let oauth_meta = json!({
        "environment": cfg.tiktok_environment,
        "platform": cfg.tiktok_oauth_platform,
        "token_type": body["token_type"],
    });

    let existing: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM social_accounts WHERE user_id=$1 AND platform='tiktok' AND external_account_id=$2 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(&openid)
    .fetch_optional(pool)
    .await?;

    let account_id = if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE social_accounts SET display_name=COALESCE($2,display_name),
             handle=COALESCE($3,handle), avatar_url=COALESCE($4,avatar_url),
             access_token_encrypted=$5, refresh_token_encrypted=COALESCE($6,refresh_token_encrypted),
             token_expires_at=$7, refresh_token_expires_at=$8, scopes=$9, profile_stats=$10,
             oauth_metadata=$11, status='connected', connected_at=now(), last_synced_at=now(),
             disconnected_at=NULL, last_error=NULL, updated_at=now() WHERE id=$1",
        )
        .bind(id)
        .bind(&display_name)
        .bind(&handle)
        .bind(&avatar_url)
        .bind(&enc_access)
        .bind(&enc_refresh)
        .bind(expires_at)
        .bind(refresh_expires_at)
        .bind(&scopes_json)
        .bind(&profile_stats)
        .bind(&oauth_meta)
        .execute(pool)
        .await?;
        id
    } else {
        let row: (i64,) = sqlx::query_as(
            "INSERT INTO social_accounts (
                user_id, platform, external_account_id, display_name, handle, avatar_url,
                access_token_encrypted, refresh_token_encrypted, token_expires_at, refresh_token_expires_at,
                scopes, profile_stats, oauth_metadata, status, affiliate_status,
                connected_at, last_synced_at, created_at, updated_at
             ) VALUES ($1,'tiktok',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'connected','unverified',now(),now(),now(),now())
             RETURNING id",
        )
        .bind(user_id)
        .bind(&openid)
        .bind(&display_name)
        .bind(handle.as_deref().unwrap_or(&cfg.brand_handle))
        .bind(&avatar_url)
        .bind(&enc_access)
        .bind(&enc_refresh)
        .bind(expires_at)
        .bind(refresh_expires_at)
        .bind(&scopes_json)
        .bind(&profile_stats)
        .bind(&oauth_meta)
        .fetch_one(pool)
        .await?;
        row.0
    };

    activity_logs::log(
        pool,
        Some(user_id),
        "tiktok_integration",
        "oauth_connected",
        &format!("Akun TikTok terhubung via OAuth v2 resmi (account #{account_id})."),
        "info",
        Some(json!({ "social_account_id": account_id })),
    )
    .await;

    Ok(account_id)
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_roundtrip() {
        let stored = format!("{}\u{0}", random_state());
        let state = stored.split('\u{0}').next().unwrap();
        assert!(validate_state(&stored, state));
        assert!(!validate_state(&stored, "salah"));
    }
    #[test]
    fn pkce_deterministic() {
        let v = "abc";
        assert_eq!(pkce_code_challenge(v), pkce_code_challenge(v));
        assert_eq!(pkce_code_challenge(v).len(), 64);
    }
    #[test]
    fn scopes_dedup() {
        assert_eq!(
            normalize_scopes("user.info.basic, user.info.basic, user.info.profile"),
            "user.info.basic,user.info.profile"
        );
    }
}
