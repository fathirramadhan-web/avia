use crate::config::AppConfig;
use crate::crypto::{decrypt, encrypt, key_from_app_key, redact};
use crate::error::{AppError, AppResult};
use crate::modules::{activity_logs, ai_core, content_generation, content_studio, video};
use base64::Engine;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::path::Path;
use uuid::Uuid;

pub const SUPPORTED_TTS_MODELS: &[(&str, &str, &str)] = &[
    (
        "gemini-2.5-flash-preview-tts",
        "Gemini 2.5 Flash Preview TTS",
        "Model TTS cepat & hemat untuk narasi konten harian.",
    ),
    (
        "gemini-2.5-pro-preview-tts",
        "Gemini 2.5 Pro Preview TTS",
        "Model TTS ekspresif tingkat lanjut untuk kontrol intonasi mendalam.",
    ),
    (
        "gemini-2.5-flash-tts",
        "Gemini 2.5 Flash TTS",
        "Model TTS Flash stabil.",
    ),
    (
        "gemini-2.5-pro-tts",
        "Gemini 2.5 Pro TTS",
        "Model TTS Pro stabil.",
    ),
];

pub const OFFICIAL_PREBUILT_VOICES: &[(&str, &str, &str)] = &[
    ("Kore", "Firm (Tegas & jernih)", "Edukasi & review objektif"),
    ("Charon", "Informative (Informatif & tenang)", "Tutorial & explainer"),
    ("Aoede", "Breezy (Santai & natural)", "Storytelling & demo produk"),
    ("Zephyr", "Bright (Cerah & ramah)", "Hook & edukasi pemula"),
    ("Puck", "Upbeat (Ceria & energik)", "Highlight produk & CTA"),
    ("Sulafat", "Warm (Hangat & bersahabat)", "Tips harian & interaksi"),
    ("Leda", "Youthful (Segar & ringan)", "Video singkat 15-30 detik"),
    ("Fenrir", "Excitable (Dinamis & antusias)", "Unboxing & deal"),
    ("Orus", "Firm (Mantap & jelas)", "Penekanan manfaat & kesimpulan"),
    ("Autonoe", "Balanced (Seimbang)", "Narasi umum"),
    ("Enceladus", "Breathy (Lembut)", "Storytelling tenang"),
    ("Iapetus", "Clear (Jelas)", "Penjelasan spesifikasi"),
    ("Umbra", "Deep (Berat & tenang)", "Ulasan mendalam"),
    ("Callirrhoe", "Easy-going (Santai)", "Konten lifestyle"),
];

pub fn is_supported_model(model: &str) -> bool {
    let norm = model.trim().trim_start_matches("models/");
    SUPPORTED_TTS_MODELS.iter().any(|(id, _, _)| *id == norm)
}

pub fn is_supported_voice(voice: &str) -> bool {
    OFFICIAL_PREBUILT_VOICES.iter().any(|(name, _, _)| *name == voice)
}

pub async fn default_tts_provider(pool: &PgPool, cfg: &AppConfig) -> String {
    let saved: Option<String> = sqlx::query_scalar(
        "SELECT value_text FROM application_settings WHERE key='tts.default_provider' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    match saved.as_deref().map(str::trim) {
        Some("google_cloud_tts") => "google_cloud_tts".to_string(),
        Some("google_gemini_tts") => "google_gemini_tts".to_string(),
        _ => cfg.tts_default_provider.clone(),
    }
}

pub async fn ensure_voice_profile(pool: &PgPool, slug: &str, cfg: &AppConfig) -> AppResult<Value> {
    let existing: Option<(Value,)> = sqlx::query_as(
        "SELECT to_jsonb(v.*) FROM voice_profiles v WHERE v.provider_slug=$1 AND v.is_default=true ORDER BY id LIMIT 1",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await?;
    if let Some((v,)) = existing {
        return Ok(v);
    }
    let (name, lang, voice, meta) = if slug == "google_cloud_tts" {
        (
            "Google Cloud TTS — Bahasa Indonesia",
            cfg.google_tts_language_code.as_str(),
            if cfg.google_tts_voice_name.is_empty() { None } else { Some(cfg.google_tts_voice_name.as_str()) },
            json!({ "endpoint": cfg.google_tts_endpoint }),
        )
    } else {
        (
            "Google Gemini TTS — Bahasa Indonesia",
            "id-ID",
            Some(cfg.gemini_tts_voice.as_str()),
            json!({
                "model_id": cfg.gemini_tts_model,
                "pace_preset": "normal",
                "style_instruction": "Ucapkan secara natural, ramah, jelas, dan bertempo sedang dalam Bahasa Indonesia.",
            }),
        )
    };
    let row: (Value,) = sqlx::query_as(
        "INSERT INTO voice_profiles (provider_slug, name, language_code, voice_id, speaking_rate, pitch, volume_gain_db, is_default, is_active, connection_status, metadata, created_at, updated_at)
         VALUES ($1,$2,$3,$4,1.0,0.0,0.0,true,true,'not_configured',$5,now(),now())
         RETURNING to_jsonb(voice_profiles.*)",
    )
    .bind(slug)
    .bind(name)
    .bind(lang)
    .bind(voice)
    .bind(&meta)
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}

async fn resolve_google_cloud_key(pool: &PgPool, cfg: &AppConfig) -> Option<String> {
    let enc: Option<Option<String>> = sqlx::query_scalar(
        "SELECT credentials_encrypted FROM voice_profiles WHERE provider_slug='google_cloud_tts' AND is_default=true LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    let db_key = enc.flatten().and_then(|c| {
        let app_key = std::env::var("APP_KEY").unwrap_or_default();
        decrypt(&key_from_app_key(&app_key), &c)
    });

    db_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| {
            let k = cfg.google_tts_api_key.trim();
            if k.is_empty() { None } else { Some(k.to_string()) }
        })
}

