use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::modules::{ai_core, tts, video};
use serde_json::{json, Value};
use sqlx::PgPool;

pub async fn overview(pool: &PgPool) -> AppResult<Value> {
    let cfg = AppConfig::from_env();
    overview_with_cfg(pool, &cfg).await
}

pub async fn overview_with_cfg(pool: &PgPool, cfg: &AppConfig) -> AppResult<Value> {
    async fn count(pool: &PgPool, table: &str, where_clause: &str) -> i64 {
        sqlx::query_scalar::<_, i64>(&format!("SELECT count(*) FROM {table} WHERE {where_clause}"))
            .fetch_one(pool)
            .await
            .unwrap_or(0)
    }

    let default_ai_slug = ai_core::default_provider_slug(pool, cfg).await;
    let fallback_enabled = ai_core::is_fallback_enabled(pool, cfg).await;
    let or_rec = ai_core::get_provider_record(pool, "openrouter").await.ok();
    let gem_rec = ai_core::get_provider_record(pool, "google_gemini").await.ok();
    let active_ai_rec = if default_ai_slug == "google_gemini" {
        gem_rec.as_ref()
    } else {
        or_rec.as_ref()
    };
    let ai_default_model: Option<String> = if let Some(rec) = active_ai_rec {
        sqlx::query_scalar("SELECT model_id FROM ai_model_configurations WHERE ai_provider_id=$1 AND is_default LIMIT 1")
            .bind(rec.provider.id)
            .fetch_optional(pool)
            .await
            .unwrap_or(None)
    } else {
        None
    };

    let tts_view = tts::get_tts_settings_view(pool, cfg).await.unwrap_or(json!({}));
    let default_tts_slug = tts_view["default_provider"].as_str().unwrap_or("google_gemini_tts");
    let tts_info = if default_tts_slug == "google_cloud_tts" {
        &tts_view["google_cloud"]
    } else {
        &tts_view["gemini"]
    };

    let tiktok_row: Option<(String, String)> = sqlx::query_as(
        "SELECT handle, status FROM social_accounts WHERE platform='tiktok' AND deleted_at IS NULL ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None);

    let recent: Vec<Value> = sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT module, action, level, description, to_char(created_at AT TIME ZONE 'Asia/Jakarta', 'DD/MM HH24:MI') || ' WIB' FROM activity_logs ORDER BY created_at DESC, id DESC LIMIT 8",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(module, action, level, description, created_at)| {
        json!({
            "module": module,
            "action": action,
            "level": level,
            "description": description,
            "created_at": created_at,
        })
    })
    .collect();

    let op_mode: String = sqlx::query_scalar(
        "SELECT value_text FROM application_settings WHERE key='automation.mode' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .unwrap_or(None)
    .unwrap_or_else(|| "semi_automatic".into());
    let daily_target: i64 = sqlx::query_scalar::<_, String>(
        "SELECT value_text FROM application_settings WHERE key='automation.daily_target' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .and_then(|v| v.parse().ok())
    .unwrap_or(1);

    let pending_jobs = count(
        pool,
        "video_render_jobs",
        "status IN ('queued','preparing','rendering','finalizing')",
    )
    .await;
    let failed_jobs = count(pool, "video_render_jobs", "status='failed'").await;

    let ai_last_tested: Option<String> = sqlx::query_scalar(
        "SELECT to_char(last_tested_at AT TIME ZONE 'Asia/Jakarta', 'DD Mon YYYY HH24:MI') || ' WIB' FROM ai_providers WHERE slug=$1 AND last_tested_at IS NOT NULL LIMIT 1",
    )
    .bind(&default_ai_slug)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    let oauth_ready = !std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default().is_empty()
        && !std::env::var("TIKTOK_CLIENT_SECRET").unwrap_or_default().is_empty();

    Ok(json!({
        "content_ideas": count(pool, "content_ideas", "deleted_at IS NULL").await,
        "draft_contents": count(pool, "generated_contents", "status IN ('script_draft','draft') AND deleted_at IS NULL").await,
        "pending_approval": count(pool, "generated_contents", "status='pending_approval' AND deleted_at IS NULL").await,
        "rendered_videos": count(pool, "video_projects", "status='completed' AND deleted_at IS NULL").await,
        "verified_products": count(pool, "affiliate_products", "approval_status='approved' AND deleted_at IS NULL").await,
        "scheduled_publications": count(pool, "publishing_schedules", "status='scheduled' AND deleted_at IS NULL").await,
        "active_ai_provider": default_ai_slug,
        "operational_mode": op_mode,
        "daily_target": daily_target,
        "timezone": cfg.timezone,
        "providers": {
            "ai": {
                "slug": default_ai_slug,
                "name": active_ai_rec.map(|r| r.provider.name.clone()).unwrap_or_else(|| default_ai_slug.clone()),
                "configured": active_ai_rec.and_then(|r| r.api_key.as_ref()).is_some(),
                "status": active_ai_rec.and_then(|r| r.provider.connection_status.clone()).unwrap_or_else(|| "not_configured".into()),
                "default_model": ai_default_model,
                "fallback_enabled": fallback_enabled,
                "openrouter_status": or_rec.as_ref().and_then(|r| r.provider.connection_status.clone()).unwrap_or_else(|| "not_configured".into()),
                "gemini_status": gem_rec.as_ref().and_then(|r| r.provider.connection_status.clone()).unwrap_or_else(|| "not_configured".into()),
                "last_tested_at": ai_last_tested,
            },
            "tts": {
                "slug": default_tts_slug,
                "name": if default_tts_slug == "google_cloud_tts" { "Google Cloud Text-to-Speech" } else { "Google Gemini TTS" },
                "configured": tts_info["has_key"].as_bool().unwrap_or(false),
                "status": tts_info["profile"]["connection_status"].as_str().unwrap_or("not_configured"),
                "voice_id": tts_info["voice"].as_str().unwrap_or("Belum dipilih"),
                "language_code": "id-ID",
                "last_tested_at": tts_info["profile"]["last_tested_at"].as_str(),
            },
            "queue": {
                "pending": pending_jobs,
                "failed": failed_jobs,
            },
            "video": video::check_readiness(cfg),
            "tiktok": {
                "handle": tiktok_row.as_ref().map(|r| r.0.as_str()).unwrap_or(&cfg.brand_handle),
                "account_status": tiktok_row.as_ref().map(|r| r.1.as_str()).unwrap_or("not_connected"),
                "oauth_ready": oauth_ready,
            }
        },
        "recent_activities": recent,
    }))
}

pub fn theme_tokens(preset: &str, custom_accent: Option<&str>) -> Value {
    let (accent, bg1, bg2, badge_bg, badge_text) = match preset {
        "tech_dark" => ("#38BDF8", "#090D16", "#111827", "#0EA5E9", "#FFFFFF"),
        "fashion_editorial" => ("#E2B49A", "#141214", "#262124", "#F5EFEA", "#1F1B1D"),
        "beauty_soft" => ("#F472B6", "#1B1118", "#2E1A27", "#FDF2F8", "#831843"),
        "health_clean" => ("#2DD4BF", "#0B161A", "#12262D", "#CCFBF1", "#115E59"),
        "home_warm" => ("#F59E0B", "#181410", "#2A2018", "#FEF3C7", "#78350F"),
        "auto_carbon" => ("#EF4444", "#0A0A0B", "#1C1C1F", "#FCA5A5", "#450A0A"),
        "sports_energy" => ("#FB923C", "#120D08", "#291A0F", "#FFEDD5", "#7C2D12"),
        "food_terracotta" => ("#D97706", "#14100B", "#2A2014", "#FEF3C7", "#78350F"),
        "botanical_green" => ("#4ADE80", "#08120C", "#102418", "#DCFCE7", "#14532D"),
        _ => ("#A3A3A3", "#0C0C0D", "#1A1A1D", "#E5E5E5", "#171717"),
    };
    json!({
        "preset": preset,
        "accentColor": custom_accent.unwrap_or(accent),
        "bgPrimary": bg1,
        "bgSecondary": bg2,
        "badgeBg": badge_bg,
        "badgeText": badge_text,
    })
}

pub async fn category_tree(pool: &PgPool) -> AppResult<Vec<Value>> {
    let rows: Vec<(i64, Option<i64>, String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, parent_id, name, slug, theme_preset, accent_color FROM product_categories WHERE is_active ORDER BY sort_order, id, name",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| AppError::Message("tabel product_categories belum ada; jalankan seeder".into()))?;
    let mut seen_slugs = std::collections::HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|r| seen_slugs.insert(r.3.clone()))
        .map(|r| {
            json!({
                "id": r.0, "parent_id": r.1, "name": r.2, "slug": r.3,
                "theme": theme_tokens(r.4.as_deref().unwrap_or("neutral_studio"), r.5.as_deref()),
            })
        })
        .collect())
}
