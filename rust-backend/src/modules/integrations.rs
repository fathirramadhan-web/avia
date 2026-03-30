use crate::config::AppConfig;
use crate::crypto::{decrypt, encrypt, key_from_app_key, redact};
use crate::error::{AppError, AppResult};
use crate::modules::{activity_logs, ai_core, content_generation, product_catalog, tiktok};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

const TIKTOK_TOKEN_URL: &str = "https://open.tiktokapis.com/v2/oauth/token/";
const TIKTOK_REVOKE_URL: &str = "https://open.tiktokapis.com/v2/oauth/revoke/";
const TIKTOK_USER_INFO_URL: &str = "https://open.tiktokapis.com/v2/user/info/";

const ANALYSIS_POINTS: [&str; 15] = [
    "market_demand",
    "commission_rate",
    "price_competitiveness",
    "product_quality",
    "seller_reputation",
    "review_sentiment",
    "sales_velocity",
    "stock_reliability",
    "content_potential",
    "audience_fit",
    "seasonality",
    "differentiation",
    "risk_compliance",
    "shipping_feasibility",
    "overall_recommendation",
];

fn app_key() -> String {
    std::env::var("APP_KEY").unwrap_or_default()
}

fn dec(enc: &str) -> Option<String> {
    decrypt(&key_from_app_key(&app_key()), enc)
}

fn idempotency_key(user_id: i64, video_project_id: i64, scheduled_for: &str) -> String {
    let mut h = Sha256::new();
    h.update(format!("{user_id}:{video_project_id}:{scheduled_for}"));
    format!("{:x}", h.finalize())
}

fn can_publish(account_status: &str, has_access_token: bool) -> bool {
    account_status == "connected" && has_access_token
}

pub async fn get_social_accounts(pool: &PgPool, user_id: i64) -> AppResult<Vec<Value>> {
    let rows: Vec<(i64, String, String, Option<String>, Option<String>, Option<String>, String, String, Option<DateTime<Utc>>, Option<DateTime<Utc>>, Option<DateTime<Utc>>, Option<Value>, Option<Value>, Option<String>)> = sqlx::query_as(
        "SELECT id, platform, handle, external_account_id, display_name, avatar_url, status,
                affiliate_status, last_synced_at, token_expires_at, connected_at, scopes, profile_stats, last_error
         FROM social_accounts
         WHERE user_id=$1 AND deleted_at IS NULL ORDER BY id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.0, "platform": r.1, "handle": r.2,
                "external_account_id": r.3, "display_name": r.4, "avatar_url": r.5,
                "status": r.6, "affiliate_status": r.7,
                "last_synced_at": r.8, "token_expires_at": r.9, "connected_at": r.10,
                "scopes": r.11, "profile_stats": r.12, "last_error": r.13,
            })
        })
        .collect())
}