pub async fn get_tts_settings_view(pool: &PgPool, cfg: &AppConfig) -> AppResult<Value> {
    let default_slug = default_tts_provider(pool, cfg).await;
    let gem = ensure_voice_profile(pool, "google_gemini_tts", cfg).await?;
    let gc = ensure_voice_profile(pool, "google_cloud_tts", cfg).await?;

    let gem_rec = ai_core::get_provider_record(pool, "google_gemini").await.ok();
    let gem_has_key = gem_rec.as_ref().and_then(|r| r.api_key.as_ref()).is_some();
    let gem_masked = gem_rec
        .as_ref()
        .and_then(|r| r.api_key.as_ref())
        .map(|k| format!("{}****", k.chars().take(4).collect::<String>()));

    let gc_key = resolve_google_cloud_key(pool, cfg).await;
    let gc_has_key = gc_key.is_some();
    let gc_masked = gc_key.map(|k| format!("{}****", k.chars().take(4).collect::<String>()));

    Ok(json!({
        "default_provider": default_slug,
        "gemini": {
            "profile": gem,
            "has_key": gem_has_key,
            "masked_key": gem_masked,
            "model": gem["metadata"]["model_id"].as_str().unwrap_or(&cfg.gemini_tts_model),
            "voice": gem["voice_id"].as_str().unwrap_or(&cfg.gemini_tts_voice),
            "pace_preset": gem["metadata"]["pace_preset"].as_str().unwrap_or("normal"),
            "style_instruction": gem["metadata"]["style_instruction"].as_str().unwrap_or(""),
        },
        "google_cloud": {
            "profile": gc,
            "has_key": gc_has_key,
            "masked_key": gc_masked,
            "voice": gc["voice_id"].as_str().unwrap_or(""),
            "language_code": gc["language_code"].as_str().unwrap_or("id-ID"),
            "speaking_rate": gc["speaking_rate"],
            "pitch": gc["pitch"],
            "volume_gain_db": gc["volume_gain_db"],
        }
    }))
}

pub async fn test_connection_gemini(pool: &PgPool, cfg: &AppConfig, user_id: Option<i64>) -> AppResult<Value> {
    let _ = ensure_voice_profile(pool, "google_gemini_tts", cfg).await;
    let rec = ai_core::get_provider_record(pool, "google_gemini").await?;
    let Some(key) = rec.api_key else {
        let msg = "API Key Google Gemini belum tersedia. Hubungkan Gemini API Key di menu AI Provider.";
        let _ = sqlx::query(
            "UPDATE voice_profiles SET connection_status='not_configured', last_tested_at=now(), last_error=$1, updated_at=now() WHERE provider_slug='google_gemini_tts'",
        )
        .bind(msg)
        .execute(pool)
        .await;
        return Ok(json!({ "ok": false, "status": "not_configured", "message": msg }));
    };

    let list = ai_core::list_models(pool, cfg, "google_gemini", "", "all", false).await;
    match list {
        Ok(v) => {
            let api_ids: Vec<&str> = v["models"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|m| m["id"].as_str()).collect())
                .unwrap_or_default();
            let available: Vec<&str> = SUPPORTED_TTS_MODELS
                .iter()
                .map(|(id, _, _)| *id)
                .filter(|id| api_ids.contains(id))
                .collect();
            let _ = key;
            let (ok, status_str, msg) = if available.is_empty() {
                (
                    false,
                    "failed",
                    "Koneksi Gemini API berhasil, tetapi belum ditemukan model TTS resmi (gemini-2.5-flash-preview-tts / pro) pada akun ini.".to_string(),
                )
            } else {
                (
                    true,
                    "connected",
                    format!("Koneksi Google Gemini TTS berhasil. Model TTS tersedia: {}.", available.join(", ")),
                )
            };
            let _ = sqlx::query(
                "UPDATE voice_profiles SET connection_status=$1, last_tested_at=now(), last_error=$2, updated_at=now() WHERE provider_slug='google_gemini_tts'",
            )
            .bind(status_str)
            .bind(if ok { None } else { Some(msg.clone()) })
            .execute(pool)
            .await;
            activity_logs::log(pool, user_id, "tts", "gemini_tts_tested", &msg, if ok { "info" } else { "warning" }, None).await;
            Ok(json!({ "ok": ok, "status": status_str, "message": msg, "available_models": available }))
        }
        Err(e) => {
            let msg = format!("Gagal memverifikasi akses Gemini Developer API untuk TTS: {e}");
            let _ = sqlx::query(
                "UPDATE voice_profiles SET connection_status='failed', last_tested_at=now(), last_error=$1, updated_at=now() WHERE provider_slug='google_gemini_tts'",
            )
            .bind(&msg)
            .execute(pool)
            .await;
            Ok(json!({ "ok": false, "status": "failed", "message": msg }))
        }
    }
}

