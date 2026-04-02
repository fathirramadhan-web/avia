use crate::config::AppConfig;
use crate::crypto::{decrypt, encrypt, key_from_app_key};
use crate::error::{AppError, AppResult};
use crate::modules::{
    activity_logs, ai_core, content_generation, content_studio, dashboard, integrations,
    product_catalog, security, tiktok, tts, video,
};
use crate::{auth, frontend, frontend_studio, services};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use std::path::PathBuf;
use std::sync::Arc;
use tower_cookies::{CookieManagerLayer, Cookies};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: AppConfig,
}

pub fn build_router(db: PgPool) -> Router {
    router(AppState {
        db,
        cfg: AppConfig::from_env(),
    })
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/app.css", get(|| async { frontend::css_only() }))
        .route("/favicon.svg", get(|| async { frontend::favicon_svg() }))
        .route("/icon.png", get(|| async { frontend::icon_png() }))
        .route("/", get(home))
        .route("/login", get(login_page).post(login_submit))
        .route("/logout", post(logout_submit))
        // Dashboard
        .route("/dashboard", get(dashboard_page))
        // TikTok & Affiliate
        .route("/tiktok", get(tiktok_page))
        .route("/tiktok/analytics", get(tiktok_analytics_page))
        .route("/tiktok/{account_id}/refresh", post(tiktok_refresh))
        .route("/tiktok/{account_id}/sync", post(tiktok_sync))
        .route("/tiktok/{account_id}/disconnect", post(tiktok_disconnect))
        .route("/dashboard/tiktok/connect", post(tiktok_connect))
        .route("/dashboard/tiktok/callback", get(tiktok_callback))
        .route("/affiliate", get(affiliate_page))
        .route("/affiliate/readiness", get(affiliate_readiness_page))
        .route("/affiliate/approved", get(affiliate_approved_page))
        .route("/affiliate/products", post(affiliate_add_product))
        .route("/affiliate/search", post(affiliate_search))
        .route("/affiliate/{id}/analyze", post(affiliate_analyze))
        .route("/affiliate/{id}/status", post(affiliate_status))
        // Content Studio & Video
        .route("/content", get(content_page))
        .route("/content/generate", post(content_generate))
        .route("/content/{id}/approval", post(content_approval))
        .route("/content/{id}/metadata", post(content_metadata))
        .route("/content/{id}/regenerate", post(content_regenerate))
        .route("/content/{id}/rewrite", post(content_rewrite))
        .route("/content/{id}/script-update", post(content_script_update))
        .route("/content/{id}/editor", get(editor_page).post(editor_save))
        .route("/content/voiceover", post(content_voiceover))
        .route("/content/continue-editor", post(continue_editor))
        .route("/research", get(research_page))
        .route("/content/research", get(research_page))
        .route("/research/generate", post(research_generate))
        .route("/research/idea-save", post(research_idea_save))
        .route("/research/idea-delete", post(research_idea_delete))
        .route("/content/scripts", get(scripts_page))
        .route("/content/assets", get(assets_page))
        .route("/content/assets/upload", post(asset_upload))
        .route("/content/assets/{id}/preview", get(asset_preview))
        .route("/content/assets/update", post(asset_update))
        .route("/content/assets/delete", post(asset_delete))
        .route("/categories", post(create_category))
        .route("/video", get(video_page))
        .route("/video/{project_id}/render-start", post(video_render_start))
        .route("/video/{project_id}/render-status", get(video_render_status))
        .route("/video/{project_id}/stream", get(video_stream))
        .route("/video/{project_id}/export", get(video_export))
        .route("/video/{project_id}/thumbnail", get(video_thumbnail))
        .route("/video/render-retry", post(video_render_retry))
        .route("/video/render-cancel", post(video_render_cancel))
        .route("/video/regenerate-subtitles", post(video_regenerate_subtitles))
        // Settings (AI, TTS, General)
        .route("/settings", get(|| async { Redirect::to("/settings/ai-providers") }))
        .route("/settings/ai-providers", get(settings_ai_page))
        .route("/settings/ai/routing", post(settings_ai_routing))
        .route("/settings/openrouter", post(settings_openrouter))
        .route("/settings/gemini", post(settings_gemini))
        .route("/settings/ai/delete-key", post(settings_ai_delete_key))
        .route("/settings/ai/test", post(settings_ai_test))
        .route("/settings/ai/models", get(settings_ai_models))
        .route("/settings/ai/select-model", post(settings_ai_select_model))
        .route("/settings/tts", get(settings_tts_page))
        .route("/settings/tts/provider", post(settings_tts_provider))
        .route("/settings/tts/gemini", post(settings_tts_gemini))
        .route("/settings/tts/gemini/test", post(settings_tts_gemini_test))
        .route("/settings/tts/google-cloud", post(settings_tts_gc))
        .route("/settings/tts/google-cloud/test", post(settings_tts_gc_test))
        .route("/settings/tts/voices", get(settings_tts_voices))
        .route("/settings/tts/preview", post(settings_tts_preview))
        .route("/settings/tts/audio", get(settings_tts_audio))
        .route("/settings/general", get(settings_general_page).post(settings_general_save))
        .route("/settings/general/health-check", post(settings_health_check))
        // Modules & Ops
        .route("/ideas", get(ideas_page).post(idea_create))
        .route("/campaigns", get(campaigns_page).post(campaign_create))
        .route("/agents", get(agents_page).post(agent_create))
        .route("/strategy", get(strategy_page).post(strategy_create))
        .route("/publishing", get(publishing_page))
        .route("/publishing/run-due", post(schedules_run_due))
        .route("/schedules", post(schedule_create))
        .route("/schedules/run-due", post(schedules_run_due))
        .route("/analytics", get(analytics_page))
        .route("/activity-logs", get(activity_logs_page))
        // JSON APIs
        .route("/api/ai/chat", post(api_ai_chat))
        .route("/api/ai/models/sync", post(api_ai_models_sync))
        .route("/api/tts/synthesize", post(api_tts_synthesize))
        .route("/api/scripts/generate", post(api_scripts_generate))
        .route("/api/video/render", post(api_video_render))
        .route("/api/video/render/{job_id}", get(api_video_render_status))
        .route("/api/video/render/{id}/progress.json", get(api_video_progress))
        .route("/api/dashboard/overview", get(api_dashboard_overview))
        .route("/api/analytics/summary", get(api_analytics_summary))
        .layer(DefaultBodyLimit::max(100 * 1024 * 1024))
        .layer(CookieManagerLayer::new())
        .with_state(state)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async fn health(State(s): State<AppState>) -> AppResult<Json<Value>> {
    let ok: (i32,) = sqlx::query_as("SELECT 1").fetch_one(&s.db).await?;
    Ok(Json(json!({ "status": "ok", "db": ok.0 })))
}

async fn home(cookies: Cookies) -> Redirect {
    if auth::get_user_id(&cookies).is_some() {
        Redirect::to("/dashboard")
    } else {
        Redirect::to("/login")
    }
}

async fn require_user(cookies: &Cookies, _db: &PgPool) -> AppResult<i64> {
    auth::get_user_id(cookies).ok_or(AppError::Unauthorized)
}

async fn require_page_user(cookies: &Cookies, _db: &PgPool) -> Result<i64, Redirect> {
    auth::get_user_id(cookies).ok_or_else(|| Redirect::to("/login"))
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false)
}

fn redirect_flash(base: &str, key: &str, msg: &str) -> Redirect {
    let sep = if base.contains('?') { '&' } else { '?' };
    let target = format!("{base}{sep}{key}={}", tiktok::urlencode(msg));
    Redirect::to(&target)
}

fn redirect_err(base: &str, e: AppError) -> Redirect {
    redirect_flash(base, "error", &e.to_string())
}

fn parse_form_pairs(body: &str) -> Vec<(String, String)> {
    body.split('&')
        .filter(|part| !part.is_empty())
        .map(|pair| {
            let mut it = pair.splitn(2, '=');
            let k = frontend::percent_decode(it.next().unwrap_or(""));
            let v = frontend::percent_decode(it.next().unwrap_or(""));
            (k, v)
        })
        .collect()
}

fn template_slug_to_composition(slug: &str) -> &'static str {
    match slug.trim() {
        "product_features" => "ProductFeatures",
        "product_comparison" => "ProductComparison",
        "top_recommendations" => "TopRecommendations",
        "problem_solution" => "ProblemSolution",
        "product_review" => "ProductReview",
        "educational_explainer" => "EducationalExplainer",
        "unboxing_style" => "UnboxingStyle",
        "deal_highlights" => "DealHighlights",
        "storytelling" => "Storytelling",
        _ => "ProductShowcase",
    }
}

fn opt_str_col(row: &sqlx::postgres::PgRow, col: &str) -> Option<String> {
    row.try_get::<Option<String>, _>(col).ok().flatten()
}

async fn set_app_setting(pool: &PgPool, key: &str, value: &str, group_name: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO application_settings (\"group\", key, value_text, is_encrypted)
         VALUES ($1, $2, $3, false)
         ON CONFLICT (key) DO UPDATE SET value_text = EXCLUDED.value_text, updated_at = now()",
    )
    .bind(group_name)
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

async fn get_app_setting(pool: &PgPool, key: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>("SELECT value_text FROM application_settings WHERE key=$1 LIMIT 1")
        .bind(key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
}

async fn query_products(pool: &PgPool, user_id: i64, status_filter: Option<&str>, cat_id: Option<i64>) -> Vec<Value> {
    let mut sql = String::from(
        "SELECT id, name, category, product_category_id, subcategory, brand, seller_name, target_audience, \
         price::float8 AS price, commission_rate::float8 AS commission_rate, approval_status, approval_notes, \
         data_source_type, quality_score::float8 AS quality_score, analysis_result, description, research_notes, \
         product_url, image_url \
         FROM affiliate_products WHERE (user_id=$1 OR user_id IS NULL) AND deleted_at IS NULL",
    );
    let mut idx = 2usize;
    let st_val = status_filter.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if st_val.is_some() {
        sql.push_str(&format!(" AND approval_status=${idx}"));
        idx += 1;
    }
    if cat_id.is_some() {
        sql.push_str(&format!(" AND product_category_id=${idx}"));
    }
    sql.push_str(" ORDER BY id DESC LIMIT 100");
    let mut q = sqlx::query(&sql).bind(user_id);
    if let Some(st) = st_val {
        q = q.bind(st);
    }
    if let Some(cid) = cat_id {
        q = q.bind(cid);
    }
    q.fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>("id").unwrap_or(0),
                "name": r.try_get::<String, _>("name").unwrap_or_default(),
                "category": r.try_get::<String, _>("category").unwrap_or_default(),
                "product_category_id": r.try_get::<Option<i64>, _>("product_category_id").ok().flatten(),
                "subcategory": opt_str_col(&r, "subcategory"),
                "brand": opt_str_col(&r, "brand"),
                "seller_name": opt_str_col(&r, "seller_name"),
                "target_audience": opt_str_col(&r, "target_audience"),
                "price": r.try_get::<Option<f64>, _>("price").ok().flatten(),
                "commission_rate": r.try_get::<Option<f64>, _>("commission_rate").ok().flatten(),
                "approval_status": r.try_get::<String, _>("approval_status").unwrap_or_else(|_| "discovered".into()),
                "approval_notes": opt_str_col(&r, "approval_notes"),
                "data_source_type": opt_str_col(&r, "data_source_type").unwrap_or_else(|| "manual_input".into()),
                "quality_score": r.try_get::<Option<f64>, _>("quality_score").ok().flatten(),
                "analysis_result": r.try_get::<Option<Value>, _>("analysis_result").ok().flatten(),
                "description": opt_str_col(&r, "description"),
                "research_notes": opt_str_col(&r, "research_notes"),
                "product_url": opt_str_col(&r, "product_url"),
                "image_url": opt_str_col(&r, "image_url"),
            })
        })
        .collect()
}

async fn query_campaigns(pool: &PgPool, user_id: i64) -> Vec<Value> {
    sqlx::query(
        "SELECT id, name, objective, status, start_date::text AS start_date, end_date::text AS end_date, target_videos_per_day \
         FROM campaigns WHERE user_id=$1 AND deleted_at IS NULL ORDER BY id DESC LIMIT 100",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "name": r.try_get::<String, _>("name").unwrap_or_default(),
            "objective": opt_str_col(&r, "objective"),
            "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "draft".into()),
            "start_date": opt_str_col(&r, "start_date"),
            "end_date": opt_str_col(&r, "end_date"),
            "target_videos_per_day": r.try_get::<i32, _>("target_videos_per_day").unwrap_or(1),
        })
    })
    .collect()
}