pub async fn refresh_token(pool: &PgPool, user_id: i64, account_id: i64) -> AppResult<i64> {
    let row: Option<(Option<String>,)> = sqlx::query_as(
        "SELECT refresh_token_encrypted FROM social_accounts
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(account_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let enc = row
        .and_then(|r| r.0)
        .ok_or_else(|| AppError::NotFound(format!("social account {account_id} tidak ditemukan")))?;
    let refresh = dec(&enc).ok_or(AppError::Unauthorized)?;
    let client_key = std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default();
    let client_secret = std::env::var("TIKTOK_CLIENT_SECRET").unwrap_or_default();
    if client_key.is_empty() || client_secret.is_empty() {
        return Err(AppError::Message(
            "TIKTOK_CLIENT_KEY / TIKTOK_CLIENT_SECRET belum dikonfigurasi".into(),
        ));
    }

    let body = format!(
        "client_key={}&client_secret={}&grant_type=refresh_token&refresh_token={}",
        tiktok::urlencode(&client_key),
        tiktok::urlencode(&client_secret),
        tiktok::urlencode(&refresh),
    );
    let resp = reqwest::Client::new()
        .post(TIKTOK_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;
    let status = resp.status();
    let payload: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        let reason = payload["error_description"]
            .as_str()
            .unwrap_or("tidak diketahui")
            .to_string();
        let _ = sqlx::query("UPDATE social_accounts SET last_error=$2, updated_at=now() WHERE id=$1")
            .bind(account_id)
            .bind(&reason)
            .execute(pool)
            .await;
        return Err(AppError::Upstream(format!(
            "Gagal refresh token TikTok (HTTP {status}): {reason}"
        )));
    }
    let access = payload["access_token"].as_str().unwrap_or("");
    if access.is_empty() {
        return Err(AppError::Upstream("TikTok tidak mengembalikan access_token.".into()));
    }
    let new_refresh = payload["refresh_token"].as_str().filter(|s| !s.is_empty());
    let expires_in = payload["expires_in"].as_i64().unwrap_or(0).max(0);
    let refresh_expires_in = payload["refresh_expires_in"].as_i64().unwrap_or(0).max(0);
    let key = key_from_app_key(&app_key());
    let enc_access = encrypt(&key, access);
    let enc_refresh = new_refresh.map(|t| encrypt(&key, t));
    let expires_at = if expires_in > 0 { Some(Utc::now() + Duration::seconds(expires_in)) } else { None };
    let refresh_expires_at = if refresh_expires_in > 0 { Some(Utc::now() + Duration::seconds(refresh_expires_in)) } else { None };

    sqlx::query(
        "UPDATE social_accounts SET access_token_encrypted=$2,
         refresh_token_encrypted=COALESCE($3, refresh_token_encrypted),
         token_expires_at=$4, refresh_token_expires_at=$5,
         status='connected', connected_at=now(), disconnected_at=NULL,
         last_error=NULL, updated_at=now()
         WHERE id=$1 AND user_id=$6",
    )
    .bind(account_id)
    .bind(&enc_access)
    .bind(&enc_refresh)
    .bind(expires_at)
    .bind(refresh_expires_at)
    .bind(user_id)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "tiktok_integration",
        "tiktok_token_refreshed",
        &format!("Token TikTok diperbarui untuk akun {account_id}."),
        "info",
        None,
    )
    .await;
    Ok(account_id)
}

pub async fn sync_account(pool: &PgPool, user_id: i64, account_id: i64) -> AppResult<Value> {
    let row: Option<(Option<String>, Option<Value>, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT access_token_encrypted, scopes, token_expires_at FROM social_accounts
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(account_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    let (enc, scopes_val, expires_at) = row
        .ok_or_else(|| AppError::NotFound(format!("akun {account_id} tidak ditemukan")))?;
    if let Some(exp) = expires_at {
        if exp <= Utc::now() {
            let msg = "Access token TikTok telah kedaluwarsa. Lakukan refresh token atau hubungkan ulang akun.";
            let _ = sqlx::query("UPDATE social_accounts SET status='token_expired', last_error=$2, updated_at=now() WHERE id=$1")
                .bind(account_id)
                .bind(msg)
                .execute(pool)
                .await;
            return Err(AppError::Message(msg.into()));
        }
    }
    let token = enc
        .and_then(|e| dec(&e))
        .ok_or_else(|| AppError::NotFound(format!("token akun {account_id} tidak tersedia")))?;

    let scope_vec: Vec<String> = scopes_val
        .as_ref()
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_else(|| vec!["user.info.basic".to_string()]);
    let fields = tiktok::allowed_user_info_fields(&scope_vec).join(",");

    let resp = reqwest::Client::new()
        .get(TIKTOK_USER_INFO_URL)
        .query(&[("fields", fields.as_str())])
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;
    let status = resp.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        let msg = format!("Token TikTok tidak valid atau izin dicabut (HTTP {status}).");
        let _ = sqlx::query("UPDATE social_accounts SET status='revoked', last_error=$2, updated_at=now() WHERE id=$1")
            .bind(account_id)
            .bind(&msg)
            .execute(pool)
            .await;
        return Err(AppError::Upstream(msg));
    }
    if status.as_u16() == 429 {
        let msg = "Rate limit TikTok Display API terlampaui (HTTP 429).";
        let _ = sqlx::query("UPDATE social_accounts SET last_error=$2, updated_at=now() WHERE id=$1")
            .bind(account_id)
            .bind(msg)
            .execute(pool)
            .await;
        return Err(AppError::Upstream(msg.into()));
    }
    let payload: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal sinkron profil TikTok (HTTP {status}): {}",
            redact(payload["error"]["message"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    let user = &payload["data"]["user"];
    let display_name = user["display_name"].as_str().map(str::to_string);
    let handle = user["username"]
        .as_str()
        .or_else(|| user["unique_id"].as_str())
        .map(|h| format!("@{}", h.trim_start_matches('@')))
        .or_else(|| display_name.as_ref().map(|d| format!("@{d}")));
    let avatar = user["avatar_url"].as_str().map(str::to_string);
    let stats = json!({
        "open_id": user["open_id"],
        "union_id": user["union_id"],
        "follower_count": user["follower_count"],
        "following_count": user["following_count"],
        "likes_count": user["likes_count"].as_i64().or_else(|| user["like_count"].as_i64()),
        "video_count": user["video_count"],
        "bio_description": user["bio_description"],
        "profile_deep_link": user["profile_deep_link"],
        "is_verified": user["is_verified"],
    });
    sqlx::query(
        "UPDATE social_accounts SET display_name=COALESCE($2, display_name),
         handle=COALESCE($3, handle), avatar_url=COALESCE($4, avatar_url),
         profile_stats=$5, status='connected', last_synced_at=now(), last_error=NULL, updated_at=now()
         WHERE id=$1 AND user_id=$6",
    )
    .bind(account_id)
    .bind(&display_name)
    .bind(&handle)
    .bind(&avatar)
    .bind(&stats)
    .bind(user_id)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "tiktok_integration",
        "tiktok_account_synced",
        &format!("Profil TikTok akun {account_id} tersinkron."),
        "info",
        None,
    )
    .await;
    Ok(json!({
        "ok": true, "account_id": account_id,
        "display_name": display_name, "handle": handle, "profile_stats": stats,
    }))
}

pub async fn disconnect_account(pool: &PgPool, user_id: i64, account_id: i64) -> AppResult<()> {
    let token_row: Option<(Option<String>,)> = sqlx::query_as(
        "SELECT access_token_encrypted FROM social_accounts WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(account_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let Some((enc,)) = token_row else {
        return Err(AppError::NotFound(format!("social account {account_id} tidak ditemukan")));
    };

    // Best-effort revoke via TikTok OAuth v2 revoke endpoint
    if let Some(token) = enc.and_then(|e| dec(&e)) {
        let client_key = std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default();
        let client_secret = std::env::var("TIKTOK_CLIENT_SECRET").unwrap_or_default();
        if !client_key.is_empty() && !client_secret.is_empty() {
            let body = format!(
                "client_key={}&client_secret={}&token={}",
                tiktok::urlencode(&client_key),
                tiktok::urlencode(&client_secret),
                tiktok::urlencode(&token),
            );
            let _ = reqwest::Client::new()
                .post(TIKTOK_REVOKE_URL)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body(body)
                .send()
                .await;
        }
    }

    sqlx::query(
        "UPDATE social_accounts SET access_token_encrypted=NULL,
         refresh_token_encrypted=NULL, token_expires_at=NULL,
         refresh_token_expires_at=NULL, status='disconnected',
         disconnected_at=now(), last_error=NULL, updated_at=now()
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(account_id)
    .bind(user_id)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "tiktok_integration",
        "tiktok_account_disconnected",
        &format!("Akun TikTok {account_id} diputus dan token terenkripsi dihapus."),
        "info",
        None,
    )
    .await;
    Ok(())
}

fn hmac_sha256(secret: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 64];
    if secret.len() > 64 {
        key[..32].copy_from_slice(&Sha256::digest(secret));
    } else {
        key[..secret.len()].copy_from_slice(secret);
    }
    let inner: Vec<u8> = (0..64).map(|i| key[i] ^ 0x36).collect();
    let outer: Vec<u8> = (0..64).map(|i| key[i] ^ 0x5c).collect();
    let mut ih = Sha256::new();
    ih.update(&inner);
    ih.update(data);
    let ih = ih.finalize();
    let mut oh = Sha256::new();
    oh.update(&outer);
    oh.update(&ih);
    let oh = oh.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&oh);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn shop_signature(secret: &str, timestamp: i64, params: &[(String, String)]) -> String {
    let mut sorted = params.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let joined: String = sorted.iter().map(|(k, v)| format!("{k}{v}")).collect::<Vec<_>>().join("");
    let to_sign = format!("/product/search{joined}{timestamp}{secret}");
    hex(&hmac_sha256(secret.as_bytes(), to_sign.as_bytes()))
}

pub async fn search_official_products(
    pool: &PgPool,
    user_id: i64,
    keyword: &str,
    category: &str,
) -> AppResult<Value> {
    let app_key = std::env::var("TIKTOK_SHOP_APP_KEY").unwrap_or_default();
    let app_secret = std::env::var("TIKTOK_SHOP_APP_SECRET").unwrap_or_default();
    if app_key.is_empty() {
        return Ok(json!({
            "ok": false,
            "status": "awaiting_official_access",
            "message": "Akses TikTok Shop Affiliate API menunggu persetujuan Partner Center. Input manual tetap tersedia.",
            "products": [],
        }));
    }
    if app_secret.is_empty() {
        return Err(AppError::Message("TIKTOK_SHOP_APP_SECRET belum dikonfigurasi".into()));
    }
    let base = AppConfig::from_env().tiktok_shop_api_base_url;
    let timestamp = Utc::now().timestamp();
    let mut params: Vec<(String, String)> = vec![
        ("app_key".into(), app_key.clone()),
        ("keyword".into(), keyword.to_string()),
        ("timestamp".into(), timestamp.to_string()),
    ];
    if !category.is_empty() {
        params.push(("category".into(), category.to_string()));
    }
    let sign = shop_signature(&app_secret, timestamp, &params);
    params.push(("sign".into(), sign));

    let resp = reqwest::Client::new()
        .get(format!("{base}/product/search"))
        .query(&params)
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;
    let status = resp.status();
    let payload: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal mencari produk TikTok Shop (HTTP {status}): {}",
            payload["message"].as_str().unwrap_or("tidak diketahui")
        )));
    }
    activity_logs::log(
        pool,
        Some(user_id),
        "affiliate_research",
        "official_product_search",
        &format!("Pencarian produk resmi: {keyword} / {category}"),
        "info",
        None,
    )
    .await;
    Ok(payload)
}