pub async fn list_google_cloud_voices(pool: &PgPool, cfg: &AppConfig, language_code: &str) -> AppResult<Value> {
    let Some(key) = resolve_google_cloud_key(pool, cfg).await else {
        return Ok(json!({
            "ok": false,
            "voices": [],
            "message": "Kredensial Google Cloud TTS belum diisi.",
        }));
    };
    let url = format!("{}/voices", cfg.google_tts_endpoint.trim_end_matches('/'));
    let resp = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .get(&url)
        .query(&[("languageCode", language_code), ("key", key.as_str())])
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        let detail = redact(body["error"]["message"].as_str().unwrap_or("tidak diketahui"));
        return Ok(json!({
            "ok": false,
            "voices": [],
            "message": format!("Gagal mengambil daftar suara Google Cloud TTS (HTTP {status}): {detail}"),
        }));
    }
    let voices: Vec<Value> = body["voices"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|v| {
            json!({
                "name": v["name"].as_str().unwrap_or(""),
                "gender": v["ssmlGender"].as_str().unwrap_or("NEUTRAL"),
                "language_codes": v["languageCodes"],
                "natural_sample_rate_hertz": v["naturalSampleRateHertz"].as_i64().unwrap_or(24000),
            })
        })
        .collect();
    Ok(json!({ "ok": true, "voices": voices }))
}

pub async fn test_connection_google_cloud(pool: &PgPool, cfg: &AppConfig, user_id: Option<i64>) -> AppResult<Value> {
    let _ = ensure_voice_profile(pool, "google_cloud_tts", cfg).await;
    if resolve_google_cloud_key(pool, cfg).await.is_none() {
        let msg = "Kredensial Google Cloud Text-to-Speech belum dikonfigurasi.";
        let _ = sqlx::query(
            "UPDATE voice_profiles SET connection_status='not_configured', last_tested_at=now(), last_error=$1, updated_at=now() WHERE provider_slug='google_cloud_tts'",
        )
        .bind(msg)
        .execute(pool)
        .await;
        return Ok(json!({ "ok": false, "status": "not_configured", "message": msg }));
    }

    let res = list_google_cloud_voices(pool, cfg, &cfg.google_tts_language_code).await?;
    let ok = res["ok"].as_bool().unwrap_or(false);
    let count = res["voices"].as_array().map(|a| a.len()).unwrap_or(0);
    let msg = if ok {
        format!("Koneksi Google Cloud TTS berhasil. Ditemukan {count} suara Bahasa Indonesia ({}).", cfg.google_tts_language_code)
    } else {
        res["message"].as_str().unwrap_or("Koneksi Google Cloud TTS gagal.").to_string()
    };
    let status_str = if ok { "connected" } else { "failed" };
    let _ = sqlx::query(
        "UPDATE voice_profiles SET connection_status=$1, last_tested_at=now(), last_error=$2, updated_at=now() WHERE provider_slug='google_cloud_tts'",
    )
    .bind(status_str)
    .bind(if ok { None } else { Some(msg.clone()) })
    .execute(pool)
    .await;
    activity_logs::log(pool, user_id, "tts", "google_cloud_tts_tested", &msg, if ok { "info" } else { "warning" }, None).await;
    Ok(json!({ "ok": ok, "status": status_str, "message": msg, "voices_count": count }))
}