async fn query_ideas(pool: &PgPool, user_id: i64, cat_filter: Option<i64>, saved_only: bool) -> Vec<Value> {
    let mut sql = String::from(
        "SELECT id, product_name, title, hook_concept, category, product_category_id, subcategory, content_format, marketing_angle, \
         experience_mode, target_audience, status, saved_to_library, concept_summary, visual_recommendation, cta_recommendation, \
         estimated_duration_seconds, needs_fact_verification, research_analysis \
         FROM content_ideas WHERE user_id=$1 AND deleted_at IS NULL",
    );
    let idx = 2usize;
    if cat_filter.is_some() {
        sql.push_str(&format!(" AND product_category_id=${idx}"));
    }
    if saved_only {
        sql.push_str(" AND saved_to_library=true");
    }
    sql.push_str(" ORDER BY id DESC LIMIT 100");
    let mut q = sqlx::query(&sql).bind(user_id);
    if let Some(cid) = cat_filter {
        q = q.bind(cid);
    }
    q.fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>("id").unwrap_or(0),
                "product_name": opt_str_col(&r, "product_name"),
                "title": r.try_get::<String, _>("title").unwrap_or_default(),
                "hook_concept": opt_str_col(&r, "hook_concept"),
                "category": r.try_get::<String, _>("category").unwrap_or_default(),
                "product_category_id": r.try_get::<Option<i64>, _>("product_category_id").ok().flatten(),
                "subcategory": opt_str_col(&r, "subcategory"),
                "content_format": opt_str_col(&r, "content_format").unwrap_or_else(|| "product_review".into()),
                "marketing_angle": opt_str_col(&r, "marketing_angle"),
                "experience_mode": r.try_get::<String, _>("experience_mode").unwrap_or_else(|_| "research_based".into()),
                "target_audience": opt_str_col(&r, "target_audience"),
                "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "idea".into()),
                "saved_to_library": r.try_get::<bool, _>("saved_to_library").unwrap_or(false),
                "concept_summary": opt_str_col(&r, "concept_summary"),
                "visual_recommendation": opt_str_col(&r, "visual_recommendation"),
                "cta_recommendation": opt_str_col(&r, "cta_recommendation"),
                "estimated_duration_seconds": r.try_get::<i32, _>("estimated_duration_seconds").unwrap_or(30),
                "needs_fact_verification": r.try_get::<bool, _>("needs_fact_verification").unwrap_or(false),
                "research_analysis": r.try_get::<Option<Value>, _>("research_analysis").ok().flatten().unwrap_or(Value::Null),
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

async fn login_page(RawQuery(raw): RawQuery) -> Html<String> {
    frontend::page_login(None, raw.as_deref())
}

async fn login_submit(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<LoginForm>,
) -> Response {
    match auth::login(&s.db, &f.email, &f.password).await {
        Ok(uid) => {
            auth::set_session(&cookies, uid);
            Redirect::to("/dashboard").into_response()
        }
        Err(_) => frontend::page_login(Some("Email atau kata sandi salah."), None).into_response(),
    }
}

async fn logout_submit(cookies: Cookies) -> Redirect {
    auth::clear_session(&cookies);
    Redirect::to("/login")
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

async fn dashboard_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let stats = dashboard::overview_with_cfg(&s.db, &s.cfg)
        .await
        .unwrap_or_else(|_| json!({}));
    let hb = get_app_setting(&s.db, "system.last_heartbeat").await;
    Ok(frontend::page_dashboard(&stats, hb.as_deref(), raw.as_deref()))
}

// ---------------------------------------------------------------------------
// TikTok & Affiliate
// ---------------------------------------------------------------------------

async fn tiktok_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let acc = integrations::get_social_accounts(&s.db, uid)
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|a| a["platform"].as_str() == Some("tiktok"));
    let ck = std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default();
    let cs = std::env::var("TIKTOK_CLIENT_SECRET").unwrap_or_default();
    let oauth_ready = !ck.is_empty() && !cs.is_empty();
    Ok(frontend::page_tiktok(
        acc.as_ref(),
        oauth_ready,
        &s.cfg.tiktok_environment,
        &s.cfg.tiktok_redirect_uri,
        &s.cfg.tiktok_scopes,
        raw.as_deref(),
    ))
}

async fn tiktok_analytics_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let acc = integrations::get_social_accounts(&s.db, uid)
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|a| a["platform"].as_str() == Some("tiktok"));
    Ok(frontend::page_tiktok_analytics(acc.as_ref(), raw.as_deref()))
}

async fn tiktok_connect(
    State(s): State<AppState>,
    cookies: Cookies,
    headers: HeaderMap,
    body: String,
) -> Response {
    let uid = match require_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(_) => return Redirect::to("/login").into_response(),
    };
    let platform = if let Ok(v) = serde_json::from_str::<Value>(&body) {
        v.get("platform")
            .and_then(Value::as_str)
            .unwrap_or(&s.cfg.tiktok_oauth_platform)
            .to_string()
    } else {
        parse_form_pairs(&body)
            .into_iter()
            .find(|(k, _)| k == "platform")
            .map(|(_, v)| v)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| s.cfg.tiktok_oauth_platform.clone())
    };
    let client_key = std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default();
    if client_key.is_empty() {
        let msg = "TIKTOK_CLIENT_KEY belum dikonfigurasi di .env.";
        return if wants_json(&headers) {
            (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": msg }))).into_response()
        } else {
            redirect_flash("/tiktok", "error", msg).into_response()
        };
    }
    let (url, packed_state) = tiktok::create_authorization_url(&s.cfg, &client_key, &platform);
    let _ = set_app_setting(&s.db, &format!("tiktok.oauth_state.{uid}"), &packed_state, "tiktok").await;
    if wants_json(&headers) {
        Json(json!({ "ok": true, "authorization_url": url })).into_response()
    } else {
        Redirect::to(&url).into_response()
    }
}

#[derive(Deserialize)]
struct TikTokCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

async fn tiktok_callback(
    State(s): State<AppState>,
    cookies: Cookies,
    headers: HeaderMap,
    Query(q): Query<TikTokCallbackQuery>,
) -> Response {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r.into_response(),
    };
    if let Some(err) = q.error.filter(|e| !e.is_empty()) {
        let msg = q
            .error_description
            .filter(|d| !d.is_empty())
            .unwrap_or(err);
        return if wants_json(&headers) {
            (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": msg }))).into_response()
        } else {
            redirect_flash("/tiktok", "error", &msg).into_response()
        };
    }
    let state_key = format!("tiktok.oauth_state.{uid}");
    let stored = get_app_setting(&s.db, &state_key).await.unwrap_or_default();
    let incoming_state = q.state.as_deref().unwrap_or("");
    if !tiktok::validate_state(&stored, incoming_state) {
        let msg = "State OAuth TikTok tidak valid atau kedaluwarsa.";
        return if wants_json(&headers) {
            (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": msg }))).into_response()
        } else {
            redirect_flash("/tiktok", "error", msg).into_response()
        };
    }
    let code = match q.code.as_deref().filter(|c| !c.is_empty()) {
        Some(c) => c,
        None => {
            let msg = "Authorization code dari TikTok tidak ditemukan.";
            return redirect_flash("/tiktok", "error", msg).into_response();
        }
    };
    let verifier = tiktok::extract_verifier(&stored);
    let client_key = std::env::var("TIKTOK_CLIENT_KEY").unwrap_or_default();
    let client_secret = std::env::var("TIKTOK_CLIENT_SECRET").unwrap_or_default();
    match tiktok::exchange_and_store_with_verifier(
        &s.db,
        &s.cfg,
        uid,
        &client_key,
        &client_secret,
        code,
        verifier.as_deref(),
    )
    .await
    {
        Ok(id) => {
            let _ = sqlx::query("DELETE FROM application_settings WHERE key=$1")
                .bind(&state_key)
                .execute(&s.db)
                .await;
            if wants_json(&headers) {
                Json(json!({ "ok": true, "social_account_id": id })).into_response()
            } else {
                redirect_flash("/tiktok", "saved", "Akun TikTok berhasil dihubungkan.").into_response()
            }
        }
        Err(e) => {
            if wants_json(&headers) {
                e.into_response()
            } else {
                redirect_err("/tiktok", e).into_response()
            }
        }
    }
}

async fn tiktok_refresh(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(account_id): Path<i64>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match integrations::refresh_token(&s.db, uid, account_id).await {
        Ok(_) => redirect_flash("/tiktok", "saved", "Token TikTok berhasil diperbarui."),
        Err(e) => redirect_err("/tiktok", e),
    }
}

async fn tiktok_sync(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(account_id): Path<i64>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match integrations::sync_account(&s.db, uid, account_id).await {
        Ok(_) => redirect_flash("/tiktok", "saved", "Sinkronisasi info akun TikTok berhasil."),
        Err(e) => redirect_err("/tiktok", e),
    }
}

async fn tiktok_disconnect(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(account_id): Path<i64>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match integrations::disconnect_account(&s.db, uid, account_id).await {
        Ok(_) => redirect_flash("/tiktok", "saved", "Koneksi akun TikTok diputus dan token dicabut."),
        Err(e) => redirect_err("/tiktok", e),
    }
}

async fn affiliate_readiness_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let acc = integrations::get_social_accounts(&s.db, uid)
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|a| a["platform"].as_str() == Some("tiktok"));
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let shop_ready = !std::env::var("TIKTOK_SHOP_APP_KEY").unwrap_or_default().is_empty()
        && !std::env::var("TIKTOK_SHOP_APP_SECRET").unwrap_or_default().is_empty();
    Ok(frontend::page_affiliate_readiness(acc.as_ref(), shop_ready, &cats, raw.as_deref()))
}

#[derive(Deserialize)]
struct AffiliateQuery {
    status: Option<String>,
    category_id: Option<String>,
}

async fn affiliate_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<AffiliateQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let st = q.status.as_deref().unwrap_or("");
    let cat_id = q
        .category_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let products = query_products(&s.db, uid, Some(st), cat_id).await;
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let api_cfg = !std::env::var("TIKTOK_SHOP_APP_KEY").unwrap_or_default().is_empty()
        && !std::env::var("TIKTOK_SHOP_APP_SECRET").unwrap_or_default().is_empty();
    Ok(frontend::page_affiliate(
        &products,
        &cats,
        api_cfg,
        st,
        cat_id.unwrap_or(0),
        raw.as_deref(),
    ))
}

async fn affiliate_approved_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let products = query_products(&s.db, uid, Some("approved"), None).await;
    Ok(frontend::page_affiliate_approved(&products, raw.as_deref()))
}

#[derive(Deserialize)]
struct ManualProductForm {
    name: String,
    brand: Option<String>,
    seller_name: Option<String>,
    product_category_id: Option<String>,
    subcategory: Option<String>,
    target_audience: Option<String>,
    price: Option<String>,
    commission_rate: Option<String>,
    verification_status: Option<String>,
    affiliate_eligibility_status: Option<String>,
    description: Option<String>,
    research_notes: Option<String>,
    features_text: Option<String>,
    specifications_text: Option<String>,
    product_url: Option<String>,
    image_url: Option<String>,
}