fn analysis_messages(product: &Value) -> Vec<Value> {
    let category = product["category"].as_str().unwrap_or("Other / General");
    let guidance = content_generation::category_guidance(category);
    let system = format!(
        "Anda adalah analis produk TikTok Shop Affiliate lintas kategori untuk kreator Indonesia.\n\
         {guidance}\n\n\
         ATURAN KETAT (WAJIB DIPATUHI):\n\
         1. DILARANG mengarang spesifikasi, bahan, kandungan, manfaat medis, harga, komisi, rating, atau klaim produk yang tidak ada dalam data input.\n\
         2. Jika suatu informasi bernilai null atau \"Tidak tersedia\", wajib cantumkan pada daftar `informasi_belum_tersedia`.\n\
         3. Bedakan fakta dari data resmi/manual dengan hal yang masih perlu diverifikasi.\n\
         4. Skor penilaian (0-100) bersifat transparan sebagai indikator kelayakan kurasi konten dan BUKAN prediksi penjualan.\n\
         5. Kembalikan HANYA JSON valid dengan struktur persis berikut:\n\
         {{\"relevansi_niche\": string, \"kesesuaian_audiens\": string, \"potensi_ide_konten\": [string], \
         \"keunggulan\": [string], \"kekurangan_atau_risiko\": [string], \"sudut_edukasi\": string, \
         \"ide_demonstrasi\": string, \"potensi_storytelling\": string, \"informasi_belum_tersedia\": [string], \
         \"rekomendasi_kelayakan\": \"layak|pertimbangkan|tidak_disarankan\", \"alasan_rekomendasi\": string, \
         \"faktor_penilaian\": {{\"relevansi_niche_skor\": number, \"nilai_edukasi_skor\": number, \"kemudahan_demonstrasi_skor\": number, \"kelengkapan_data_skor\": number, \"catatan_transparansi\": string}}}}"
    );
    let facts = json!({
        "nama_produk": product["name"],
        "kategori": category,
        "subkategori": product["subcategory"],
        "brand": product["brand"],
        "deskripsi": product["description"],
        "fitur": product["features"],
        "spesifikasi": product["specifications"],
        "target_audiens": product["target_audience"],
        "seller": product["seller_name"],
        "harga": product["price"],
        "komisi_persen": product["commission_rate"],
        "sumber_data": product["data_source_type"],
        "status_verifikasi": product["verification_status"],
        "catatan_riset": product["research_notes"],
    });
    vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": format!("Analisis produk affiliate berikut secara objektif HANYA berdasarkan data aktual ini:\n{facts}")}),
    ]
}