pub async fn save_google_cloud_settings(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: i64,
    api_key: Option<&str>,
    clear_credential: bool,
    language_code: &str,
    voice_id: Option<&str>,
    gender: Option<&str>,
    speaking_rate: f64,
    pitch: f64,
    volume_gain_db: f64,
) -> AppResult<()> {
    let _ = ensure_voice_profile(pool, "google_cloud_tts", cfg).await?;
    let mut enc_update: Option<Option<String>> = None;
    let mut conn_status: Option<&str> = None;
    if clear_credential {
        enc_update = Some(None);
        conn_status = Some("not_configured");
    } else if let Some(k) = api_key.map(str::trim).filter(|s| !s.is_empty()) {
        let app_key = std::env::var("APP_KEY").unwrap_or_default();
        let enc = encrypt(&key_from_app_key(&app_key), k);
        enc_update = Some(Some(enc));
        conn_status = Some("configured_untested");
    }

    sqlx::query(
        "UPDATE voice_profiles SET language_code=$1, voice_id=COALESCE($2, voice_id), gender=COALESCE($3, gender),
         speaking_rate=$4::numeric, pitch=$5::numeric, volume_gain_db=$6::numeric, updated_at=now()
         WHERE provider_slug='google_cloud_tts' AND is_default=true",
    )
    .bind(language_code)
    .bind(voice_id.map(str::trim).filter(|s| !s.is_empty()))
    .bind(gender.map(str::trim).filter(|s| !s.is_empty()))
    .bind(speaking_rate.clamp(0.25, 4.0).to_string())
    .bind(pitch.clamp(-20.0, 20.0).to_string())
    .bind(volume_gain_db.clamp(-96.0, 16.0).to_string())
    .execute(pool)
    .await?;

    if let Some(new_enc) = enc_update {
        sqlx::query(
            "UPDATE voice_profiles SET credentials_encrypted=$1, connection_status=$2, last_error=NULL, updated_at=now()
             WHERE provider_slug='google_cloud_tts' AND is_default=true",
        )
        .bind(new_enc)
        .bind(conn_status.unwrap_or("not_configured"))
        .execute(pool)
        .await?;
    }

    activity_logs::log(pool, Some(user_id), "tts", "update_google_cloud_tts", "Pengaturan Google Cloud TTS diperbarui.", "info", None).await;
    Ok(())
}

pub async fn save_gemini_tts_settings(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: i64,
    model_id: &str,
    voice_id: &str,
    pace_preset: &str,
    style_instruction: &str,
) -> AppResult<()> {
    if !is_supported_model(model_id) {
        return Err(AppError::Message(format!("Model '{model_id}' tidak mendukung Gemini TTS resmi.")));
    }
    if !is_supported_voice(voice_id) {
        return Err(AppError::Message(format!("Voice '{voice_id}' tidak tersedia di Gemini TTS resmi.")));
    }
    let _ = ensure_voice_profile(pool, "google_gemini_tts", cfg).await?;
    let meta = json!({
        "model_id": model_id,
        "pace_preset": match pace_preset { "slow" | "fast" => pace_preset, _ => "normal" },
        "style_instruction": style_instruction.trim(),
    });
    sqlx::query(
        "UPDATE voice_profiles SET language_code='id-ID', voice_id=$1, metadata=$2, updated_at=now()
         WHERE provider_slug='google_gemini_tts' AND is_default=true",
    )
    .bind(voice_id)
    .bind(&meta)
    .execute(pool)
    .await?;
    activity_logs::log(pool, Some(user_id), "tts", "update_gemini_tts", &format!("Pengaturan Google Gemini TTS diperbarui ({model_id}, voice {voice_id})."), "info", None).await;
    Ok(())
}

pub async fn synthesize(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: Option<i64>,
    text: &str,
    voice: Option<&str>,
    model: Option<&str>,
) -> AppResult<Value> {
    synthesize_with_options(pool, cfg, user_id, text, None, voice, model, None, None, "tts/previews").await
}