async fn affiliate_add_product(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<ManualProductForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cat_id = f
        .product_category_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let cat_name = if let Some(cid) = cat_id {
        sqlx::query_scalar::<_, String>("SELECT name FROM product_categories WHERE id=$1")
            .bind(cid)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| "Other / General".into())
    } else {
        "Other / General".into()
    };
    let features: Vec<String> = f
        .features_text
        .as_deref()
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    let specs: serde_json::Map<String, Value> = f
        .specifications_text
        .as_deref()
        .unwrap_or("")
        .lines()
        .filter_map(|l| {
            let mut parts = l.splitn(2, ':');
            let k = parts.next()?.trim();
            let v = parts.next()?.trim();
            if k.is_empty() {
                None
            } else {
                Some((k.to_string(), json!(v)))
            }
        })
        .collect();
    let price = f.price.as_deref().and_then(|v| v.trim().parse::<f64>().ok());
    let comm = f
        .commission_rate
        .as_deref()
        .and_then(|v| v.trim().parse::<f64>().ok());
    let res = sqlx::query(
        "INSERT INTO affiliate_products (user_id, product_category_id, name, category, subcategory, brand, seller_name, \
         target_audience, price, commission_rate, verification_status, affiliate_eligibility_status, description, \
         research_notes, features, specifications, product_url, image_url, approval_status, data_source_type, stock_status) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9::numeric,$10::numeric,$11,$12,$13,$14,$15,$16,$17,$18,'discovered','manual_input','unknown')",
    )
    .bind(uid)
    .bind(cat_id)
    .bind(f.name.trim())
    .bind(&cat_name)
    .bind(f.subcategory.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(f.brand.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(f.seller_name.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(f.target_audience.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(price.map(|v| v.to_string()))
    .bind(comm.map(|v| v.to_string()))
    .bind(f.verification_status.as_deref().unwrap_or("unverified"))
    .bind(f.affiliate_eligibility_status.as_deref().unwrap_or("unverified"))
    .bind(f.description.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(f.research_notes.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(json!(features))
    .bind(Value::Object(specs))
    .bind(f.product_url.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(f.image_url.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&s.db)
    .await;
    match res {
        Ok(_) => {
            activity_logs::log(
                &s.db,
                Some(uid),
                "affiliate",
                "create_product",
                &format!("Menambahkan produk affiliate '{}'.", f.name.trim()),
                "info",
                None,
            )
            .await;
            redirect_flash("/affiliate", "saved", "Produk affiliate berhasil ditambahkan.")
        }
        Err(e) => redirect_err("/affiliate", AppError::Db(e)),
    }
}

#[derive(Deserialize)]
struct AffiliateSearchForm {
    keyword: String,
    category: Option<String>,
}

async fn affiliate_search(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<AffiliateSearchForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match integrations::search_official_products(&s.db, uid, &f.keyword, f.category.as_deref().unwrap_or("")).await {
        Ok(res) => {
            if res["ok"].as_bool() == Some(false) {
                redirect_flash(
                    "/affiliate",
                    "error",
                    res["message"].as_str().unwrap_or("TikTok Shop API belum siap."),
                )
            } else {
                let n = res["products"].as_array().map(|a| a.len()).unwrap_or(0);
                redirect_flash(
                    "/affiliate",
                    "saved",
                    &format!("Pencarian API resmi mengembalikan {n} produk."),
                )
            }
        }
        Err(e) => redirect_err("/affiliate", e),
    }
}

#[derive(Deserialize)]
struct AnalyzeForm {
    provider: Option<String>,
}

async fn affiliate_analyze(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<AnalyzeForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let prov = f.provider.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    match integrations::analyze_product_with_provider(&s.db, uid, id, prov).await {
        Ok(_) => redirect_flash("/affiliate", "saved", "Analisis AI produk selesai."),
        Err(e) => redirect_err("/affiliate", e),
    }
}

#[derive(Deserialize)]
struct AffiliateStatusForm {
    status: String,
    notes: Option<String>,
}

async fn affiliate_status(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<AffiliateStatusForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let st = match f.status.as_str() {
        "discovered" | "analyzed" | "pending_approval" | "approved" | "rejected" | "archived" => f.status.as_str(),
        _ => return redirect_flash("/affiliate", "error", "Status produk tidak valid."),
    };
    if let Err(e) = security::can_view_product(&s.db, uid, id).await {
        return redirect_err("/affiliate", e);
    }
    let _ = sqlx::query(
        "UPDATE affiliate_products SET approval_status=$2, approval_notes=$3, approved_at=CASE WHEN $2='approved' THEN now() ELSE approved_at END, updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .bind(st)
    .bind(f.notes.as_deref().map(str::trim).filter(|v| !v.is_empty()))
    .execute(&s.db)
    .await;
    activity_logs::log(&s.db, Some(uid), "affiliate", "update_status", &format!("Produk #{id} -> {st}"), "info", None).await;
    redirect_flash("/affiliate", "saved", &format!("Status produk diperbarui ke {st}."))
}

// ---------------------------------------------------------------------------
// Content Library, Research, Scripts, Assets, Editor, Video
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ContentQuery {
    status: Option<String>,
    approval_status: Option<String>,
    category_id: Option<String>,
    product_id: Option<String>,
    format: Option<String>,
    template_slug: Option<String>,
    campaign_id: Option<String>,
    q: Option<String>,
    inspect: Option<i64>,
}

async fn content_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<ContentQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let cf = content_studio::ContentFilters {
        status: q.status.clone(),
        approval_status: q.approval_status.clone(),
        category_id: q.category_id.clone(),
        content_format: q.format.clone(),
        template_slug: q.template_slug.clone(),
        search: q.q.clone(),
        product_id: q.product_id.clone(),
        campaign_id: q.campaign_id.clone(),
        ..Default::default()
    };
    let contents = content_studio::list_contents(&s.db, uid, &cf)
        .await
        .unwrap_or_default();
    let counts = content_studio::status_counts(&s.db, uid)
        .await
        .unwrap_or_else(|_| json!({}));
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let prods = query_products(&s.db, uid, None, None).await;
    let camps = query_campaigns(&s.db, uid).await;

    let selected = q
        .inspect
        .and_then(|id| contents.iter().find(|c| c["id"].as_i64() == Some(id)).cloned());

    let approval_logs: Vec<Value> = if let Some(sel_id) = selected.as_ref().and_then(|c| c["id"].as_i64()) {
        sqlx::query(
            "SELECT generated_content_id AS content_id, decision, from_status, to_status, notes, \
             to_char(created_at AT TIME ZONE 'Asia/Jakarta', 'DD Mon HH24:MI') || ' WIB' AS created_at \
             FROM content_approval_logs WHERE generated_content_id=$1 ORDER BY id DESC LIMIT 10",
        )
        .bind(sel_id)
        .fetch_all(&s.db)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "content_id": r.try_get::<i64, _>("content_id").unwrap_or(0),
                "decision": r.try_get::<String, _>("decision").unwrap_or_default(),
                "from_status": opt_str_col(&r, "from_status"),
                "to_status": opt_str_col(&r, "to_status"),
                "notes": opt_str_col(&r, "notes"),
                "created_at": opt_str_col(&r, "created_at"),
            })
        })
        .collect()
    } else {
        vec![]
    };

    let filters_json = json!({
        "status": q.status.unwrap_or_default(),
        "approval_status": q.approval_status.unwrap_or_default(),
        "category_id": q.category_id.unwrap_or_default(),
        "product_id": q.product_id.unwrap_or_default(),
        "format": q.format.unwrap_or_default(),
        "template_slug": q.template_slug.unwrap_or_default(),
        "campaign_id": q.campaign_id.unwrap_or_default(),
        "q": q.q.unwrap_or_default(),
    });
    Ok(frontend_studio::page_content_library(
        &contents,
        &counts,
        &cats,
        &prods,
        &camps,
        &filters_json,
        selected.as_ref(),
        &approval_logs,
        raw.as_deref(),
    ))
}

#[derive(Deserialize)]
struct GenerateScriptForm {
    title: String,
    product_category_id: Option<String>,
    subcategory: Option<String>,
    content_format: Option<String>,
    marketing_angle: Option<String>,
    narration_style: Option<String>,
    duration_seconds: Option<i64>,
    affiliate_product_id: Option<String>,
    campaign_id: Option<String>,
    content_idea_id: Option<String>,
    experience_mode: Option<String>,
    experience_usage: Option<String>,
    experience_pros: Option<String>,
    experience_cons: Option<String>,
    target_audience: Option<String>,
    product_context: Option<String>,
    preferred_provider: Option<String>,
}

async fn content_generate(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<GenerateScriptForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cat_id = f
        .product_category_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let category = if let Some(cid) = cat_id {
        sqlx::query_scalar::<_, String>("SELECT name FROM product_categories WHERE id=$1")
            .bind(cid)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| "Other / General".into())
    } else {
        "Other / General".into()
    };
    let exp_mode = f.experience_mode.as_deref().unwrap_or("research_based");
    let exp_notes = if exp_mode == "first_hand" {
        Some(json!({
            "usage_experience": f.experience_usage.as_deref().unwrap_or(""),
            "real_pros": f.experience_pros.as_deref().unwrap_or(""),
            "real_cons": f.experience_cons.as_deref().unwrap_or(""),
        }))
    } else {
        None
    };
    let opts = content_generation::GenerateScriptOpts {
        product_category_id: cat_id,
        subcategory: f.subcategory.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string),
        affiliate_product_id: f.affiliate_product_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&v| v > 0),
        content_idea_id: f.content_idea_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&v| v > 0),
        campaign_id: f.campaign_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&v| v > 0),
    };
    match content_generation::generate_script_with_opts(
        &s.db,
        uid,
        &f.title,
        &category,
        f.target_audience.as_deref().unwrap_or("Audiens TikTok Indonesia"),
        f.narration_style.as_deref().unwrap_or("santai_relatable"),
        f.duration_seconds.unwrap_or(30),
        f.content_format.as_deref().unwrap_or("product_review"),
        f.marketing_angle.as_deref().unwrap_or("problem_solving"),
        exp_mode,
        exp_notes,
        f.product_context.as_deref().unwrap_or(""),
        f.preferred_provider.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string),
        opts,
    )
    .await
    {
        Ok(id) => redirect_flash(&format!("/content/scripts?content_id={id}"), "saved", "Naskah AI berhasil dibuat."),
        Err(e) => redirect_err("/content/scripts", e),
    }
}

#[derive(Deserialize)]
struct ApprovalForm {
    decision: String,
    notes: Option<String>,
}

async fn content_approval(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<ApprovalForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let back = format!("/content?inspect={id}");
    match content_studio::decide_approval(&s.db, uid, id, &f.decision, f.notes.as_deref()).await {
        Ok(_) => redirect_flash(&back, "saved", &format!("Keputusan '{}' berhasil disimpan.", f.decision)),
        Err(e) => redirect_err(&back, e),
    }
}

#[derive(Deserialize)]
struct MetadataForm {
    caption: Option<String>,
    hashtags: Option<String>,
    disclosure: Option<String>,
}

async fn content_metadata(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<MetadataForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let tags: Vec<String> = f
        .hashtags
        .as_deref()
        .unwrap_or("")
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| if t.starts_with('#') { t.to_string() } else { format!("#{t}") })
        .collect();
    let back = format!("/content?inspect={id}");
    match content_studio::update_metadata(
        &s.db,
        uid,
        id,
        f.caption.as_deref().unwrap_or(""),
        &json!(tags),
        f.disclosure.as_deref().unwrap_or(""),
    )
    .await
    {
        Ok(_) => redirect_flash(&back, "saved", "Metadata TikTok berhasil diperbarui."),
        Err(e) => redirect_err(&back, e),
    }
}

#[derive(Deserialize)]
struct RegenerateForm {
    section: String,
    instruction: Option<String>,
}

async fn content_regenerate(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<RegenerateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let back = format!("/content/scripts?content_id={id}");
    match content_studio::regenerate_section(&s.db, uid, id, &f.section, f.instruction.as_deref()).await {
        Ok(_) => redirect_flash(&back, "saved", &format!("Bagian '{}' berhasil diregenerasi.", f.section)),
        Err(e) => redirect_err(&back, e),
    }
}

#[derive(Deserialize)]
struct RewriteForm {
    narration_style: Option<String>,
    duration_seconds: Option<i64>,
    content_format: Option<String>,
    marketing_angle: Option<String>,
    instruction: Option<String>,
    preferred_provider: Option<String>,
}

async fn content_rewrite(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<RewriteForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let back = format!("/content/scripts?content_id={id}");
    match content_studio::rewrite_with_options(
        &s.db,
        uid,
        id,
        f.narration_style.as_deref().map(str::trim).filter(|v| !v.is_empty()),
        f.duration_seconds,
        f.content_format.as_deref().map(str::trim).filter(|v| !v.is_empty()),
        f.marketing_angle.as_deref().map(str::trim).filter(|v| !v.is_empty()),
        f.instruction.as_deref().map(str::trim).filter(|v| !v.is_empty()),
        f.preferred_provider.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
    )
    .await
    {
        Ok(_) => redirect_flash(&back, "saved", "Seluruh naskah berhasil ditulis ulang oleh AI."),
        Err(e) => redirect_err(&back, e),
    }
}

#[derive(Deserialize)]
struct ScriptUpdateForm {
    title: String,
    target_duration_seconds: Option<i64>,
    hook: Option<String>,
    opening: Option<String>,
    main_narration: Option<String>,
    supporting_explanation: Option<String>,
    closing: Option<String>,
    cta: Option<String>,
    caption: Option<String>,
    hashtags_text: Option<String>,
    disclosure_text: Option<String>,
}

async fn content_script_update(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
    Form(f): Form<ScriptUpdateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let tags: Vec<String> = f
        .hashtags_text
        .as_deref()
        .unwrap_or("")
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| if t.starts_with('#') { t.to_string() } else { format!("#{t}") })
        .collect();
    let back = format!("/content/scripts?content_id={id}");
    match content_studio::update_full_script(
        &s.db,
        uid,
        id,
        &f.title,
        f.hook.as_deref().unwrap_or(""),
        f.opening.as_deref().unwrap_or(""),
        f.main_narration.as_deref().unwrap_or(""),
        f.supporting_explanation.as_deref().unwrap_or(""),
        f.closing.as_deref().unwrap_or(""),
        f.cta.as_deref().unwrap_or(""),
        f.caption.as_deref().unwrap_or(""),
        &json!(tags),
        f.disclosure_text.as_deref().unwrap_or(""),
        f.target_duration_seconds.unwrap_or(30) as i32,
    )
    .await
    {
        Ok(_) => redirect_flash(&back, "saved", "Naskah & metadata tersimpan."),
        Err(e) => redirect_err(&back, e),
    }
}

#[derive(Deserialize)]
struct ContinueEditorForm {
    content_id: i64,
}

async fn continue_editor(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<ContinueEditorForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = content_studio::get_or_create_video_project(&s.db, uid, f.content_id).await;
    Redirect::to(&format!("/content/{}/editor", f.content_id))
}

#[derive(Deserialize)]
struct VoiceoverForm {
    content_id: i64,
    tts_provider: Option<String>,
    voice: Option<String>,
    style_prompt: Option<String>,
}