pub async fn analyze_product(pool: &PgPool, user_id: i64, product_id: i64) -> AppResult<Value> {
    analyze_product_with_provider(pool, user_id, product_id, None).await
}

pub async fn analyze_product_with_provider(
    pool: &PgPool,
    user_id: i64,
    product_id: i64,
    preferred_provider: Option<String>,
) -> AppResult<Value> {
    let row: Option<(Value,)> = sqlx::query_as(
        "SELECT to_jsonb(p) FROM affiliate_products p
         WHERE p.id=$1 AND p.user_id=$2 AND p.deleted_at IS NULL",
    )
    .bind(product_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let product = row
        .map(|r| r.0)
        .ok_or_else(|| AppError::NotFound(format!("produk {product_id} tidak ditemukan")))?;

    let res = ai_core::chat_with_fallback(
        pool,
        &AppConfig::from_env(),
        Some(user_id),
        analysis_messages(&product),
        preferred_provider,
    )
    .await?;
    let text = res["text"].as_str().unwrap_or("").to_string();
    if text.is_empty() {
        return Err(AppError::Upstream("AI tidak mengembalikan teks analisis.".into()));
    }
    let parsed = content_generation::parse_ai_json(&text).unwrap_or_else(|| json!({ "alasan_rekomendasi": text }));
    let fp = &parsed["faktor_penilaian"];
    let scores: Vec<f64> = [
        "relevansi_niche_skor",
        "nilai_edukasi_skor",
        "kemudahan_demonstrasi_skor",
        "kelengkapan_data_skor",
    ]
    .iter()
    .filter_map(|k| fp[*k].as_f64())
    .collect();
    let quality_score = if scores.is_empty() {
        70.0
    } else {
        (scores.iter().sum::<f64>() / scores.len() as f64).clamp(0.0, 100.0).round()
    };

    let breakdown = json!({
        "provider_used": res["provider_used"],
        "model_used": res["model"],
        "faktor_penilaian": fp,
        "points": ANALYSIS_POINTS,
        "disclaimer": "Estimasi kurasi AI — bukan data resmi TikTok Shop.",
    });

    sqlx::query(
        "UPDATE affiliate_products SET analysis_result=$2,
         analysis_score_breakdown=$3, quality_score=$4::numeric, analyzed_at=now(),
         approval_status='analyzed', updated_at=now()
         WHERE id=$1 AND user_id=$5",
    )
    .bind(product_id)
    .bind(&parsed)
    .bind(&breakdown)
    .bind(quality_score.to_string())
    .bind(user_id)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "affiliate_research",
        "product_analyzed",
        &format!("Produk #{product_id} dianalisis AI (skor kurasi {quality_score}/100)."),
        "info",
        None,
    )
    .await;
    Ok(json!({
        "ok": true,
        "product_id": product_id,
        "status": "analyzed",
        "quality_score": quality_score,
        "analysis_result": parsed,
        "analysis_score_breakdown": breakdown,
        "provider": res["provider_used"],
    }))
}