#[allow(clippy::too_many_arguments)]
pub async fn synthesize_with_options(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: Option<i64>,
    text: &str,
    provider_override: Option<&str>,
    voice_override: Option<&str>,
    model_override: Option<&str>,
    pace_override: Option<&str>,
    style_override: Option<&str>,
    storage_subdir: &str,
) -> AppResult<Value> {
    let text = text.trim();
    if text.is_empty() {
        return Err(AppError::Message("Teks narasi tidak boleh kosong.".into()));
    }
    if text.chars().count() > 3500 {
        return Err(AppError::Message(
            "Teks terlalu panjang (maksimal 3500 karakter per permintaan TTS).".into(),
        ));
    }

    let provider = match provider_override.map(str::trim).filter(|s| !s.is_empty()) {
        Some("google_cloud_tts") => "google_cloud_tts".to_string(),
        Some("google_gemini_tts") => "google_gemini_tts".to_string(),
        _ => default_tts_provider(pool, cfg).await,
    };

    if provider == "google_cloud_tts" {
        return synthesize_google_cloud(pool, cfg, user_id, text, voice_override, storage_subdir).await;
    }

    synthesize_gemini(
        pool,
        cfg,
        user_id,
        text,
        voice_override,
        model_override,
        pace_override,
        style_override,
        storage_subdir,
    )
    .await
}