async fn content_voiceover(
    State(s): State<AppState>,
    cookies: Cookies,
    headers: HeaderMap,
    Form(f): Form<VoiceoverForm>,
) -> Response {
    let uid = match require_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(_) => return Redirect::to("/login").into_response(),
    };
    let prov = f.tts_provider.as_deref().map(str::trim).filter(|v| !v.is_empty());
    let voice = f.voice.as_deref().map(str::trim).filter(|v| !v.is_empty());
    let style = f.style_prompt.as_deref().map(str::trim).filter(|v| !v.is_empty());
    match tts::generate_project_voiceover(&s.db, &s.cfg, uid, f.content_id, prov, voice, style).await {
        Ok(res) => {
            if wants_json(&headers) {
                Json(json!({ "ok": true, "voiceover": res })).into_response()
            } else {
                redirect_flash(
                    &format!("/content/scripts?content_id={}", f.content_id),
                    "saved",
                    "Voiceover proyek & subtitle berhasil dibuat.",
                )
                .into_response()
            }
        }
        Err(e) => {
            if wants_json(&headers) {
                e.into_response()
            } else {
                redirect_err(&format!("/content/scripts?content_id={}", f.content_id), e).into_response()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Research & Categories
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ResearchQuery {
    product_id: Option<i64>,
    saved: Option<String>,
    category_id: Option<String>,
}

async fn research_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<ResearchQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let cat_filter = q
        .category_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let saved_only = matches!(q.saved.as_deref(), Some("1" | "true"));
    let ideas = query_ideas(&s.db, uid, cat_filter, saved_only).await;
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let prods = query_products(&s.db, uid, None, None).await;
    Ok(frontend_studio::page_research(
        &ideas,
        &cats,
        &prods,
        q.product_id,
        saved_only,
        cat_filter.unwrap_or(0),
        raw.as_deref(),
    ))
}

#[derive(Deserialize)]
struct ResearchGenForm {
    affiliate_product_id: Option<String>,
    product_name: Option<String>,
    product_category_id: Option<String>,
    subcategory: Option<String>,
    price: Option<String>,
    commission_info: Option<String>,
    product_description: Option<String>,
    product_advantages: Option<String>,
    experience_mode: Option<String>,
    experience_usage: Option<String>,
    experience_pros: Option<String>,
    experience_cons: Option<String>,
    experience_results: Option<String>,
    target_audience: Option<String>,
    content_goal: Option<String>,
    product_url: Option<String>,
    manual_notes: Option<String>,
    count: Option<usize>,
    preferred_provider: Option<String>,
}

async fn research_generate(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<ResearchGenForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cat_id = f
        .product_category_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let cat_name = if let Some(cid) = cat_id {
        sqlx::query_scalar::<_, String>("SELECT name FROM product_categories WHERE id=$1")
            .bind(cid)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
    } else {
        String::new()
    };
    let exp_mode = f.experience_mode.as_deref().unwrap_or("research_based").to_string();
    let exp_notes = if exp_mode == "first_hand" {
        Some(json!({
            "usage_experience": f.experience_usage.as_deref().unwrap_or(""),
            "real_pros": f.experience_pros.as_deref().unwrap_or(""),
            "real_cons": f.experience_cons.as_deref().unwrap_or(""),
            "usage_results": f.experience_results.as_deref().unwrap_or(""),
        }))
    } else {
        None
    };
    let input = integrations::ResearchInput {
        product_category_id: cat_id,
        category: cat_name,
        subcategory: f.subcategory.unwrap_or_default(),
        product_name: f.product_name.unwrap_or_default(),
        product_description: f.product_description.unwrap_or_default(),
        product_advantages: f.product_advantages.unwrap_or_default(),
        price: f.price.as_deref().and_then(|v| v.trim().parse::<f64>().ok()),
        commission_info: f.commission_info.unwrap_or_default(),
        product_url: f.product_url.unwrap_or_default(),
        manual_notes: f.manual_notes.unwrap_or_default(),
        target_audience: f.target_audience.unwrap_or_default(),
        content_goal: f.content_goal.unwrap_or_default(),
        count: f.count.unwrap_or(4),
        affiliate_product_id: f
            .affiliate_product_id
            .as_deref()
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|&v| v > 0),
        experience_mode: exp_mode,
        experience_notes: exp_notes,
        preferred_provider: f
            .preferred_provider
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
    };
    match integrations::research_product_and_ideas(&s.db, uid, input).await {
        Ok(v) => {
            let n = v["ideas"].as_array().map(|a| a.len()).unwrap_or(0);
            redirect_flash("/content/research", "saved", &format!("Riset AI selesai ({n} ide dibuat)."))
        }
        Err(e) => redirect_err("/content/research", e),
    }
}

#[derive(Deserialize)]
struct IdeaIdForm {
    idea_id: i64,
}

async fn research_idea_save(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<IdeaIdForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = sqlx::query(
        "UPDATE content_ideas SET saved_to_library = NOT COALESCE(saved_to_library, false), updated_at=now() WHERE id=$1 AND user_id=$2",
    )
    .bind(f.idea_id)
    .bind(uid)
    .execute(&s.db)
    .await;
    redirect_flash("/content/research", "saved", "Status simpan ide diperbarui.")
}

async fn research_idea_delete(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<IdeaIdForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = sqlx::query("UPDATE content_ideas SET deleted_at=now() WHERE id=$1 AND user_id=$2")
        .bind(f.idea_id)
        .bind(uid)
        .execute(&s.db)
        .await;
    redirect_flash("/content/research", "saved", "Ide riset dihapus.")
}

#[derive(Deserialize)]
struct CategoryForm {
    name: String,
    parent_id: Option<String>,
}

async fn create_category(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<CategoryForm>,
) -> Redirect {
    let _uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let name = f.name.trim();
    if name.is_empty() {
        return redirect_flash("/content/research", "error", "Nama kategori wajib diisi.");
    }
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let parent_id = f
        .parent_id
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|&v| v > 0);
    let _ = sqlx::query(
        "INSERT INTO product_categories (parent_id, name, slug, theme_preset, accent_color, sort_order, is_active) VALUES ($1,$2,$3,'neutral_studio','#38BDF8',99,true) ON CONFLICT DO NOTHING",
    )
    .bind(parent_id)
    .bind(name)
    .bind(slug.trim_matches('-'))
    .execute(&s.db)
    .await;
    redirect_flash("/content/research", "saved", "Kategori berhasil dibuat.")
}

// ---------------------------------------------------------------------------
// Scripts Studio
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ScriptsQuery {
    content_id: Option<i64>,
    idea_id: Option<i64>,
    product_id: Option<i64>,
}

async fn scripts_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<ScriptsQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let scripts = content_studio::list_contents(&s.db, uid, &content_studio::ContentFilters::default())
        .await
        .unwrap_or_default();
    let active_id = q
        .content_id
        .or_else(|| scripts.first().and_then(|c| c["id"].as_i64()));
    let mut active = active_id.and_then(|id| scripts.iter().find(|c| c["id"].as_i64() == Some(id)).cloned());
    if let Some(ref mut act) = active {
        if let Some(vp_id) = act["video_project_id"].as_i64() {
            let vo_id = sqlx::query_scalar::<_, Option<i64>>(
                "SELECT voiceover_asset_id FROM video_projects WHERE id=$1",
            )
            .bind(vp_id)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten()
            .flatten();
            act["vp_voiceover_asset_id"] = json!(vo_id);
        }
    }
    let prefill_idea = if let Some(iid) = q.idea_id {
        query_ideas(&s.db, uid, None, false)
            .await
            .into_iter()
            .find(|i| i["id"].as_i64() == Some(iid))
    } else if let Some(pid) = q.product_id {
        query_products(&s.db, uid, None, None)
            .await
            .into_iter()
            .find(|p| p["id"].as_i64() == Some(pid))
            .map(|p| {
                json!({
                    "title": format!("Review {}", p["name"].as_str().unwrap_or("")),
                    "product_category_id": p["product_category_id"],
                    "content_format": "product_review",
                })
            })
    } else {
        None
    };
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let prods = query_products(&s.db, uid, None, None).await;
    let camps = query_campaigns(&s.db, uid).await;
    let tts_prov = tts::default_tts_provider(&s.db, &s.cfg).await;
    Ok(frontend_studio::page_scripts(
        &scripts,
        active.as_ref(),
        prefill_idea.as_ref(),
        &cats,
        &prods,
        &camps,
        &tts_prov,
        raw.as_deref(),
    ))
}

// ---------------------------------------------------------------------------
// Assets Library
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct AssetsQuery {
    r#type: Option<String>,
    category_id: Option<String>,
    product_id: Option<String>,
    campaign_id: Option<String>,
}

async fn assets_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<AssetsQuery>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let mut assets = content_studio::list_assets(&s.db, uid).await.unwrap_or_default();
    if let Some(t) = q.r#type.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        assets.retain(|a| a["asset_type"].as_str() == Some(t));
    }
    if let Some(cid) = q.category_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0) {
        assets.retain(|a| a["product_category_id"].as_i64() == Some(cid));
    }
    if let Some(pid) = q.product_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0) {
        assets.retain(|a| a["affiliate_product_id"].as_i64() == Some(pid));
    }
    if let Some(camp) = q.campaign_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0) {
        assets.retain(|a| a["campaign_id"].as_i64() == Some(camp));
    }
    let cats = dashboard::category_tree(&s.db).await.unwrap_or_default();
    let prods = query_products(&s.db, uid, None, None).await;
    let camps = query_campaigns(&s.db, uid).await;
    let contents = content_studio::list_contents(&s.db, uid, &content_studio::ContentFilters::default())
        .await
        .unwrap_or_default();
    let filters = json!({
        "type": q.r#type.unwrap_or_default(),
        "category_id": q.category_id.unwrap_or_default(),
        "product_id": q.product_id.unwrap_or_default(),
        "campaign_id": q.campaign_id.unwrap_or_default(),
    });
    Ok(frontend_studio::page_assets(
        &assets,
        &cats,
        &prods,
        &camps,
        &contents,
        &filters,
        raw.as_deref(),
    ))
}

async fn asset_upload(
    State(s): State<AppState>,
    cookies: Cookies,
    mut mp: Multipart,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let mut filename = String::new();
    let mut mime = String::new();
    let mut bytes = Vec::new();
    let mut category_tag: Option<String> = None;
    let mut product_category_id: Option<i64> = None;
    let mut affiliate_product_id: Option<i64> = None;
    let mut campaign_id: Option<i64> = None;
    let mut generated_content_id: Option<i64> = None;

    while let Ok(Some(field)) = mp.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            filename = field.file_name().unwrap_or("upload.bin").to_string();
            mime = field
                .content_type()
                .unwrap_or("application/octet-stream")
                .to_string();
            if let Ok(data) = field.bytes().await {
                bytes = data.to_vec();
            }
        } else if let Ok(txt) = field.text().await {
            let v = txt.trim();
            match name.as_str() {
                "category_tag" if !v.is_empty() => category_tag = Some(v.to_string()),
                "product_category_id" => product_category_id = v.parse::<i64>().ok().filter(|&n| n > 0),
                "affiliate_product_id" => affiliate_product_id = v.parse::<i64>().ok().filter(|&n| n > 0),
                "campaign_id" => campaign_id = v.parse::<i64>().ok().filter(|&n| n > 0),
                "generated_content_id" => generated_content_id = v.parse::<i64>().ok().filter(|&n| n > 0),
                _ => {}
            }
        }
    }

    if bytes.is_empty() {
        return redirect_flash("/content/assets", "error", "File kosong atau gagal diunggah.");
    }
    match content_studio::upload_asset_file(
        &s.db,
        uid,
        &filename,
        &mime,
        &bytes,
        category_tag.as_deref(),
        generated_content_id,
        affiliate_product_id,
        campaign_id,
        product_category_id,
    )
    .await
    {
        Ok(_) => redirect_flash("/content/assets", "saved", "Aset berhasil diunggah."),
        Err(e) => redirect_err("/content/assets", e),
    }
}

async fn asset_preview(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let uid = require_user(&cookies, &s.db).await?;
    let row = sqlx::query(
        "SELECT file_path, mime_type FROM media_assets WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(uid)
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(|| AppError::NotFound("media_asset".into()))?;
    let file_path: String = row.try_get("file_path")?;
    let mime: String = row
        .try_get::<Option<String>, _>("mime_type")
        .ok()
        .flatten()
        .unwrap_or_else(|| "application/octet-stream".into());
    let full = services::storage_path(&file_path);
    let data = tokio::fs::read(&full)
        .await
        .map_err(|_| AppError::NotFound("asset file".into()))?;
    Ok(([(header::CONTENT_TYPE, mime)], Body::from(data)).into_response())
}

#[derive(Deserialize)]
struct AssetUpdateForm {
    asset_id: i64,
    display_order: i32,
    product_category_id: Option<String>,
    affiliate_product_id: Option<String>,
    generated_content_id: Option<String>,
}

async fn asset_update(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<AssetUpdateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cat_id = f.product_category_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0);
    let prod_id = f.affiliate_product_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0);
    let cont_id = f.generated_content_id.as_deref().and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0);
    let _ = sqlx::query(
        "UPDATE media_assets SET display_order=$3, product_category_id=$4, affiliate_product_id=$5, generated_content_id=$6, updated_at=now() WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(f.asset_id)
    .bind(uid)
    .bind(f.display_order.clamp(1, 999))
    .bind(cat_id)
    .bind(prod_id)
    .bind(cont_id)
    .execute(&s.db)
    .await;
    redirect_flash("/content/assets", "saved", "Aset berhasil diperbarui.")
}

#[derive(Deserialize)]
struct AssetDeleteForm {
    asset_id: i64,
}