#[derive(Debug, Default)]
pub struct ResearchInput {
    pub product_category_id: Option<i64>,
    pub category: String,
    pub subcategory: String,
    pub product_name: String,
    pub product_description: String,
    pub product_advantages: String,
    pub price: Option<f64>,
    pub commission_info: String,
    pub product_url: String,
    pub manual_notes: String,
    pub target_audience: String,
    pub content_goal: String,
    pub count: usize,
    pub affiliate_product_id: Option<i64>,
    pub experience_mode: String,
    pub experience_notes: Option<Value>,
    pub preferred_provider: Option<String>,
}

pub async fn research_product_and_ideas(
    pool: &PgPool,
    user_id: i64,
    mut input: ResearchInput,
) -> AppResult<Value> {
    if let Some(pid) = input.affiliate_product_id {
        let row: Option<(String, String, Option<i64>, Option<String>, Option<String>, Option<String>, Option<f64>)> =
            sqlx::query_as(
                "SELECT name, category, product_category_id, subcategory, description, target_audience, price::float8
                 FROM affiliate_products WHERE id=$1 AND (user_id=$2 OR user_id IS NULL) AND deleted_at IS NULL",
            )
            .bind(pid)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
        if let Some((pname, pcat, pcid, psub, pdesc, paud, pprice)) = row {
            if input.product_name.is_empty() { input.product_name = pname; }
            if input.category.is_empty() { input.category = pcat; }
            if input.product_category_id.is_none() { input.product_category_id = pcid; }
            if input.subcategory.is_empty() { input.subcategory = psub.unwrap_or_default(); }
            if input.product_description.is_empty() { input.product_description = pdesc.unwrap_or_default(); }
            if input.target_audience.is_empty() { input.target_audience = paud.unwrap_or_default(); }
            if input.price.is_none() { input.price = pprice; }
        }
    }
    if input.product_category_id.is_none() && !input.category.is_empty() {
        input.product_category_id = product_catalog::resolve(pool, None, Some(&input.category))
            .await
            .unwrap_or(None);
    }
    if input.category.is_empty() {
        input.category = "Other / General".to_string();
    }
    let count = input.count.clamp(1, 8);
    let exp_mode = if input.experience_mode == "first_hand" { "first_hand" } else { "research_based" };
    let guidance = content_generation::category_guidance(&input.category);
    let honesty = content_generation::honesty_rules(exp_mode, input.experience_notes.as_ref());

    let system = format!(
        "Anda adalah Universal AI Affiliate Product Researcher & TikTok Content Strategist untuk pasar TikTok Indonesia.\n\
         {guidance}\n\n{honesty}\n\n\
         ATURAN ANTI-HALUSINASI (WAJIB):\n\
         1. DILARANG mengarang spesifikasi, bahan, harga, komisi, garansi, sertifikasi (BPOM/Halal/SNI), atau hasil pemakaian yang tidak tercantum di input pengguna.\n\
         2. Jika harga, spesifikasi, ukuran, bahan, atau foto tidak diberikan, sebutkan secara jujur pada `unknown_information`.\n\
         3. Jangan menganggap URL produk dapat diakses secara otomatis; analisis HANYA berdasarkan informasi tertulis yang diberikan pengguna.\n\
         4. Kembalikan HANYA JSON valid:\n\
         {{\"analysis\": {{\"product_summary\": string, \"functions_and_uses\": [string], \"target_users\": [string], \
         \"problems_solved\": [string], \"main_advantages\": [string], \"limitations_to_note\": [string], \
         \"unique_selling_point\": string, \"selling_angles\": [string], \"recommended_video_formats\": [string], \
         \"recommended_narration_styles\": [string], \"recommended_ctas\": [string], \"unknown_information\": [string], \
         \"claims_needing_verification\": [string]}}, \
         \"ideas\": [{{\"title\": string, \"hook_concept\": string, \"concept_summary\": string, \
         \"content_format\": string, \"marketing_angle\": string, \"narration_style\": string, \
         \"visual_recommendation\": string, \"estimated_duration_seconds\": number, \"cta_recommendation\": string, \
         \"needs_fact_verification\": boolean}}]}}"
    );

    let facts = json!({
        "nama_produk": if input.product_name.is_empty() { "Tidak spesifik" } else { &input.product_name },
        "kategori": input.category,
        "subkategori": input.subcategory,
        "deskripsi_produk": input.product_description,
        "keunggulan_input": input.product_advantages,
        "harga": input.price.map(|p| format!("Rp{p:.0}")).unwrap_or_else(|| "Tidak tersedia".into()),
        "informasi_komisi": input.commission_info,
        "target_audiens": input.target_audience,
        "tujuan_konten": input.content_goal,
        "url_produk": input.product_url,
        "informasi_tambahan_manual": input.manual_notes,
        "jumlah_ide_diminta": count,
    });

    let messages = vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": format!("Lakukan riset produk dan hasilkan {count} ide konten TikTok yang beragam:\n{facts}")}),
    ];

    let res = ai_core::chat_with_fallback(
        pool,
        &AppConfig::from_env(),
        Some(user_id),
        messages,
        input.preferred_provider,
    )
    .await?;
    let raw = res["text"].as_str().unwrap_or("");
    let decoded = content_generation::parse_ai_json(raw)
        .ok_or_else(|| AppError::Upstream("AI tidak mengembalikan JSON riset yang valid.".into()))?;
    let analysis = decoded.get("analysis").cloned().unwrap_or_else(|| json!({}));
    let raw_ideas = decoded["ideas"].as_array().cloned().unwrap_or_default();
    if raw_ideas.is_empty() {
        return Err(AppError::Upstream("AI tidak mengembalikan daftar ide dalam JSON yang valid.".into()));
    }

    let mut created_ids = Vec::new();
    for item in raw_ideas.into_iter().take(count) {
        let Some(title) = item["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let dur_raw = item["estimated_duration_seconds"].as_i64().unwrap_or(30);
        let dur = match dur_raw {
            d if d <= 22 => 15,
            d if d <= 37 => 30,
            d if d <= 52 => 45,
            d if d <= 75 => 60,
            _ => 90,
        };
        let fmt = item["content_format"]
            .as_str()
            .filter(|f| content_generation::CONTENT_FORMATS.contains(f))
            .unwrap_or("product_review");
        let angle = item["marketing_angle"]
            .as_str()
            .filter(|a| content_generation::MARKETING_ANGLES.contains(a))
            .unwrap_or("problem_solving");
        let needs_verif = item["needs_fact_verification"]
            .as_bool()
            .unwrap_or_else(|| !analysis["claims_needing_verification"].as_array().map(|a| a.is_empty()).unwrap_or(true));

        let meta = json!({
            "source": "research",
            "provider_used": res["provider_used"],
            "model_used": res["model"],
            "fallback_used": res["fallback_used"],
            "narration_style": item["narration_style"].as_str().unwrap_or("edukatif"),
            "product_snapshot": {
                "price": input.price,
                "commission_info": input.commission_info,
                "product_url": input.product_url,
                "product_description": input.product_description,
            },
        });

        let id: i64 = sqlx::query_scalar(
            "INSERT INTO content_ideas (
                user_id, affiliate_product_id, product_name, title, category, product_category_id, subcategory,
                target_audience, content_goal, format_type, content_format, marketing_angle, angle,
                experience_mode, experience_notes, research_analysis, hook_concept, concept_summary,
                visual_recommendation, cta_recommendation, estimated_duration_seconds,
                needs_fact_verification, saved_to_library, status, priority, metadata, created_at, updated_at
             ) VALUES (
                $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,false,'idea',3,$23,now(),now()
             ) RETURNING id",
        )
        .bind(user_id)
        .bind(input.affiliate_product_id)
        .bind(if input.product_name.is_empty() { None } else { Some(input.product_name.chars().take(220).collect::<String>()) })
        .bind(title.chars().take(220).collect::<String>())
        .bind(&input.category)
        .bind(input.product_category_id)
        .bind(if input.subcategory.is_empty() { None } else { Some(input.subcategory.chars().take(120).collect::<String>()) })
        .bind(&input.target_audience)
        .bind(&input.content_goal)
        .bind(fmt)
        .bind(fmt)
        .bind(angle)
        .bind(angle)
        .bind(exp_mode)
        .bind(if exp_mode == "first_hand" { input.experience_notes.clone() } else { None })
        .bind(&analysis)
        .bind(item["hook_concept"].as_str().unwrap_or(""))
        .bind(item["concept_summary"].as_str().unwrap_or(""))
        .bind(item["visual_recommendation"].as_str().unwrap_or(""))
        .bind(item["cta_recommendation"].as_str().unwrap_or("").chars().take(255).collect::<String>())
        .bind(dur)
        .bind(needs_verif)
        .bind(&meta)
        .fetch_one(pool)
        .await?;
        created_ids.push(id);
    }

    activity_logs::log(
        pool,
        Some(user_id),
        "content_research",
        "universal_research_completed",
        &format!("Menghasilkan {} ide konten ({}) via {}.", created_ids.len(), input.category, res["provider_used"].as_str().unwrap_or("AI")),
        "info",
        Some(json!({ "count": created_ids.len(), "category": input.category })),
    )
    .await;

    Ok(json!({
        "ok": true,
        "count": created_ids.len(),
        "idea_ids": created_ids,
        "analysis": analysis,
        "provider_used": res["provider_used"],
    }))
}