async fn synthesize_google_cloud(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: Option<i64>,
    text: &str,
    voice_override: Option<&str>,
    storage_subdir: &str,
) -> AppResult<Value> {
    let key = resolve_google_cloud_key(pool, cfg).await.ok_or_else(|| {
        AppError::NotConfigured("Kredensial Google Cloud TTS belum dikonfigurasi di menu Pengaturan TTS.".into())
    })?;
    let profile = ensure_voice_profile(pool, "google_cloud_tts", cfg).await?;
    let lang = profile["language_code"].as_str().unwrap_or("id-ID");
    let voice_name = voice_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| profile["voice_id"].as_str().filter(|s| !s.is_empty()))
        .unwrap_or("");
    let rate = profile["speaking_rate"].as_str().and_then(|s| s.parse::<f64>().ok())
        .or_else(|| profile["speaking_rate"].as_f64()).unwrap_or(1.0).clamp(0.25, 4.0);
    let pitch = profile["pitch"].as_str().and_then(|s| s.parse::<f64>().ok())
        .or_else(|| profile["pitch"].as_f64()).unwrap_or(0.0).clamp(-20.0, 20.0);
    let gain = profile["volume_gain_db"].as_str().and_then(|s| s.parse::<f64>().ok())
        .or_else(|| profile["volume_gain_db"].as_f64()).unwrap_or(0.0).clamp(-96.0, 16.0);

    let mut voice_payload = json!({ "languageCode": lang });
    if !voice_name.is_empty() {
        voice_payload["name"] = json!(voice_name);
    }

    let url = format!("{}/text:synthesize", cfg.google_tts_endpoint.trim_end_matches('/'));
    let resp = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .post(&url)
        .query(&[("key", key.as_str())])
        .json(&json!({
            "input": { "text": text },
            "voice": voice_payload,
            "audioConfig": {
                "audioEncoding": "MP3",
                "speakingRate": rate,
                "pitch": pitch,
                "volumeGainDb": gain,
            }
        }))
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal Google Cloud TTS (HTTP {status}): {}",
            redact(body["error"]["message"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    let audio_b64 = body["audioContent"].as_str().unwrap_or("");
    if audio_b64.is_empty() {
        return Err(AppError::Upstream("Google Cloud TTS tidak mengembalikan audioContent.".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_b64)
        .map_err(|_| AppError::Upstream("Base64 audio Google Cloud TTS tidak valid.".into()))?;
    let rel = format!("{}/gcloud-{}.mp3", storage_subdir.trim_matches('/'), Uuid::new_v4());
    let abs = crate::services::storage_path(&rel);
    tokio::fs::write(&abs, &bytes)
        .await
        .map_err(|e| AppError::Upstream(format!("Gagal menyimpan file audio: {e}")))?;
    let duration_sec = probe_audio_duration(cfg, &abs).await.unwrap_or_else(|| estimate_duration_seconds(text));

    activity_logs::log(
        pool,
        user_id,
        "tts",
        "google_cloud_tts_synthesized",
        &format!("Voiceover Google Cloud TTS berhasil ({duration_sec:.1}s)."),
        "info",
        None,
    )
    .await;

    Ok(json!({
        "ok": true,
        "provider": "google_cloud_tts",
        "model": "google_cloud_tts",
        "voice": voice_name,
        "mime_type": "audio/mpeg",
        "audio_base64": audio_b64,
        "file_path": rel,
        "duration_seconds": duration_sec,
        "sample_rate": 24000,
    }))
}

#[allow(clippy::too_many_arguments)]
async fn synthesize_gemini(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: Option<i64>,
    text: &str,
    voice_override: Option<&str>,
    model_override: Option<&str>,
    pace_override: Option<&str>,
    style_override: Option<&str>,
    storage_subdir: &str,
) -> AppResult<Value> {
    let profile = ensure_voice_profile(pool, "google_gemini_tts", cfg).await.unwrap_or(json!({}));
    let model = model_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| profile["metadata"]["model_id"].as_str().filter(|s| !s.is_empty()))
        .unwrap_or(&cfg.gemini_tts_model)
        .trim_start_matches("models/");
    let voice = voice_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| profile["voice_id"].as_str().filter(|s| !s.is_empty()))
        .unwrap_or(&cfg.gemini_tts_voice);

    if !is_supported_model(model) {
        return Err(AppError::Message(format!(
            "Model '{model}' tidak mendukung Gemini TTS (hanya model khusus TTS resmi yang diizinkan)."
        )));
    }
    if !is_supported_voice(voice) {
        return Err(AppError::Message(format!(
            "Voice '{voice}' tidak termasuk dalam daftar prebuilt voice resmi Gemini TTS."
        )));
    }

    let rec = ai_core::get_provider_record(pool, "google_gemini").await?;
    let key = rec.api_key.ok_or_else(|| {
        AppError::NotConfigured("API Key Google Gemini belum tersedia. Konfigurasi di menu AI Provider.".into())
    })?;

    let pace = pace_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| profile["metadata"]["pace_preset"].as_str())
        .unwrap_or("normal");
    let pace_cue = match pace {
        "slow" => "dengan tempo agak pelan dan tenang",
        "fast" => "dengan tempo sedikit lebih cepat namun tetap jelas",
        _ => "dengan tempo sedang dan natural",
    };
    let style = style_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| profile["metadata"]["style_instruction"].as_str())
        .unwrap_or("");
    let prompt_text = if style.is_empty() {
        format!("Bacakan teks berikut dalam Bahasa Indonesia {pace_cue} dengan suara {voice}:\n{text}")
    } else {
        format!("{style} ({pace_cue}, Bahasa Indonesia):\n{text}")
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| AppError::Upstream(e.to_string()))?;
    let url = format!("{}/models/{model}:generateContent", cfg.gemini_base_url.trim_end_matches('/'));
    let resp = client
        .post(&url)
        .header("x-goog-api-key", &key)
        .json(&json!({
            "contents": [{ "parts": [{ "text": prompt_text }] }],
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": { "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": voice } } }
            }
        }))
        .send()
        .await
        .map_err(|e| AppError::Upstream(redact(&e.to_string())))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Gagal TTS Gemini (HTTP {status}): {}",
            redact(body["error"]["message"].as_str().unwrap_or("tidak diketahui"))
        )));
    }
    let part = &body["candidates"][0]["content"]["parts"][0];
    let audio_b64 = part["inlineData"]["data"]
        .as_str()
        .or_else(|| part["inline_data"]["data"].as_str())
        .unwrap_or("");
    let source_mime = part["inlineData"]["mimeType"]
        .as_str()
        .or_else(|| part["inline_data"]["mime_type"].as_str())
        .unwrap_or("audio/L16;codec=pcm;rate=24000");
    if audio_b64.is_empty() {
        return Err(AppError::Upstream("Gemini tidak mengembalikan audio dalam respons.".into()));
    }

    let raw_bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_b64)
        .map_err(|_| AppError::Upstream("Data base64 audio Gemini TTS tidak valid.".into()))?;

    let (wav_rel, mp3_rel, mp3_b64, duration_sec, sample_rate) =
        convert_audio_bytes(cfg, &raw_bytes, source_mime, storage_subdir)
            .await
            .unwrap_or_else(|_| {
                let dur = estimate_duration_seconds(text);
                (String::new(), String::new(), audio_b64.to_string(), dur, 24000)
            });

    let final_mime = if mp3_rel.is_empty() { source_mime } else { "audio/mpeg" };

    activity_logs::log(
        pool,
        user_id,
        "tts",
        "gemini_tts_synthesized",
        &format!("Voiceover Gemini TTS berhasil (voice {voice}, model {model}, {duration_sec:.1}s)."),
        "info",
        None,
    )
    .await;

    Ok(json!({
        "ok": true,
        "provider": "google_gemini_tts",
        "model": model,
        "voice": voice,
        "mime_type": final_mime,
        "audio_base64": mp3_b64,
        "file_path": mp3_rel,
        "master_wav_path": wav_rel,
        "duration_seconds": duration_sec,
        "sample_rate": sample_rate,
    }))
}