async fn asset_delete(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<AssetDeleteForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = sqlx::query(
        "UPDATE media_assets SET deleted_at=now() WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(f.asset_id)
    .bind(uid)
    .execute(&s.db)
    .await;
    redirect_flash("/content/assets", "saved", "Aset dihapus.")
}

// ---------------------------------------------------------------------------
// Video Editor & Rendering
// ---------------------------------------------------------------------------

async fn editor_page(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(content_id): Path<i64>,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let project_id = match content_studio::get_or_create_video_project(&s.db, uid, content_id).await {
        Ok(id) => id,
        Err(_) => return Err(redirect_flash("/content", "error", "Konten tidak ditemukan.")),
    };
    let content = content_studio::list_contents(&s.db, uid, &content_studio::ContentFilters::default())
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|c| c["id"].as_i64() == Some(content_id))
        .unwrap_or_else(|| json!({ "id": content_id }));

    let vp_row = sqlx::query(
        "SELECT id, title, template_slug, composition_id, visual_theme_preset, cta_text, \
         voiceover_asset_id, bg_music_asset_id, voiceover_volume::float8 AS voiceover_volume, \
         bg_music_volume::float8 AS bg_music_volume, subtitle_enabled, subtitle_style, \
         output_video_path, status, duration_seconds::float8 AS duration_seconds \
         FROM video_projects WHERE id=$1 AND user_id=$2",
    )
    .bind(project_id)
    .bind(uid)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten();

    let project = if let Some(r) = vp_row {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(project_id),
            "title": opt_str_col(&r, "title").unwrap_or_default(),
            "template_slug": opt_str_col(&r, "template_slug").unwrap_or_else(|| "product_showcase".into()),
            "composition_id": opt_str_col(&r, "composition_id").unwrap_or_else(|| "ProductShowcase".into()),
            "visual_theme_preset": opt_str_col(&r, "visual_theme_preset").unwrap_or_else(|| "neutral_studio".into()),
            "cta_text": opt_str_col(&r, "cta_text").unwrap_or_default(),
            "voiceover_asset_id": r.try_get::<Option<i64>, _>("voiceover_asset_id").ok().flatten(),
            "bg_music_asset_id": r.try_get::<Option<i64>, _>("bg_music_asset_id").ok().flatten(),
            "voiceover_volume": r.try_get::<Option<f64>, _>("voiceover_volume").ok().flatten().unwrap_or(1.0).to_string(),
            "bg_music_volume": r.try_get::<Option<f64>, _>("bg_music_volume").ok().flatten().unwrap_or(0.15).to_string(),
            "subtitle_enabled": r.try_get::<bool, _>("subtitle_enabled").unwrap_or(true),
            "subtitle_style": r.try_get::<Option<Value>, _>("subtitle_style").ok().flatten().unwrap_or_else(|| json!({})),
            "output_video_path": opt_str_col(&r, "output_video_path"),
            "status": opt_str_col(&r, "status").unwrap_or_else(|| "draft".into()),
            "duration_seconds": r.try_get::<Option<f64>, _>("duration_seconds").ok().flatten().unwrap_or(30.0),
        })
    } else {
        json!({ "id": project_id })
    };

    let scenes: Vec<Value> = sqlx::query(
        "SELECT id, title, duration_seconds::float8 AS duration_seconds, media_asset_id, motion_effect, transition_type, overlay_text \
         FROM video_scenes WHERE video_project_id=$1 ORDER BY scene_order ASC, id ASC",
    )
    .bind(project_id)
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "title": opt_str_col(&r, "title").unwrap_or_default(),
            "duration_seconds": r.try_get::<Option<f64>, _>("duration_seconds").ok().flatten().unwrap_or(3.0),
            "media_asset_id": r.try_get::<Option<i64>, _>("media_asset_id").ok().flatten(),
            "motion_effect": opt_str_col(&r, "motion_effect").unwrap_or_else(|| "zoom_in".into()),
            "transition_type": opt_str_col(&r, "transition_type").unwrap_or_else(|| "fade".into()),
            "overlay_text": opt_str_col(&r, "overlay_text").unwrap_or_default(),
        })
    })
    .collect();

    let subtitles: Vec<Value> = sqlx::query(
        "SELECT id, start_seconds::float8 AS start_seconds, end_seconds::float8 AS end_seconds, text, timing_source \
         FROM subtitle_segments WHERE video_project_id=$1 ORDER BY segment_order ASC, id ASC",
    )
    .bind(project_id)
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "start_seconds": r.try_get::<Option<f64>, _>("start_seconds").ok().flatten().unwrap_or(0.0),
            "end_seconds": r.try_get::<Option<f64>, _>("end_seconds").ok().flatten().unwrap_or(2.0),
            "text": r.try_get::<String, _>("text").unwrap_or_default(),
            "timing_source": opt_str_col(&r, "timing_source").unwrap_or_else(|| "estimasi".into()),
        })
    })
    .collect();

    let latest_job = sqlx::query(
        "SELECT id, status, progress_percent, stage, error_message \
         FROM video_render_jobs WHERE video_project_id=$1 ORDER BY id DESC LIMIT 1",
    )
    .bind(project_id)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "status": opt_str_col(&r, "status").unwrap_or_else(|| "draft".into()),
            "progress_percent": r.try_get::<i32, _>("progress_percent").unwrap_or(0),
            "stage": opt_str_col(&r, "stage").unwrap_or_default(),
            "error_message": opt_str_col(&r, "error_message").unwrap_or_default(),
        })
    });

    let assets = content_studio::list_assets(&s.db, uid).await.unwrap_or_default();
    Ok(frontend_studio::page_editor(
        &content,
        &project,
        &scenes,
        &assets,
        &subtitles,
        latest_job.as_ref(),
        raw.as_deref(),
    ))
}

async fn editor_save(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(content_id): Path<i64>,
    body: String,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let back = format!("/content/{content_id}/editor");
    let project_id = match content_studio::get_or_create_video_project(&s.db, uid, content_id).await {
        Ok(id) => id,
        Err(e) => return redirect_err(&back, e),
    };

    let pairs = parse_form_pairs(&body);
    let get_one = |name: &str| -> Option<String> {
        pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
    };
    let get_all = |name: &str| -> Vec<String> {
        pairs.iter().filter(|(k, _)| k == name).map(|(_, v)| v.clone()).collect()
    };

    let title = get_one("title").unwrap_or_else(|| "Video Project".into());
    let template_slug = get_one("template_slug").unwrap_or_else(|| "product_showcase".into());
    let composition_id = template_slug_to_composition(&template_slug);
    let theme_preset = get_one("visual_theme_preset").unwrap_or_else(|| "neutral_studio".into());
    let cta_text = get_one("cta_text").unwrap_or_default();
    let vo_vol = get_one("voiceover_volume").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
    let bg_vol = get_one("bg_music_volume").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.15);
    let bg_asset_id = get_one("bg_music_asset_id").and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0);
    let sub_enabled = get_one("subtitle_enabled").map(|v| v == "true" || v == "1" || v == "on").unwrap_or(false);
    let sub_style = json!({
        "position": get_one("subtitle_position").unwrap_or_else(|| "bottom".into()),
        "fontSize": get_one("subtitle_font_size").and_then(|v| v.parse::<i64>().ok()).unwrap_or(44),
        "highlightColor": get_one("subtitle_highlight_color").unwrap_or_else(|| "#38BDF8".into()),
    });

    let sc_titles = get_all("scene_title");
    let sc_durs = get_all("scene_duration");
    let sc_media = get_all("scene_media");
    let sc_motions = get_all("scene_motion");
    let sc_trans = get_all("scene_transition");
    let sc_overlays = get_all("scene_overlay");
    let scenes: Vec<Value> = (0..sc_titles.len())
        .map(|i| {
            json!({
                "title": sc_titles.get(i).cloned().unwrap_or_default(),
                "duration_seconds": sc_durs.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(3.0),
                "media_asset_id": sc_media.get(i).and_then(|v| v.trim().parse::<i64>().ok()).filter(|&n| n > 0),
                "motion_effect": sc_motions.get(i).cloned().unwrap_or_else(|| "zoom_in".into()),
                "transition_type": sc_trans.get(i).cloned().unwrap_or_else(|| "fade".into()),
                "overlay_text": sc_overlays.get(i).cloned().unwrap_or_default(),
            })
        })
        .collect();

    let sub_starts = get_all("sub_start");
    let sub_ends = get_all("sub_end");
    let sub_texts = get_all("sub_text");
    let subtitles: Vec<Value> = (0..sub_texts.len())
        .filter_map(|i| {
            let txt = sub_texts.get(i)?.trim().to_string();
            if txt.is_empty() {
                return None;
            }
            Some(json!({
                "start_seconds": sub_starts.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0),
                "end_seconds": sub_ends.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(2.0),
                "text": txt,
            }))
        })
        .collect();

    match content_studio::save_editor_draft_full(
        &s.db,
        uid,
        project_id,
        &title,
        &template_slug,
        composition_id,
        &theme_preset,
        &cta_text,
        Value::Array(scenes),
        Value::Array(subtitles),
        None,
        bg_asset_id,
        vo_vol,
        bg_vol,
        sub_enabled,
        sub_style,
    )
    .await
    {
        Ok(_) => redirect_flash(&back, "saved", "Perubahan editor video berhasil disimpan."),
        Err(e) => redirect_err(&back, e),
    }
}

async fn video_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let jobs: Vec<Value> = sqlx::query(
        "SELECT rj.id, rj.video_project_id, vp.generated_content_id, vp.title AS project_title, \
         rj.status, rj.progress_percent, rj.stage, rj.error_message \
         FROM video_render_jobs rj \
         JOIN video_projects vp ON vp.id = rj.video_project_id \
         WHERE vp.user_id=$1 AND vp.deleted_at IS NULL \
         ORDER BY rj.id DESC LIMIT 50",
    )
    .bind(uid)
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "video_project_id": r.try_get::<i64, _>("video_project_id").unwrap_or(0),
            "generated_content_id": r.try_get::<i64, _>("generated_content_id").unwrap_or(0),
            "project_title": opt_str_col(&r, "project_title").unwrap_or_default(),
            "status": opt_str_col(&r, "status").unwrap_or_else(|| "queued".into()),
            "progress_percent": r.try_get::<i32, _>("progress_percent").unwrap_or(0),
            "stage": opt_str_col(&r, "stage").unwrap_or_default(),
            "error_message": opt_str_col(&r, "error_message").unwrap_or_default(),
        })
    })
    .collect();
    let readiness = video::check_readiness(&s.cfg);
    Ok(frontend_studio::page_video(&jobs, &readiness, raw.as_deref()))
}

async fn spawn_render_job(s: &AppState, project_id: i64) -> AppResult<i64> {
    let idem = format!("render-{}-{}", project_id, chrono::Utc::now().timestamp_millis());
    let job_id = video::dispatch_render(&s.db, project_id, &idem).await?;
    let ctx = video::RenderCtx {
        pool: Arc::new(s.db.clone()),
        cfg: Arc::new(s.cfg.clone()),
        storage_dir: PathBuf::from("storage/app"),
    };
    tokio::spawn(async move {
        video::run_render_pipeline(ctx, job_id).await;
    });
    Ok(job_id)
}

async fn video_render_start(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(project_id): Path<i64>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if let Err(e) = security::can_view_project(&s.db, uid, project_id).await {
        return redirect_err("/video", e);
    }
    let cid = sqlx::query_scalar::<_, i64>("SELECT generated_content_id FROM video_projects WHERE id=$1")
        .bind(project_id)
        .fetch_optional(&s.db)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let back = if cid > 0 { format!("/content/{cid}/editor") } else { "/video".into() };
    match spawn_render_job(&s, project_id).await {
        Ok(jid) => redirect_flash(&back, "saved", &format!("Render job #{jid} dimulai di latar belakang.")),
        Err(e) => redirect_err(&back, e),
    }
}

async fn video_render_status(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(project_id): Path<i64>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    security::can_view_project(&s.db, uid, project_id).await?;
    let row = sqlx::query(
        "SELECT id, status, progress_percent, stage, error_message \
         FROM video_render_jobs WHERE video_project_id=$1 ORDER BY id DESC LIMIT 1",
    )
    .bind(project_id)
    .fetch_optional(&s.db)
    .await?;
    let job = row.map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "status": opt_str_col(&r, "status").unwrap_or_default(),
            "progress_percent": r.try_get::<i32, _>("progress_percent").unwrap_or(0),
            "stage": opt_str_col(&r, "stage").unwrap_or_default(),
            "error_message": opt_str_col(&r, "error_message").unwrap_or_default(),
        })
    });
    Ok(Json(json!({ "ok": true, "job": job })))
}

async fn serve_project_file(
    s: &AppState,
    cookies: &Cookies,
    project_id: i64,
    col: &str,
    content_type: &str,
    attachment_name: Option<String>,
) -> AppResult<Response> {
    let uid = require_user(cookies, &s.db).await?;
    let (rel_path, _mime) = content_studio::stream_info(&s.db, uid, project_id).await?;
    let path = if col == "thumbnail_path" {
        sqlx::query_scalar::<_, Option<String>>("SELECT thumbnail_path FROM video_projects WHERE id=$1 AND user_id=$2")
            .bind(project_id)
            .bind(uid)
            .fetch_optional(&s.db)
            .await?
            .flatten()
            .ok_or_else(|| AppError::NotFound("thumbnail".into()))?
    } else {
        rel_path
    };
    let data = tokio::fs::read(services::storage_path(&path))
        .await
        .map_err(|_| AppError::NotFound("video output".into()))?;
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type);
    if let Some(fname) = attachment_name {
        builder = builder.header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{fname}\""),
        );
    }
    Ok(builder
        .body(Body::from(data))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()))
}

async fn video_stream(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(project_id): Path<i64>,
) -> AppResult<Response> {
    serve_project_file(&s, &cookies, project_id, "output_video_path", "video/mp4", None).await
}

async fn video_export(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(project_id): Path<i64>,
) -> AppResult<Response> {
    let fname = format!("avia-video-{project_id}.mp4");
    serve_project_file(&s, &cookies, project_id, "output_video_path", "video/mp4", Some(fname)).await
}

async fn video_thumbnail(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(project_id): Path<i64>,
) -> AppResult<Response> {
    serve_project_file(&s, &cookies, project_id, "thumbnail_path", "image/jpeg", None).await
}

#[derive(Deserialize)]
struct JobIdForm {
    job_id: i64,
}

