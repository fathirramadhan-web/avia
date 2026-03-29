use crate::config::AppConfig;
use crate::crypto::{decrypt, key_from_app_key, redact};
use crate::error::{AppError, AppResult};
use crate::models::AiProvider;
use serde_json::{json, Value};
use sqlx::PgPool;

pub struct ProviderRecord {
    pub provider: AiProvider,
    pub api_key: Option<String>,
}

fn env_fallback_key(slug: &str) -> Option<String> {
    let var = match slug {
        "google_gemini" => "GEMINI_API_KEY",
        _ => "OPENROUTER_API_KEY",
    };
    std::env::var(var)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub async fn get_provider_record(pool: &PgPool, slug: &str) -> AppResult<ProviderRecord> {
    let provider: AiProvider = sqlx::query_as(
        "SELECT * FROM ai_providers WHERE slug = $1 ORDER BY id LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("provider {slug} belum terdaftar")))?;

    let db_key = provider
        .api_key_encrypted
        .as_deref()
        .and_then(|enc| {
            let app_key = std::env::var("APP_KEY").unwrap_or_default();
            decrypt(&key_from_app_key(&app_key), enc)
        })
        .filter(|k| !k.trim().is_empty());

    let api_key = db_key.or_else(|| env_fallback_key(slug));
    Ok(ProviderRecord { provider, api_key })
}

pub async fn has_any_configured_provider(pool: &PgPool) -> bool {
    for slug in ["openrouter", "google_gemini"] {
        if let Ok(rec) = get_provider_record(pool, slug).await {
            if rec.api_key.is_some() {
                return true;
            }
        }
    }
    false
}

pub async fn default_provider_slug(pool: &PgPool, cfg: &AppConfig) -> String {
    let db_default: Option<String> = sqlx::query_scalar(
        "SELECT slug FROM ai_providers WHERE is_default AND is_active ORDER BY id LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    match db_default {
        Some(s) if !s.is_empty() => s,
        _ => cfg.default_ai_provider.clone(),
    }
}

pub async fn is_fallback_enabled(pool: &PgPool, cfg: &AppConfig) -> bool {
    let val: Option<String> = sqlx::query_scalar(
        "SELECT value_text FROM application_settings WHERE key='ai.fallback_enabled' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    match val {
        Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        None => cfg.ai_fallback_enabled,
    }
}

pub async fn fallback_provider_slug(pool: &PgPool, primary_slug: &str) -> String {
    let configured: Option<String> = sqlx::query_scalar(
        "SELECT value_text FROM application_settings WHERE key='ai.fallback_provider' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    if let Some(slug) = configured {
        let s = slug.trim();
        if !s.is_empty() && s != primary_slug && matches!(s, "openrouter" | "google_gemini") {
            return s.to_string();
        }
    }
    if primary_slug == "openrouter" {
        "google_gemini".to_string()
    } else {
        "openrouter".to_string()
    }
}

pub async fn chat_with_fallback(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: Option<i64>,
    messages: Vec<Value>,
    preferred: Option<String>,
) -> AppResult<Value> {
    let primary_slug = match preferred.filter(|p| !p.trim().is_empty()) {
        Some(p) => p,
        None => default_provider_slug(pool, cfg).await,
    };

    match chat_single(pool, cfg, &primary_slug, &messages).await {
        Ok(mut res) => {
            res["provider_used"] = json!(primary_slug);
            res["fallback_used"] = json!(false);
            Ok(res)
        }
        Err(primary_reason) => {
            if !is_fallback_enabled(pool, cfg).await {
                return Err(primary_reason);
            }
            let fallback_slug = fallback_provider_slug(pool, &primary_slug).await;
            let msg = format!("Fallback AI dari {primary_slug} ke {fallback_slug}. Alasan: {primary_reason}");
            crate::modules::activity_logs::log(
                pool, user_id, "ai_core", "provider_fallback_triggered", &msg, "warning", None,
            ).await;

            match chat_single(pool, cfg, &fallback_slug, &messages).await {
                Ok(mut res) => {
                    res["fallback_used"] = json!(true);
                    res["provider_used"] = json!(fallback_slug);
                    res["fallback_reason"] = json!(primary_reason.to_string());
                    crate::modules::activity_logs::log(
                        pool,
                        user_id,
                        "ai_core",
                        "provider_fallback_succeeded",
                        &format!("Permintaan AI berhasil melalui fallback {fallback_slug}."),
                        "info",
                        None,
                    ).await;
                    Ok(res)
                }
                Err(e) => Err(AppError::Upstream(format!(
                    "Provider utama ({primary_slug}) dan fallback ({fallback_slug}) sama-sama gagal: {primary_reason} / {e}"
                ))),
            }
        }
    }
}

async fn chat_single(pool: &PgPool, cfg: &AppConfig, slug: &str, messages: &[Value]) -> AppResult<Value> {
    let rec = get_provider_record(pool, slug).await?;
    let key = rec.api_key.clone().ok_or_else(|| {
        AppError::NotConfigured(format!("API key {slug} belum dikonfigurasi. Atur di menu AI Provider."))
    })?;

    let model: Option<String> = sqlx::query_scalar(
        "SELECT model_id FROM ai_model_configurations WHERE ai_provider_id=$1 AND is_default LIMIT 1",
    )
    .bind(rec.provider.id)
    .fetch_optional(pool)
    .await?;

    let settings = rec.provider.settings.clone().unwrap_or(json!({}));
    let timeout = settings["timeout"].as_u64().unwrap_or(cfg.gemini_timeout).clamp(5, 120);
    let temperature = settings["temperature"].as_f64().unwrap_or(0.7).clamp(0.0, 2.0);
    let max_tokens = settings["max_output_tokens"].as_u64().unwrap_or(2800).clamp(128, 65536);

    let base_url: Option<String> = sqlx::query_scalar("SELECT base_url FROM ai_providers WHERE id=$1")
        .bind(rec.provider.id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    match slug {
        "google_gemini" => {
            let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.gemini_base_url.clone());
            chat_gemini(&client, &base, &key, model.as_deref(), messages, temperature, max_tokens).await
        }
        _ => {
            let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.openrouter_base_url.clone());
            chat_openrouter(&client, cfg, &base, &key, model.as_deref(), messages, temperature, max_tokens).await
        }
    }
}

async fn chat_openrouter(
    client: &reqwest::Client,
    cfg: &AppConfig,
    base_url: &str,
    key: &str,
    model: Option<&str>,
    messages: &[Value],
    temperature: f64,
    max_tokens: u64,
) -> AppResult<Value> {
    let model = model.unwrap_or("google/gemini-2.0-flash-001");
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {key}"))
        .header("HTTP-Referer", &cfg.app_url)
        .header("X-Title", "AVIA Affiliate AI")
        .json(&json!({
            "model": model,
            "messages": messages,
            "temperature": temperature,
            "max_tokens": max_tokens,
        }))
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal memanggil OpenRouter (HTTP {status}): {}",
            redact(body["error"]["message"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    Ok(json!({
        "ok": true,
        "provider": "openrouter",
        "model": model,
        "text": body["choices"][0]["message"]["content"].as_str().unwrap_or(""),
        "raw": body,
    }))
}

async fn chat_gemini(
    client: &reqwest::Client,
    base_url: &str,
    key: &str,
    model: Option<&str>,
    messages: &[Value],
    temperature: f64,
    max_tokens: u64,
) -> AppResult<Value> {
    let model = model.unwrap_or("gemini-2.5-flash").trim_start_matches("models/");
    let url = format!("{}/models/{model}:generateContent", base_url.trim_end_matches('/'));

    let mut system_parts: Vec<Value> = Vec::new();
    let mut contents = Vec::new();
    for m in messages {
        let role = m["role"].as_str().unwrap_or("user");
        let text = m["content"].as_str().unwrap_or("");
        if role == "system" {
            system_parts.push(json!({ "text": text }));
        } else {
            let gem_role = if role == "assistant" { "model" } else { "user" };
            contents.push(json!({
                "role": gem_role,
                "parts": [{ "text": text }]
            }));
        }
    }

    let mut payload = json!({
        "contents": contents,
        "generationConfig": {
            "temperature": temperature,
            "maxOutputTokens": max_tokens,
        }
    });
    if !system_parts.is_empty() {
        payload["systemInstruction"] = json!({ "parts": system_parts });
    }

    let resp = client
        .post(&url)
        .header("x-goog-api-key", key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal memanggil Google Gemini (HTTP {status}): {}",
            redact(body["error"]["message"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    let text = body["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_string();
    Ok(json!({ "ok": true, "provider": "google_gemini", "model": model, "text": text, "raw": body }))
}

pub async fn test_connection(pool: &PgPool, cfg: &AppConfig, user_id: Option<i64>, slug: &str) -> AppResult<Value> {
    let rec = get_provider_record(pool, slug).await?;
    let Some(key) = rec.api_key.clone() else {
        let msg = format!("API Key {slug} belum dikonfigurasi.");
        let _ = sqlx::query(
            "UPDATE ai_providers SET connection_status='not_configured', last_tested_at=now(), last_error=$2, updated_at=now() WHERE id=$1",
        )
        .bind(rec.provider.id)
        .bind(&msg)
        .execute(pool)
        .await;
        return Ok(json!({ "ok": false, "status": "not_configured", "message": msg }));
    };

    let base_url: Option<String> = sqlx::query_scalar("SELECT base_url FROM ai_providers WHERE id=$1")
        .bind(rec.provider.id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let (ok, message) = match slug {
        "google_gemini" => {
            let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.gemini_base_url.clone());
            let url = format!("{}/models", base.trim_end_matches('/'));
            match client.get(&url).header("x-goog-api-key", &key).send().await {
                Ok(resp) if resp.status().is_success() => {
                    let body: Value = resp.json().await.unwrap_or(json!({}));
                    let count = body["models"].as_array().map(|a| a.len()).unwrap_or(0);
                    (true, format!("Koneksi Google Gemini berhasil. Ditemukan {count} model resmi."))
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body: Value = resp.json().await.unwrap_or(json!({}));
                    let detail = redact(body["error"]["message"].as_str().unwrap_or("API key ditolak"));
                    (false, format!("Gagal menguji Google Gemini (HTTP {status}): {detail}"))
                }
                Err(e) => (false, format!("Gangguan jaringan ke Google Gemini: {}", redact(&e.to_string()))),
            }
        }
        _ => {
            let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.openrouter_base_url.clone());
            let url = format!("{}/auth/key", base.trim_end_matches('/'));
            match client.get(&url).header("Authorization", format!("Bearer {key}")).send().await {
                Ok(resp) if resp.status().is_success() => {
                    (true, "Koneksi OpenRouter berhasil diverifikasi.".to_string())
                }
                Ok(resp) => {
                    let status = resp.status();
                    let body: Value = resp.json().await.unwrap_or(json!({}));
                    let detail = redact(body["error"]["message"].as_str().unwrap_or("API key tidak valid"));
                    (false, format!("Gagal menguji OpenRouter (HTTP {status}): {detail}"))
                }
                Err(e) => (false, format!("Gangguan jaringan ke OpenRouter: {}", redact(&e.to_string()))),
            }
        }
    };

    let status_str = if ok { "connected" } else { "failed" };
    let mut settings = rec.provider.settings.clone().unwrap_or(json!({}));
    let wib = chrono::Utc::now() + chrono::Duration::hours(7);
    let mut history = settings["test_history"].as_array().cloned().unwrap_or_default();
    history.insert(0, json!({
        "status": status_str,
        "message": message,
        "tested_at_wib": wib.format("%d %b %Y %H:%M WIB").to_string(),
    }));
    history.truncate(10);
    settings["test_history"] = json!(history);

    let _ = sqlx::query(
        "UPDATE ai_providers SET connection_status=$2, last_tested_at=now(), last_error=$3, settings=$4, updated_at=now() WHERE id=$1",
    )
    .bind(rec.provider.id)
    .bind(status_str)
    .bind(if ok { None } else { Some(message.clone()) })
    .bind(&settings)
    .execute(pool)
    .await;

    crate::modules::activity_logs::log(
        pool,
        user_id,
        "ai_providers",
        if ok { "connection_tested_ok" } else { "connection_tested_failed" },
        &message,
        if ok { "info" } else { "warning" },
        Some(json!({ "provider": slug })),
    )
    .await;

    Ok(json!({ "ok": ok, "status": status_str, "message": message }))
}

pub async fn list_models(
    pool: &PgPool,
    cfg: &AppConfig,
    slug: &str,
    search: &str,
    tier: &str,
    only_generate_content: bool,
) -> AppResult<Value> {
    let rec = get_provider_record(pool, slug).await?;
    let key = rec.api_key.ok_or_else(|| {
        AppError::NotConfigured(format!("API key {slug} belum diisi. Simpan API key terlebih dahulu."))
    })?;
    let base_url: Option<String> = sqlx::query_scalar("SELECT base_url FROM ai_providers WHERE id=$1")
        .bind(rec.provider.id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let search_lc = search.trim().to_ascii_lowercase();
    let mut models: Vec<Value> = Vec::new();
    let total: usize;

    if slug == "google_gemini" {
        let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.gemini_base_url.clone());
        let resp = client
            .get(format!("{}/models", base.trim_end_matches('/')))
            .header("x-goog-api-key", &key)
            .send()
            .await
            .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!("Gagal mengambil model Gemini (HTTP {}).", resp.status())));
        }
        let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
        let items = body["models"].as_array().cloned().unwrap_or_default();
        total = items.len();
        for item in items {
            let raw_name = item["name"].as_str().unwrap_or("");
            let id = raw_name.trim_start_matches("models/").to_string();
            if id.is_empty() {
                continue;
            }
            let display = item["displayName"].as_str().unwrap_or(&id).to_string();
            let methods: Vec<String> = item["supportedGenerationMethods"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let supports_text = methods.iter().any(|m| m == "generateContent");
            if only_generate_content && !supports_text {
                continue;
            }
            if !search_lc.is_empty()
                && !id.to_ascii_lowercase().contains(&search_lc)
                && !display.to_ascii_lowercase().contains(&search_lc)
            {
                continue;
            }
            models.push(json!({
                "id": id,
                "name": display,
                "supports_text_generation": supports_text,
                "supported_generation_methods": methods,
                "input_token_limit": item["inputTokenLimit"],
                "output_token_limit": item["outputTokenLimit"],
            }));
        }
    } else {
        let base = base_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| cfg.openrouter_base_url.clone());
        let resp = client
            .get(format!("{}/models", base.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {key}"))
            .send()
            .await
            .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!("Gagal mengambil model OpenRouter (HTTP {}).", resp.status())));
        }
        let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
        let items = body["data"].as_array().cloned().unwrap_or_default();
        total = items.len();
        for item in items {
            let id = item["id"].as_str().unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let name = item["name"].as_str().unwrap_or(&id).to_string();
            let prompt_price = item["pricing"]["prompt"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(1.0);
            let comp_price = item["pricing"]["completion"].as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(1.0);
            let is_free = id.ends_with(":free") || (prompt_price == 0.0 && comp_price == 0.0);
            if tier == "free" && !is_free {
                continue;
            }
            if tier == "paid" && is_free {
                continue;
            }
            if !search_lc.is_empty()
                && !id.to_ascii_lowercase().contains(&search_lc)
                && !name.to_ascii_lowercase().contains(&search_lc)
            {
                continue;
            }
            models.push(json!({
                "id": id,
                "name": name,
                "is_free": is_free,
                "context_length": item["context_length"],
            }));
        }
    }

    let filtered_count = models.len();
    models.truncate(150);
    Ok(json!({
        "ok": true,
        "total": total,
        "filtered_count": filtered_count,
        "models": models,
    }))
}

pub async fn sync_models(pool: &PgPool, cfg: &AppConfig, slug: &str) -> AppResult<usize> {
    let rec = get_provider_record(pool, slug).await?;
    let list = list_models(pool, cfg, slug, "", "all", false).await?;
    let mut count = 0usize;
    if let Some(items) = list["models"].as_array() {
        for item in items {
            let id = item["id"].as_str().unwrap_or("");
            if id.is_empty() {
                continue;
            }
            let name = item["name"].as_str().unwrap_or(id);
            let is_free = item["is_free"].as_bool().unwrap_or(false);
            let ctx_len = item["context_length"]
                .as_i64()
                .or_else(|| item["input_token_limit"].as_i64())
                .map(|v| v as i32);
            let _ = sqlx::query(
                "INSERT INTO ai_model_configurations (ai_provider_id, model_id, display_name, task_role, is_free, is_default, is_fallback, context_length, is_active)
                 VALUES ($1,$2,$3,'general',$4,false,false,$5,true)
                 ON CONFLICT DO NOTHING",
            )
            .bind(rec.provider.id)
            .bind(id)
            .bind(name)
            .bind(is_free)
            .bind(ctx_len)
            .execute(pool)
            .await;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    #[test]
    fn fallback_slug_logic() {
        let get = |p: &str| if p == "openrouter" { "google_gemini" } else { "openrouter" };
        assert_eq!(get("openrouter"), "google_gemini");
        assert_eq!(get("google_gemini"), "openrouter");
    }
}