async fn convert_audio_bytes(
    cfg: &AppConfig,
    raw_bytes: &[u8],
    source_mime: &str,
    storage_subdir: &str,
) -> AppResult<(String, String, String, f64, i64)> {
    let lower = source_mime.to_ascii_lowercase();
    let is_wav = lower.contains("audio/wav") || lower.contains("audio/x-wav");
    let is_mp3 = lower.contains("audio/mpeg") || lower.contains("audio/mp3");
    let is_raw_pcm = !is_wav && !is_mp3;

    let uuid = Uuid::new_v4();
    let tmp_ext = if is_wav { "wav" } else if is_mp3 { "mp3" } else { "pcm" };
    let tmp_rel = format!("tts/tmp/{uuid}.{tmp_ext}");
    let wav_rel = format!("tts/masters/gemini-{uuid}.wav");
    let mp3_rel = format!("{}/gemini-{uuid}.mp3", storage_subdir.trim_matches('/'));

    let tmp_abs = crate::services::storage_path(&tmp_rel);
    let wav_abs = crate::services::storage_path(&wav_rel);
    let mp3_abs = crate::services::storage_path(&mp3_rel);

    tokio::fs::write(&tmp_abs, raw_bytes)
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let ffmpeg = video::resolve_binary(&cfg.ffmpeg_binary, "ffmpeg");

    let mut wav_cmd = tokio::process::Command::new(&ffmpeg);
    wav_cmd.arg("-y");
    if is_raw_pcm {
        wav_cmd.args(["-f", "s16le", "-ar", "24000", "-ac", "1"]);
    }
    wav_cmd
        .arg("-i")
        .arg(&tmp_abs)
        .args(["-ar", "24000", "-ac", "1", "-c:a", "pcm_s16le"])
        .arg(&wav_abs);

    let wav_out = wav_cmd.output().await.map_err(|e| AppError::Upstream(e.to_string()))?;
    let _ = tokio::fs::remove_file(&tmp_abs).await;
    if !wav_out.status.success() || !wav_abs.is_file() {
        return Err(AppError::Upstream("FFmpeg gagal konversi ke WAV master".into()));
    }

    let mp3_out = tokio::process::Command::new(&ffmpeg)
        .arg("-y")
        .arg("-i")
        .arg(&wav_abs)
        .args(["-codec:a", "libmp3lame", "-b:a", "128k"])
        .arg(&mp3_abs)
        .output()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;
    if !mp3_out.status.success() || !mp3_abs.is_file() {
        return Err(AppError::Upstream("FFmpeg gagal konversi ke MP3 preview".into()));
    }

    let mp3_bytes = tokio::fs::read(&mp3_abs).await.unwrap_or_default();
    let mp3_b64 = base64::engine::general_purpose::STANDARD.encode(&mp3_bytes);
    let dur = probe_audio_duration(cfg, &wav_abs).await.unwrap_or(5.0);
    Ok((wav_rel, mp3_rel, mp3_b64, dur, 24000))
}

async fn probe_audio_duration(cfg: &AppConfig, path: &Path) -> Option<f64> {
    let ffprobe = video::resolve_binary(&cfg.ffprobe_binary, "ffprobe");
    let out = tokio::process::Command::new(&ffprobe)
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "json"])
        .arg(path)
        .output()
        .await
        .ok()?;
    let v: Value = serde_json::from_slice(&out.stdout).ok()?;
    v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .map(|d| (d * 100.0).round() / 100.0)
}

fn estimate_duration_seconds(text: &str) -> f64 {
    let words = text.split_whitespace().count().max(1) as f64;
    ((words / 2.3).max(3.0) * 100.0).round() / 100.0
}