async fn video_render_retry(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<JobIdForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let pid = sqlx::query_scalar::<_, i64>(
        "SELECT rj.video_project_id FROM video_render_jobs rj JOIN video_projects vp ON vp.id=rj.video_project_id WHERE rj.id=$1 AND vp.user_id=$2",
    )
    .bind(f.job_id)
    .bind(uid)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten();
    match pid {
        Some(project_id) => match spawn_render_job(&s, project_id).await {
            Ok(new_id) => redirect_flash("/video", "saved", &format!("Render job baru #{new_id} dijalankan.")),
            Err(e) => redirect_err("/video", e),
        },
        None => redirect_flash("/video", "error", "Render job tidak ditemukan."),
    }
}

async fn video_render_cancel(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<JobIdForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = sqlx::query(
        "UPDATE video_render_jobs rj SET status='cancelled', stage='Dibatalkan oleh user', cancelled_at=now(), completed_at=now(), updated_at=now() \
         FROM video_projects vp WHERE rj.video_project_id=vp.id AND rj.id=$1 AND vp.user_id=$2",
    )
    .bind(f.job_id)
    .bind(uid)
    .execute(&s.db)
    .await;
    redirect_flash("/video", "saved", &format!("Render job #{} dibatalkan.", f.job_id))
}

#[derive(Deserialize)]
struct RegenSubsForm {
    project_id: i64,
}

async fn video_regenerate_subtitles(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<RegenSubsForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cid = sqlx::query_scalar::<_, i64>("SELECT generated_content_id FROM video_projects WHERE id=$1 AND user_id=$2")
        .bind(f.project_id)
        .bind(uid)
        .fetch_optional(&s.db)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let back = if cid > 0 { format!("/content/{cid}/editor") } else { "/video".into() };
    match video::regenerate_subtitles(&s.db, f.project_id, uid, None).await {
        Ok((n, _)) => redirect_flash(&back, "saved", &format!("{n} segmen subtitle diperbarui otomatis dari naskah.")),
        Err(e) => redirect_err(&back, e),
    }
}

// ---------------------------------------------------------------------------
// Settings: AI Providers
// ---------------------------------------------------------------------------

async fn settings_ai_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let def_prov = ai_core::default_provider_slug(&s.db, &s.cfg).await;
    let fallback_on = ai_core::is_fallback_enabled(&s.db, &s.cfg).await;

    let provider_card = |slug: &'static str, def_url: &'static str| {
        let db = s.db.clone();
        async move {
            let rec = ai_core::get_provider_record(&db, slug).await.ok();
            let extra_url: Option<String> = sqlx::query_scalar("SELECT base_url FROM ai_providers WHERE slug=$1 LIMIT 1")
                .bind(slug)
                .fetch_optional(&db)
                .await
                .ok()
                .flatten();
            let base_url = extra_url
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| def_url.into());

            let (id, status, mask, settings) = if let Some(ref r) = rec {
                let m = r
                    .api_key
                    .as_deref()
                    .map(|k| {
                        let head: String = k.chars().take(6).collect();
                        format!("{head}****")
                    })
                    .unwrap_or_else(|| "-".into());
                (
                    r.provider.id,
                    r.provider.connection_status.clone().unwrap_or_else(|| "not_configured".into()),
                    m,
                    r.provider.settings.clone().unwrap_or(json!({})),
                )
            } else {
                (0, "not_configured".into(), "-".into(), json!({}))
            };
            let timeout = settings["timeout"].as_i64().unwrap_or(30);
            let meta = json!({ "test_history": settings["test_history"] });
            let def_model: Option<String> = if id > 0 {
                sqlx::query_scalar("SELECT model_id FROM ai_model_configurations WHERE ai_provider_id=$1 AND is_default LIMIT 1")
                    .bind(id)
                    .fetch_optional(&db)
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            let fb_model: Option<String> = if id > 0 {
                sqlx::query_scalar("SELECT model_id FROM ai_model_configurations WHERE ai_provider_id=$1 AND is_fallback LIMIT 1")
                    .bind(id)
                    .fetch_optional(&db)
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            json!({
                "connection_status": status,
                "base_url": base_url,
                "timeout": timeout,
                "masked_key": mask,
                "default_model": def_model,
                "fallback_model": fb_model,
                "temperature": settings["temperature"].as_f64().unwrap_or(0.7),
                "max_output_tokens": settings["max_output_tokens"].as_i64().unwrap_or(2048),
                "max_retries": settings["max_retries"].as_i64().unwrap_or(1),
                "test_history": meta["test_history"],
            })
        }
    };

    let or_card = provider_card("openrouter", "https://openrouter.ai/api/v1").await;
    let gem_card = provider_card("google_gemini", "https://generativelanguage.googleapis.com/v1beta").await;
    let active_tab = if raw.as_deref().unwrap_or("").contains("tab=google_gemini") {
        "google_gemini"
    } else if raw.as_deref().unwrap_or("").contains("tab=openrouter") {
        "openrouter"
    } else {
        def_prov.as_str()
    };

    let payload = json!({
        "default_provider": def_prov,
        "fallback_enabled": fallback_on,
        "active_tab": active_tab,
        "openrouter": or_card,
        "google_gemini": gem_card,
    });
    Ok(frontend::page_settings_ai(&payload, raw.as_deref()))
}

#[derive(Deserialize)]
struct AiRoutingForm {
    default_provider: String,
    fallback_enabled: Option<String>,
}

async fn settings_ai_routing(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<AiRoutingForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let slug = if f.default_provider == "google_gemini" { "google_gemini" } else { "openrouter" };
    let fb = if f.fallback_enabled.is_some() { "true" } else { "false" };
    let _ = sqlx::query("UPDATE ai_providers SET is_default=(slug=$1), updated_at=now()")
        .bind(slug)
        .execute(&s.db)
        .await;
    let _ = set_app_setting(&s.db, "ai.default_provider", slug, "ai").await;
    let _ = set_app_setting(&s.db, "ai.fallback_enabled", fb, "ai").await;
    activity_logs::log(&s.db, Some(uid), "ai", "update_routing", &format!("Default AI -> {slug}, fallback={fb}"), "info", None).await;
    redirect_flash("/settings/ai-providers", "saved", "Routing AI berhasil diperbarui.")
}

#[derive(Deserialize)]
struct OpenRouterForm {
    api_key: Option<String>,
    base_url: String,
    timeout: Option<i32>,
}

async fn settings_openrouter(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<OpenRouterForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let timeout = f.timeout.unwrap_or(30).clamp(5, 120);
    if let Some(k) = f.api_key.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        let app_key = std::env::var("APP_KEY").unwrap_or_default();
        let enc = encrypt(&key_from_app_key(&app_key), k);
        let _ = sqlx::query(
            "UPDATE ai_providers SET api_key_encrypted=$1, base_url=$2, settings=jsonb_set(COALESCE(settings,'{}'::jsonb),'{timeout}',to_jsonb($3::int)), connection_status='configured_untested', is_active=true, updated_at=now() WHERE slug='openrouter'",
        )
        .bind(enc)
        .bind(f.base_url.trim())
        .bind(timeout)
        .execute(&s.db)
        .await;
    } else {
        let _ = sqlx::query(
            "UPDATE ai_providers SET base_url=$1, settings=jsonb_set(COALESCE(settings,'{}'::jsonb),'{timeout}',to_jsonb($2::int)), updated_at=now() WHERE slug='openrouter'",
        )
        .bind(f.base_url.trim())
        .bind(timeout)
        .execute(&s.db)
        .await;
    }
    activity_logs::log(&s.db, Some(uid), "ai", "save_openrouter", "Konfigurasi OpenRouter disimpan.", "info", None).await;
    redirect_flash("/settings/ai-providers?tab=openrouter", "saved", "Pengaturan OpenRouter tersimpan.")
}

#[derive(Deserialize)]
struct GeminiForm {
    api_key: Option<String>,
    base_url: String,
    temperature: Option<f64>,
    max_output_tokens: Option<i64>,
    timeout: Option<i32>,
    max_retries: Option<i64>,
}

async fn settings_gemini(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<GeminiForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let timeout = f.timeout.unwrap_or(30).clamp(5, 120);
    let settings = json!({
        "temperature": f.temperature.unwrap_or(0.7).clamp(0.0, 2.0),
        "max_output_tokens": f.max_output_tokens.unwrap_or(2048).clamp(128, 65536),
        "max_retries": f.max_retries.unwrap_or(1).clamp(0, 2),
        "timeout": timeout,
    });
    if let Some(k) = f.api_key.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        let app_key = std::env::var("APP_KEY").unwrap_or_default();
        let enc = encrypt(&key_from_app_key(&app_key), k);
        let _ = sqlx::query(
            "UPDATE ai_providers SET api_key_encrypted=$1, base_url=$2, settings=COALESCE(settings,'{}'::jsonb) || $3::jsonb, connection_status='configured_untested', is_active=true, updated_at=now() WHERE slug='google_gemini'",
        )
        .bind(enc)
        .bind(f.base_url.trim())
        .bind(&settings)
        .execute(&s.db)
        .await;
    } else {
        let _ = sqlx::query(
            "UPDATE ai_providers SET base_url=$1, settings=COALESCE(settings,'{}'::jsonb) || $2::jsonb, updated_at=now() WHERE slug='google_gemini'",
        )
        .bind(f.base_url.trim())
        .bind(&settings)
        .execute(&s.db)
        .await;
    }
    activity_logs::log(&s.db, Some(uid), "ai", "save_gemini", "Konfigurasi Google Gemini disimpan.", "info", None).await;
    redirect_flash("/settings/ai-providers?tab=google_gemini", "saved", "Pengaturan Google Gemini tersimpan.")
}

#[derive(Deserialize)]
struct ProviderForm {
    provider: String,
}

async fn settings_ai_delete_key(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<ProviderForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = sqlx::query(
        "UPDATE ai_providers SET api_key_encrypted=NULL, connection_status='not_configured', last_error=NULL, updated_at=now() WHERE slug=$1",
    )
    .bind(f.provider.trim())
    .execute(&s.db)
    .await;
    activity_logs::log(&s.db, Some(uid), "ai", "delete_key", &format!("Hapus API key {}", f.provider), "info", None).await;
    redirect_flash(&format!("/settings/ai-providers?tab={}", f.provider.trim()), "saved", "API key dihapus.")
}

async fn settings_ai_test(
    State(s): State<AppState>,
    cookies: Cookies,
    headers: HeaderMap,
    Form(f): Form<ProviderForm>,
) -> Response {
    let uid = match require_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(_) => return (StatusCode::UNAUTHORIZED, Json(json!({ "ok": false, "message": "Unauthorized" }))).into_response(),
    };
    match ai_core::test_connection(&s.db, &s.cfg, Some(uid), f.provider.trim()).await {
        Ok(res) => {
            if wants_json(&headers) {
                Json(res).into_response()
            } else {
                let msg = res["message"].as_str().unwrap_or("Tes koneksi selesai.");
                let k = if res["ok"].as_bool().unwrap_or(false) { "saved" } else { "error" };
                redirect_flash(&format!("/settings/ai-providers?tab={}", f.provider.trim()), k, msg).into_response()
            }
        }
        Err(e) => {
            if wants_json(&headers) {
                Json(json!({ "ok": false, "message": e.to_string() })).into_response()
            } else {
                redirect_err("/settings/ai-providers", e).into_response()
            }
        }
    }
}

#[derive(Deserialize)]
struct AiModelsQuery {
    provider: String,
    search: Option<String>,
    tier: Option<String>,
    only_generate_content: Option<String>,
}

async fn settings_ai_models(
    State(s): State<AppState>,
    cookies: Cookies,
    Query(q): Query<AiModelsQuery>,
) -> Json<Value> {
    if require_user(&cookies, &s.db).await.is_err() {
        return Json(json!({ "ok": false, "message": "Unauthorized" }));
    }
    let only_gen = !matches!(q.only_generate_content.as_deref(), Some("0" | "false"));
    match ai_core::list_models(
        &s.db,
        &s.cfg,
        &q.provider,
        q.search.as_deref().unwrap_or(""),
        q.tier.as_deref().unwrap_or("all"),
        only_gen,
    )
    .await
    {
        Ok(v) => Json(v),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string(), "models": [] })),
    }
}

#[derive(Deserialize)]
struct SelectModelForm {
    provider: String,
    model_id: String,
    role_type: Option<String>,
}