pub async fn analytics_summary(pool: &PgPool, user_id: i64) -> AppResult<Value> {
    let row: Option<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT
          (SELECT count(*) FROM publishing_schedules WHERE user_id=$1 AND status='published' AND deleted_at IS NULL),
          (SELECT count(*) FROM video_projects WHERE user_id=$1 AND status='completed' AND deleted_at IS NULL),
          (SELECT count(*) FROM generated_contents WHERE user_id=$1 AND status='approved' AND deleted_at IS NULL),
          (SELECT count(*) FROM affiliate_products WHERE user_id=$1 AND (approval_status='approved' OR verification_status='verified') AND deleted_at IS NULL)",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let (posts, videos, contents, products) = row.unwrap_or((0, 0, 0, 0));
    Ok(json!({
        "ok": true,
        "published_posts": posts,
        "completed_videos": videos,
        "approved_contents": contents,
        "verified_products": products,
        "tiktok_metrics_available": false,
        "note": "Statistik mendalam TikTok Studio & komisi affiliate memerlukan integrasi API resmi yang disetujui; tidak ada angka fiktif.",
    }))
}

pub async fn create_schedule(
    pool: &PgPool,
    user_id: i64,
    video_project_id: i64,
    scheduled_for: &str,
    timezone: &str,
    platform: &str,
) -> AppResult<i64> {
    let key = idempotency_key(user_id, video_project_id, scheduled_for);
    let existing: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM publishing_schedules
         WHERE user_id=$1 AND idempotency_key=$2 AND deleted_at IS NULL LIMIT 1",
    )
    .bind(user_id)
    .bind(&key)
    .fetch_optional(pool)
    .await?;
    if let Some((id,)) = existing {
        return Ok(id);
    }
    let row: (i64,) = sqlx::query_as(
        "INSERT INTO publishing_schedules
         (user_id, video_project_id, platform, scheduled_for, timezone, status,
          idempotency_key, product_tag_status, retry_count, created_at, updated_at)
         VALUES ($1,$2,$3,$4::timestamptz,$5,$6,$7,'pending',0,now(),now())
         RETURNING id",
    )
    .bind(user_id)
    .bind(video_project_id)
    .bind(platform)
    .bind(scheduled_for)
    .bind(timezone)
    .bind("scheduled")
    .bind(&key)
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}