pub async fn generate_project_voiceover(
    pool: &PgPool,
    cfg: &AppConfig,
    user_id: i64,
    content_id: i64,
    provider_override: Option<&str>,
    voice_override: Option<&str>,
    style_prompt: Option<&str>,
) -> AppResult<Value> {
    let project_id = content_studio::get_or_create_video_project(pool, user_id, content_id).await?;
    let row: Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT title, hook, opening, main_narration, supporting_explanation, closing, cta
         FROM generated_contents WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(content_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let (title, hook, opening, main, support, closing, cta) =
        row.ok_or_else(|| AppError::NotFound("generated_content".into()))?;

    let narration = content_generation::build_full_narration(
        hook.as_deref().unwrap_or(""),
        opening.as_deref().unwrap_or(""),
        main.as_deref().unwrap_or(""),
        support.as_deref().unwrap_or(""),
        closing.as_deref().unwrap_or(""),
        cta.as_deref().unwrap_or(""),
    );
    let narration = if narration.trim().is_empty() {
        title.unwrap_or_default()
    } else {
        narration
    };
    if narration.trim().is_empty() {
        return Err(AppError::Message("Narasi konten kosong; buat skrip terlebih dahulu.".into()));
    }

    let res = synthesize_with_options(
        pool,
        cfg,
        Some(user_id),
        &narration,
        provider_override,
        voice_override,
        None,
        None,
        style_prompt,
        "tts/voiceovers",
    )
    .await?;

    let master_wav = res["master_wav_path"].as_str().unwrap_or("");
    let preview_mp3 = res["file_path"].as_str().unwrap_or("");
    let (rel_path, mime, size_bytes) = if !master_wav.is_empty() && Path::new("storage/app").join(master_wav).is_file() {
        let sz = tokio::fs::metadata(Path::new("storage/app").join(master_wav))
            .await
            .map(|m| m.len() as i64)
            .unwrap_or(0);
        (master_wav.to_string(), "audio/wav", sz)
    } else if !preview_mp3.is_empty() && Path::new("storage/app").join(preview_mp3).is_file() {
        let sz = tokio::fs::metadata(Path::new("storage/app").join(preview_mp3))
            .await
            .map(|m| m.len() as i64)
            .unwrap_or(0);
        (preview_mp3.to_string(), "audio/mpeg", sz)
    } else {
        let b64 = res["audio_base64"].as_str().unwrap_or("");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|_| AppError::Upstream("Audio voiceover tidak valid.".into()))?;
        let rel = format!("tts/voiceovers/project-{project_id}-{}.mp3", Uuid::new_v4());
        let abs = crate::services::storage_path(&rel);
        tokio::fs::write(&abs, &bytes)
            .await
            .map_err(|e| AppError::Upstream(format!("Gagal menyimpan voiceover: {e}")))?;
        (rel, "audio/mpeg", bytes.len() as i64)
    };

    let duration_sec = res["duration_seconds"]
        .as_f64()
        .filter(|d| *d > 0.5)
        .unwrap_or_else(|| estimate_duration_seconds(&narration));

    let asset_id: i64 = sqlx::query_scalar(
        "INSERT INTO media_assets (
            user_id, generated_content_id, asset_type, source_type, license_status, disk,
            file_path, mime_type, file_size_bytes, duration_seconds, original_name,
            display_order, metadata, created_at, updated_at
         ) VALUES ($1,$2,'voiceover','tts_generated','cleared','local',$3,$4,$5,$6::numeric,$7,0,$8,now(),now()) RETURNING id",
    )
    .bind(user_id)
    .bind(content_id)
    .bind(&rel_path)
    .bind(mime)
    .bind(size_bytes)
    .bind(duration_sec.to_string())
    .bind(format!("voiceover-project-{project_id}.{}", if mime == "audio/wav" { "wav" } else { "mp3" }))
    .bind(json!({
        "provider": res["provider"],
        "model_id": res["model"],
        "voice_id": res["voice"],
        "preview_mp3_path": preview_mp3,
        "sample_rate": res["sample_rate"],
    }))
    .fetch_one(pool)
    .await?;

    sqlx::query(
        "UPDATE video_projects SET voiceover_asset_id=$2, duration_seconds=$3::numeric, updated_at=now() WHERE id=$1",
    )
    .bind(project_id)
    .bind(asset_id)
    .bind(duration_sec.to_string())
    .execute(pool)
    .await?;

    // Rebalance scenes proportionally to voiceover length & regenerate subtitles
    let scene_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM video_scenes WHERE video_project_id=$1 ORDER BY scene_order, id",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    if !scene_ids.is_empty() {
        let per = ((duration_sec / scene_ids.len() as f64).max(1.5) * 100.0).round() / 100.0;
        let mut accum = 0.0;
        for (idx, sid) in scene_ids.iter().enumerate() {
            let dur = if idx + 1 == scene_ids.len() {
                ((duration_sec - accum).max(1.5) * 100.0).round() / 100.0
            } else {
                per
            };
            accum += dur;
            let _ = sqlx::query("UPDATE video_scenes SET duration_seconds=$2::numeric, updated_at=now() WHERE id=$1")
                .bind(*sid)
                .bind(dur.to_string())
                .execute(pool)
                .await;
        }
    }

    let _ = video::generate_subtitles_from_text(pool, project_id, &narration, duration_sec).await;

    let _ = sqlx::query(
        "UPDATE generated_contents SET status='voiceover_ready', updated_at=now() WHERE id=$1 AND status IN ('idea','script_draft')",
    )
    .bind(content_id)
    .execute(pool)
    .await;

    Ok(json!({
        "ok": true,
        "asset_id": asset_id,
        "project_id": project_id,
        "file_path": rel_path,
        "voice": res["voice"],
        "duration_seconds": duration_sec,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whitelist_enforced() {
        assert!(is_supported_model("gemini-2.5-flash-preview-tts"));
        assert!(!is_supported_model("gpt-4"));
        assert!(is_supported_voice("Kore"));
        assert!(!is_supported_voice("EvilVoice"));
    }
}