async fn settings_ai_select_model(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<SelectModelForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Ok(rec) = ai_core::get_provider_record(&s.db, f.provider.trim()).await else {
        return redirect_flash("/settings/ai-providers", "error", "Provider AI tidak ditemukan.");
    };
    let pid = rec.provider.id;
    let is_fallback = f.role_type.as_deref() == Some("fallback");
    if is_fallback {
        let _ = sqlx::query("UPDATE ai_model_configurations SET is_fallback=false WHERE ai_provider_id=$1")
            .bind(pid)
            .execute(&s.db)
            .await;
        let upd = sqlx::query(
            "UPDATE ai_model_configurations SET is_fallback=true, is_active=true, updated_at=now() WHERE ai_provider_id=$1 AND model_id=$2",
        )
        .bind(pid)
        .bind(f.model_id.trim())
        .execute(&s.db)
        .await;
        if upd.map(|r| r.rows_affected()).unwrap_or(0) == 0 {
            let _ = sqlx::query(
                "INSERT INTO ai_model_configurations (ai_provider_id, model_id, display_name, task_role, is_free, is_default, is_fallback, is_active) \
                 VALUES ($1,$2,$2,'general',false,false,true,true)",
            )
            .bind(pid)
            .bind(f.model_id.trim())
            .execute(&s.db)
            .await;
        }
    } else {
        let _ = sqlx::query("UPDATE ai_model_configurations SET is_default=false WHERE ai_provider_id=$1")
            .bind(pid)
            .execute(&s.db)
            .await;
        let upd = sqlx::query(
            "UPDATE ai_model_configurations SET is_default=true, is_active=true, updated_at=now() WHERE ai_provider_id=$1 AND model_id=$2",
        )
        .bind(pid)
        .bind(f.model_id.trim())
        .execute(&s.db)
        .await;
        if upd.map(|r| r.rows_affected()).unwrap_or(0) == 0 {
            let _ = sqlx::query(
                "INSERT INTO ai_model_configurations (ai_provider_id, model_id, display_name, task_role, is_free, is_default, is_fallback, is_active) \
                 VALUES ($1,$2,$2,'general',false,true,false,true)",
            )
            .bind(pid)
            .bind(f.model_id.trim())
            .execute(&s.db)
            .await;
        }
    }
    activity_logs::log(&s.db, Some(uid), "ai", "select_model", &format!("{}: {} ({})", f.provider, f.model_id, if is_fallback { "fallback" } else { "default" }), "info", None).await;
    redirect_flash(
        &format!("/settings/ai-providers?tab={}", f.provider.trim()),
        "saved",
        &format!("Model {} diubah ke {}.", if is_fallback { "cadangan" } else { "default" }, f.model_id.trim()),
    )
}

// ---------------------------------------------------------------------------
// Settings: TTS & General
// ---------------------------------------------------------------------------

async fn settings_tts_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let view = tts::get_tts_settings_view(&s.db, &s.cfg)
        .await
        .unwrap_or_else(|_| json!({}));
    let tab = if raw.as_deref().unwrap_or("").contains("tab=google_cloud_tts") {
        "google_cloud_tts"
    } else if raw.as_deref().unwrap_or("").contains("tab=google_gemini_tts") {
        "google_gemini_tts"
    } else {
        view["default_provider"].as_str().unwrap_or("google_gemini_tts")
    };
    Ok(frontend::page_settings_tts(&view, tab, raw.as_deref()))
}

#[derive(Deserialize)]
struct TtsProviderForm {
    default_tts_provider: String,
}

async fn settings_tts_provider(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<TtsProviderForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let val = if f.default_tts_provider == "google_cloud_tts" {
        "google_cloud_tts"
    } else {
        "google_gemini_tts"
    };
    let _ = set_app_setting(&s.db, "tts.default_provider", val, "tts").await;
    let _ = sqlx::query("UPDATE voice_profiles SET is_default=(provider_slug=$1), updated_at=now()")
        .bind(val)
        .execute(&s.db)
        .await;
    activity_logs::log(&s.db, Some(uid), "tts", "switch_provider", &format!("Default TTS -> {val}"), "info", None).await;
    redirect_flash("/settings/tts", "saved", &format!("Provider TTS utama diatur ke {val}."))
}

#[derive(Deserialize)]
struct TtsGeminiForm {
    model_id: String,
    voice_id: String,
    pace_preset: String,
    style_instruction: Option<String>,
}

async fn settings_tts_gemini(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<TtsGeminiForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match tts::save_gemini_tts_settings(
        &s.db,
        &s.cfg,
        uid,
        f.model_id.trim(),
        f.voice_id.trim(),
        f.pace_preset.trim(),
        f.style_instruction.as_deref().unwrap_or(""),
    )
    .await
    {
        Ok(_) => redirect_flash("/settings/tts?tab=google_gemini_tts", "saved", "Pengaturan Gemini TTS disimpan."),
        Err(e) => redirect_err("/settings/tts?tab=google_gemini_tts", e),
    }
}

async fn settings_tts_gemini_test(State(s): State<AppState>, cookies: Cookies) -> Json<Value> {
    let Ok(uid) = require_user(&cookies, &s.db).await else {
        return Json(json!({ "ok": false, "message": "Unauthorized" }));
    };
    match tts::test_connection_gemini(&s.db, &s.cfg, Some(uid)).await {
        Ok(v) => Json(v),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

#[derive(Deserialize)]
struct TtsGcForm {
    api_key: Option<String>,
    clear_credential: Option<String>,
    language_code: Option<String>,
    voice_id: Option<String>,
    gender: Option<String>,
    speaking_rate: Option<f64>,
    pitch: Option<f64>,
    volume_gain_db: Option<f64>,
}

async fn settings_tts_gc(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<TtsGcForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match tts::save_google_cloud_settings(
        &s.db,
        &s.cfg,
        uid,
        f.api_key.as_deref(),
        f.clear_credential.is_some(),
        f.language_code.as_deref().unwrap_or("id-ID"),
        f.voice_id.as_deref(),
        f.gender.as_deref(),
        f.speaking_rate.unwrap_or(1.0),
        f.pitch.unwrap_or(0.0),
        f.volume_gain_db.unwrap_or(0.0),
    )
    .await
    {
        Ok(_) => redirect_flash("/settings/tts?tab=google_cloud_tts", "saved", "Pengaturan Google Cloud TTS disimpan."),
        Err(e) => redirect_err("/settings/tts?tab=google_cloud_tts", e),
    }
}

async fn settings_tts_gc_test(State(s): State<AppState>, cookies: Cookies) -> Json<Value> {
    let Ok(uid) = require_user(&cookies, &s.db).await else {
        return Json(json!({ "ok": false, "message": "Unauthorized" }));
    };
    match tts::test_connection_google_cloud(&s.db, &s.cfg, Some(uid)).await {
        Ok(v) => Json(v),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

async fn settings_tts_voices(State(s): State<AppState>, cookies: Cookies) -> Json<Value> {
    if require_user(&cookies, &s.db).await.is_err() {
        return Json(json!({ "ok": false, "message": "Unauthorized" }));
    }
    match tts::list_google_cloud_voices(&s.db, &s.cfg, "id-ID").await {
        Ok(v) => Json(v),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string(), "voices": [] })),
    }
}

#[derive(Deserialize)]
struct TtsPreviewForm {
    provider: Option<String>,
    text: String,
    voice: Option<String>,
    model: Option<String>,
    pace: Option<String>,
    style: Option<String>,
}

async fn settings_tts_preview(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<TtsPreviewForm>,
) -> Json<Value> {
    let Ok(uid) = require_user(&cookies, &s.db).await else {
        return Json(json!({ "ok": false, "message": "Unauthorized" }));
    };
    match tts::synthesize_with_options(
        &s.db,
        &s.cfg,
        Some(uid),
        &f.text,
        f.provider.as_deref(),
        f.voice.as_deref(),
        f.model.as_deref(),
        f.pace.as_deref(),
        f.style.as_deref(),
        "tts/previews",
    )
    .await
    {
        Ok(res) => {
            if let Some(p) = res["path"].as_str() {
                let _ = set_app_setting(&s.db, "tts.last_preview_path", p, "tts").await;
            }
            let bytes = res["path"]
                .as_str()
                .and_then(|p| std::fs::read(services::storage_path(p)).ok())
                .unwrap_or_default();
            let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
            Json(json!({
                "ok": true,
                "audio_base64": b64,
                "mime_type": res["mime_type"],
                "duration_seconds": res["duration_seconds"],
                "path": res["path"],
            }))
        }
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

async fn settings_tts_audio(State(s): State<AppState>, cookies: Cookies) -> AppResult<Response> {
    let _uid = require_user(&cookies, &s.db).await?;
    let rel = get_app_setting(&s.db, "tts.last_preview_path")
        .await
        .ok_or_else(|| AppError::NotFound("tts preview".into()))?;
    let data = tokio::fs::read(services::storage_path(&rel))
        .await
        .map_err(|_| AppError::NotFound("tts file".into()))?;
    let mime = if rel.ends_with(".wav") { "audio/wav" } else { "audio/mpeg" };
    Ok((
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"preview-tts.mp3\"".into()),
        ],
        Body::from(data),
    )
        .into_response())
}

async fn settings_general_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let brand_name = get_app_setting(&s.db, "brand.name")
        .await
        .unwrap_or_else(|| s.cfg.brand_name.clone());
    let op_mode = get_app_setting(&s.db, "automation.mode")
        .await
        .unwrap_or_else(|| "semi_automatic".into());
    let daily_target: i64 = get_app_setting(&s.db, "automation.daily_target")
        .await
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let hb = get_app_setting(&s.db, "system.last_heartbeat").await;
    let active_jobs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM video_render_jobs WHERE status IN ('queued','preparing','rendering','finalizing')",
    )
    .fetch_one(&s.db)
    .await
    .unwrap_or(0);
    let failed_jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM video_render_jobs WHERE status='failed'")
        .fetch_one(&s.db)
        .await
        .unwrap_or(0);

    let info = json!({
        "brand_name": brand_name,
        "tiktok_handle": s.cfg.brand_handle,
        "operational_mode": op_mode,
        "daily_target": daily_target,
        "timezone": s.cfg.timezone,
        "heartbeat": hb,
        "active_jobs": active_jobs,
        "failed_jobs": failed_jobs,
    });
    Ok(frontend::page_settings_general(&info, raw.as_deref()))
}

#[derive(Deserialize)]
struct GeneralSettingsForm {
    brand_name: String,
    operational_mode: String,
    daily_target: Option<i64>,
    timezone: Option<String>,
}

async fn settings_general_save(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<GeneralSettingsForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let mode = if f.operational_mode == "manual" { "manual" } else { "semi_automatic" };
    let daily = f.daily_target.unwrap_or(1).clamp(1, 3).to_string();
    let _ = set_app_setting(&s.db, "brand.name", f.brand_name.trim(), "general").await;
    let _ = set_app_setting(&s.db, "automation.mode", mode, "general").await;
    let _ = set_app_setting(&s.db, "automation.daily_target", &daily, "general").await;
    if let Some(tz) = f.timezone.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        let _ = set_app_setting(&s.db, "general.timezone", tz, "general").await;
    }
    activity_logs::log(&s.db, Some(uid), "settings", "save_general", "Pengaturan umum disimpan.", "info", None).await;
    redirect_flash("/settings/general", "saved", "Pengaturan umum berhasil disimpan.")
}

async fn settings_health_check(State(s): State<AppState>, cookies: Cookies) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let now_str = chrono::Utc::now().to_rfc3339();
    let _ = set_app_setting(&s.db, "system.last_heartbeat", &now_str, "system").await;
    activity_logs::log(&s.db, Some(uid), "system", "health_check", "Health check manual dijalankan.", "info", None).await;
    redirect_flash("/settings/general", "saved", "Health check selesai dan heartbeat diperbarui.")
}

// ---------------------------------------------------------------------------
// Secondary Modules: Ideas, Campaigns, Agents, Strategy, Publishing, Analytics, Logs
// ---------------------------------------------------------------------------

async fn ideas_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let ideas = query_ideas(&s.db, uid, None, false).await;
    Ok(frontend::page_ideas(&ideas, raw.as_deref()))
}

#[derive(Deserialize)]
struct IdeaCreateForm {
    title: String,
    category: String,
    content_format: String,
    marketing_angle: Option<String>,
    experience_mode: Option<String>,
    target_audience: Option<String>,
}

async fn idea_create(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<IdeaCreateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let cat_id = product_catalog::resolve(&s.db, None, Some(f.category.trim()))
        .await
        .unwrap_or(None);
    let _ = sqlx::query(
        "INSERT INTO content_ideas (user_id, product_category_id, title, category, format_type, content_format, marketing_angle, angle, experience_mode, target_audience, status, priority, estimated_duration_seconds, needs_fact_verification, saved_to_library) \
         VALUES ($1,$2,$3,$4,$5,$5,$6,$6,$7,$8,'draft',0,30,true,false)",
    )
    .bind(uid)
    .bind(cat_id)
    .bind(f.title.trim())
    .bind(f.category.trim())
    .bind(f.content_format.trim())
    .bind(f.marketing_angle.as_deref().unwrap_or("problem_solving"))
    .bind(f.experience_mode.as_deref().unwrap_or("research_based"))
    .bind(f.target_audience.as_deref().unwrap_or("Audiens TikTok Indonesia"))
    .execute(&s.db)
    .await;
    redirect_flash("/ideas", "saved", "Ide konten disimpan.")
}

async fn campaigns_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let camps = query_campaigns(&s.db, uid).await;
    Ok(frontend::page_campaigns(&camps, raw.as_deref()))
}

#[derive(Deserialize)]
struct CampaignCreateForm {
    name: String,
    objective: Option<String>,
    start_date: String,
    end_date: Option<String>,
    target_videos_per_day: Option<i32>,
}

async fn campaign_create(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<CampaignCreateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let sd = chrono::NaiveDate::parse_from_str(f.start_date.trim(), "%Y-%m-%d").ok();
    let ed = f
        .end_date
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").ok());
    let slug: String = f
        .name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let _ = sqlx::query(
        "INSERT INTO campaigns (user_id, name, slug, objective, status, start_date, end_date, target_videos_per_day) \
         VALUES ($1,$2,$3,$4,'active',$5,$6,$7)",
    )
    .bind(uid)
    .bind(f.name.trim())
    .bind(format!("{}-{}", slug.trim_matches('-'), chrono::Utc::now().timestamp()))
    .bind(f.objective.as_deref().unwrap_or(""))
    .bind(sd)
    .bind(ed)
    .bind(f.target_videos_per_day.unwrap_or(1).clamp(1, 10) as i16)
    .execute(&s.db)
    .await;
    redirect_flash("/campaigns", "saved", "Campaign berhasil dibuat.")
}