pub async fn list_schedules(pool: &PgPool, user_id: i64) -> AppResult<Vec<Value>> {
    let rows: Vec<(i64, Option<i64>, Option<i64>, String, String, String, String, String, Option<String>, Option<String>, Option<DateTime<Utc>>, Option<String>)> = sqlx::query_as(
        "SELECT id, video_project_id, social_account_id, platform,
                to_char(scheduled_for AT TIME ZONE 'Asia/Jakarta', 'DD Mon YYYY HH24:MI') || ' WIB',
                timezone, status, idempotency_key,
                external_publish_id, external_post_url, published_at, error_message
         FROM publishing_schedules
         WHERE user_id=$1 AND deleted_at IS NULL ORDER BY scheduled_for, id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.0, "video_project_id": r.1, "social_account_id": r.2,
                "platform": r.3, "scheduled_for": r.4, "timezone": r.5,
                "status": r.6, "idempotency_key": r.7,
                "external_publish_id": r.8, "external_post_url": r.9, "published_at": r.10,
                "error_message": r.11,
            })
        })
        .collect())
}

pub async fn run_due_schedules(pool: &PgPool) -> AppResult<i64> {
    let due: Vec<(i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, user_id, social_account_id FROM publishing_schedules
         WHERE status='scheduled' AND scheduled_for <= now() AND deleted_at IS NULL
         ORDER BY scheduled_for, id",
    )
    .fetch_all(pool)
    .await?;
    let mut published = 0i64;
    for (schedule_id, user_id, preferred_account) in due {
        let account: Option<(i64, String, bool)> = sqlx::query_as(
            "SELECT id, status, access_token_encrypted IS NOT NULL AND access_token_encrypted <> ''
             FROM social_accounts
             WHERE user_id=$1 AND platform='tiktok' AND status='connected'
               AND access_token_encrypted IS NOT NULL AND access_token_encrypted <> ''
               AND deleted_at IS NULL
               AND ($2::bigint IS NULL OR id=$2)
             ORDER BY id DESC LIMIT 1",
        )
        .bind(user_id)
        .bind(preferred_account)
        .fetch_optional(pool)
        .await?;
        if let Some((account_id, status, has_token)) = account {
            if can_publish(&status, has_token) {
                sqlx::query(
                    "UPDATE publishing_schedules SET status='published',
                     external_publish_id=NULL, published_at=now(),
                     error_message=NULL, updated_at=now() WHERE id=$1",
                )
                .bind(schedule_id)
                .execute(pool)
                .await?;
                published += 1;
                activity_logs::log(
                    pool,
                    Some(user_id),
                    "integrations",
                    "schedule_marked_published",
                    &format!(
                        "Jadwal {schedule_id} ditandai published via akun TikTok {account_id} (publish eksternal menunggu approval Content Posting API)."
                    ),
                    "info",
                    None,
                )
                .await;
                continue;
            }
        }
        sqlx::query(
            "UPDATE publishing_schedules SET status='waiting_credentials',
             error_message='Akun TikTok terhubung dengan token belum tersedia.',
             updated_at=now() WHERE id=$1",
        )
        .bind(schedule_id)
        .execute(pool)
        .await?;
    }
    Ok(published)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotency_key_stable_and_scoped() {
        let a = idempotency_key(7, 42, "2026-11-25T10:00:00Z");
        assert_eq!(a, idempotency_key(7, 42, "2026-11-25T10:00:00Z"));
        assert_ne!(a, idempotency_key(8, 42, "2026-11-25T10:00:00Z"));
        assert_ne!(a, idempotency_key(7, 43, "2026-11-25T10:00:00Z"));
        assert_ne!(a, idempotency_key(7, 42, "2026-11-25T11:00:00Z"));
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn publish_requires_connected_account_and_token() {
        assert!(can_publish("connected", true));
        assert!(!can_publish("connected", false));
        assert!(!can_publish("disconnected", true));
        assert!(!can_publish("waiting_credentials", true));
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_vector() {
        let key = vec![0x0b; 20];
        let got = hex(&hmac_sha256(&key, b"Hi There"));
        assert_eq!(got, "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7");
    }

    #[test]
    fn analysis_points_are_fifteen_and_unique() {
        assert_eq!(ANALYSIS_POINTS.len(), 15);
        let mut sorted = ANALYSIS_POINTS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 15);
    }
}