async fn agents_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let agents: Vec<Value> = sqlx::query(
        "SELECT id, name, slug, module, status, is_enabled, role_description FROM agent_configurations ORDER BY id DESC LIMIT 100",
    )
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "name": r.try_get::<String, _>("name").unwrap_or_default(),
            "slug": r.try_get::<String, _>("slug").unwrap_or_default(),
            "module": r.try_get::<String, _>("module").unwrap_or_default(),
            "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "active".into()),
            "is_enabled": r.try_get::<bool, _>("is_enabled").unwrap_or(true),
            "role_description": opt_str_col(&r, "role_description").unwrap_or_default(),
        })
    })
    .collect();
    Ok(frontend::page_agents(&agents, raw.as_deref()))
}

#[derive(Deserialize)]
struct AgentCreateForm {
    name: String,
    slug: String,
    module: String,
    status: String,
    role_description: Option<String>,
    system_prompt: Option<String>,
    is_enabled: Option<String>,
}

async fn agent_create(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<AgentCreateForm>,
) -> Redirect {
    let _uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let enabled = f.is_enabled.as_deref() != Some("false");
    let upd = sqlx::query(
        "UPDATE agent_configurations SET name=$2, module=$3, status=$4, is_enabled=$5, role_description=$6, system_prompt=$7, updated_at=now() WHERE slug=$1",
    )
    .bind(f.slug.trim())
    .bind(f.name.trim())
    .bind(f.module.trim())
    .bind(f.status.trim())
    .bind(enabled)
    .bind(f.role_description.as_deref().unwrap_or(""))
    .bind(f.system_prompt.as_deref().unwrap_or(""))
    .execute(&s.db)
    .await;
    if upd.map(|r| r.rows_affected()).unwrap_or(0) == 0 {
        let _ = sqlx::query(
            "INSERT INTO agent_configurations (name, slug, module, status, is_enabled, role_description, system_prompt) \
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(f.name.trim())
        .bind(f.slug.trim())
        .bind(f.module.trim())
        .bind(f.status.trim())
        .bind(enabled)
        .bind(f.role_description.as_deref().unwrap_or(""))
        .bind(f.system_prompt.as_deref().unwrap_or(""))
        .execute(&s.db)
        .await;
    }
    redirect_flash("/agents", "saved", "AI Agent disimpan.")
}

async fn strategy_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let pillars: Vec<Value> = sqlx::query(
        "SELECT id, name, slug, target_ratio_percent, is_active, goal, description FROM content_pillars WHERE deleted_at IS NULL ORDER BY id DESC LIMIT 100",
    )
    .fetch_all(&s.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "id": r.try_get::<i64, _>("id").unwrap_or(0),
            "name": r.try_get::<String, _>("name").unwrap_or_default(),
            "slug": r.try_get::<String, _>("slug").unwrap_or_default(),
            "target_ratio_percent": r.try_get::<i32, _>("target_ratio_percent").unwrap_or(0),
            "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
            "goal": opt_str_col(&r, "goal").unwrap_or_default(),
            "description": opt_str_col(&r, "description").unwrap_or_default(),
        })
    })
    .collect();
    Ok(frontend::page_strategy(&pillars, raw.as_deref()))
}

#[derive(Deserialize)]
struct StrategyCreateForm {
    name: String,
    slug: String,
    target_ratio_percent: i32,
    is_active: Option<String>,
    goal: Option<String>,
    description: Option<String>,
}

async fn strategy_create(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<StrategyCreateForm>,
) -> Redirect {
    let _uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let active = f.is_active.as_deref() != Some("false");
    let ratio = f.target_ratio_percent.clamp(0, 100) as i16;
    let upd = sqlx::query(
        "UPDATE content_pillars SET name=$2, target_ratio_percent=$3, is_active=$4, goal=$5, description=$6, updated_at=now() WHERE slug=$1",
    )
    .bind(f.slug.trim())
    .bind(f.name.trim())
    .bind(ratio)
    .bind(active)
    .bind(f.goal.as_deref().unwrap_or(""))
    .bind(f.description.as_deref().unwrap_or(""))
    .execute(&s.db)
    .await;
    if upd.map(|r| r.rows_affected()).unwrap_or(0) == 0 {
        let _ = sqlx::query(
            "INSERT INTO content_pillars (name, slug, target_ratio_percent, is_active, goal, description) \
             VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(f.name.trim())
        .bind(f.slug.trim())
        .bind(ratio)
        .bind(active)
        .bind(f.goal.as_deref().unwrap_or(""))
        .bind(f.description.as_deref().unwrap_or(""))
        .execute(&s.db)
        .await;
    }
    redirect_flash("/strategy", "saved", "Pilar strategi disimpan.")
}

async fn publishing_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let schedules = integrations::list_schedules(&s.db, uid).await.unwrap_or_default();
    Ok(frontend::page_publishing(&schedules, raw.as_deref()))
}

#[derive(Deserialize)]
struct ScheduleCreateForm {
    video_project_id: i64,
    scheduled_for: String,
    platform: Option<String>,
}

async fn schedule_create(
    State(s): State<AppState>,
    cookies: Cookies,
    Form(f): Form<ScheduleCreateForm>,
) -> Redirect {
    let uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let parsed = chrono::DateTime::parse_from_rfc3339(f.scheduled_for.trim())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .map_err(|_| AppError::Message("Format waktu harus ISO-8601/RFC3339, mis. 2026-11-26T09:00:00+07:00".into()));
    let dt = match parsed {
        Ok(d) => d,
        Err(e) => return redirect_err("/publishing", e),
    };
    match integrations::create_schedule(
        &s.db,
        uid,
        f.video_project_id,
        &dt.to_rfc3339(),
        &s.cfg.timezone,
        f.platform.as_deref().unwrap_or("tiktok"),
    )
    .await
    {
        Ok(_) => redirect_flash("/publishing", "saved", "Jadwal publikasi dibuat."),
        Err(e) => redirect_err("/publishing", e),
    }
}

async fn schedules_run_due(State(s): State<AppState>, cookies: Cookies) -> Redirect {
    let _uid = match require_page_user(&cookies, &s.db).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let count = integrations::run_due_schedules(&s.db).await.unwrap_or(0);
    redirect_flash("/publishing", "saved", &format!("{count} jadwal jatuh tempo diproses."))
}

async fn analytics_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let uid = require_page_user(&cookies, &s.db).await?;
    let summary = integrations::analytics_summary(&s.db, uid)
        .await
        .unwrap_or_else(|_| json!({}));
    let activities = query_activity_logs(&s.db, 20).await;
    Ok(frontend::page_analytics(&summary, &activities, raw.as_deref()))
}

async fn activity_logs_page(
    State(s): State<AppState>,
    cookies: Cookies,
    RawQuery(raw): RawQuery,
) -> Result<Html<String>, Redirect> {
    let _uid = require_page_user(&cookies, &s.db).await?;
    let logs = query_activity_logs(&s.db, 100).await;
    Ok(frontend::page_activity_logs(&logs, raw.as_deref()))
}

async fn query_activity_logs(pool: &PgPool, limit: i64) -> Vec<Value> {
    sqlx::query(
        "SELECT module, action, level, description, to_char(created_at AT TIME ZONE 'Asia/Jakarta', 'DD Mon YYYY HH24:MI:SS') || ' WIB' AS created_at \
         FROM activity_logs ORDER BY created_at DESC, id DESC LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|r| {
        json!({
            "module": r.try_get::<String, _>("module").unwrap_or_default(),
            "action": r.try_get::<String, _>("action").unwrap_or_default(),
            "level": r.try_get::<String, _>("level").unwrap_or_else(|_| "info".into()),
            "description": r.try_get::<String, _>("description").unwrap_or_default(),
            "created_at": opt_str_col(&r, "created_at").unwrap_or_default(),
        })
    })
    .collect()
}

// ---------------------------------------------------------------------------
// JSON API Routes
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ApiChatReq {
    messages: Vec<Value>,
    preferred_provider: Option<String>,
}

async fn api_ai_chat(
    State(s): State<AppState>,
    cookies: Cookies,
    Json(req): Json<ApiChatReq>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    if !security::rate_limit(&format!("ai-chat:{uid}"), 30) {
        return Err(AppError::Message("Rate limit tercapai, coba sesaat lagi.".into()));
    }
    let res = ai_core::chat_with_fallback(&s.db, &s.cfg, Some(uid), req.messages, req.preferred_provider).await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct ApiSyncModelsReq {
    provider: String,
}

async fn api_ai_models_sync(
    State(s): State<AppState>,
    cookies: Cookies,
    Json(req): Json<ApiSyncModelsReq>,
) -> AppResult<Json<Value>> {
    let _uid = require_user(&cookies, &s.db).await?;
    let count = ai_core::sync_models(&s.db, &s.cfg, &req.provider).await?;
    Ok(Json(json!({ "ok": true, "synced": count })))
}

#[derive(Deserialize)]
struct ApiTtsReq {
    text: String,
    voice: Option<String>,
    model: Option<String>,
}

async fn api_tts_synthesize(
    State(s): State<AppState>,
    cookies: Cookies,
    Json(req): Json<ApiTtsReq>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    let res = tts::synthesize(&s.db, &s.cfg, Some(uid), &req.text, req.voice.as_deref(), req.model.as_deref()).await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct ApiGenerateScriptReq {
    title: String,
    category: Option<String>,
    target_audience: Option<String>,
    narration_style: Option<String>,
    duration_seconds: Option<i64>,
    content_format: Option<String>,
    marketing_angle: Option<String>,
    experience_mode: Option<String>,
    experience_notes: Option<Value>,
    product_context: Option<String>,
    preferred_provider: Option<String>,
}

async fn api_scripts_generate(
    State(s): State<AppState>,
    cookies: Cookies,
    Json(req): Json<ApiGenerateScriptReq>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    let id = content_generation::generate_script(
        &s.db,
        uid,
        &req.title,
        req.category.as_deref().unwrap_or("Other / General"),
        req.target_audience.as_deref().unwrap_or("Audiens TikTok Indonesia"),
        req.narration_style.as_deref().unwrap_or("santai_relatable"),
        req.duration_seconds.unwrap_or(30),
        req.content_format.as_deref().unwrap_or("product_review"),
        req.marketing_angle.as_deref().unwrap_or("problem_solving"),
        req.experience_mode.as_deref().unwrap_or("research_based"),
        req.experience_notes,
        req.product_context.as_deref().unwrap_or(""),
        req.preferred_provider,
    )
    .await?;
    Ok(Json(json!({ "ok": true, "content_id": id })))
}

#[derive(Deserialize)]
struct ApiRenderReq {
    video_project_id: i64,
}

async fn api_video_render(
    State(s): State<AppState>,
    cookies: Cookies,
    Json(req): Json<ApiRenderReq>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    security::can_view_project(&s.db, uid, req.video_project_id).await?;
    let job_id = spawn_render_job(&s, req.video_project_id).await?;
    Ok(Json(json!({ "ok": true, "render_job_id": job_id })))
}

async fn api_video_render_status(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(job_id): Path<i64>,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    let row = sqlx::query(
        "SELECT rj.id, rj.video_project_id, rj.status, rj.progress_percent, rj.stage, rj.error_message \
         FROM video_render_jobs rj JOIN video_projects vp ON vp.id=rj.video_project_id \
         WHERE rj.id=$1 AND vp.user_id=$2",
    )
    .bind(job_id)
    .bind(uid)
    .fetch_optional(&s.db)
    .await?
    .ok_or_else(|| AppError::NotFound("render_job".into()))?;
    Ok(Json(json!({
        "id": row.try_get::<i64, _>("id").unwrap_or(job_id),
        "video_project_id": row.try_get::<i64, _>("video_project_id").unwrap_or(0),
        "status": opt_str_col(&row, "status").unwrap_or_default(),
        "progress_percent": row.try_get::<i32, _>("progress_percent").unwrap_or(0),
        "stage": opt_str_col(&row, "stage").unwrap_or_default(),
        "error_message": opt_str_col(&row, "error_message").unwrap_or_default(),
    })))
}

async fn api_video_progress(
    State(s): State<AppState>,
    cookies: Cookies,
    Path(id): Path<i64>,
) -> AppResult<Json<Value>> {
    api_video_render_status(State(s), cookies, Path(id)).await
}

async fn api_dashboard_overview(
    State(s): State<AppState>,
    cookies: Cookies,
) -> AppResult<Json<Value>> {
    let _uid = require_user(&cookies, &s.db).await?;
    let data = dashboard::overview_with_cfg(&s.db, &s.cfg).await?;
    Ok(Json(data))
}

async fn api_analytics_summary(
    State(s): State<AppState>,
    cookies: Cookies,
) -> AppResult<Json<Value>> {
    let uid = require_user(&cookies, &s.db).await?;
    let data = integrations::analytics_summary(&s.db, uid).await?;
    Ok(Json(data))
}

// Unused import silence guard for decrypt if only used indirectly
#[allow(dead_code)]
fn _keep_crypto_decrypt() {
    let _ = decrypt(&[0u8; 32], "");
}
