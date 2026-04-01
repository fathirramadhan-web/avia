use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::modules::activity_logs;
use crate::modules::ai_core;
use crate::modules::content_generation::{
    build_full_narration, build_script_prompt, category_guidance, honesty_rules, parse_ai_json,
    recommended_template_for_format, CONTENT_FORMATS, DURATIONS, MARKETING_ANGLES, NARRATION_STYLES,
    REGENERABLE_SECTIONS,
};
use crate::modules::dashboard::theme_tokens;
use crate::modules::video::generate_subtitles_from_text;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Default, Deserialize)]
pub struct ContentFilters {
    pub status: Option<String>,
    pub approval_status: Option<String>,
    pub category_id: Option<String>,
    pub category: Option<String>,
    pub content_format: Option<String>,
    pub template_slug: Option<String>,
    pub experience_mode: Option<String>,
    pub search: Option<String>,
    pub product_id: Option<String>,
    pub campaign_id: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}

fn trimmed(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}

enum FilterValue {
    Text(String),
    Id(i64),
}

fn opt_str(row: &PgRow, col: &str) -> Option<String> {
    row.try_get::<Option<String>, _>(col).ok().flatten()
}

fn json_val(row: &PgRow, col: &str) -> Value {
    row.try_get::<Option<Value>, _>(col)
        .ok()
        .flatten()
        .unwrap_or(Value::Null)
}

fn parse_filter_id(raw: Option<&str>, label: &str) -> AppResult<Option<i64>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s
            .parse::<i64>()
            .map(Some)
            .map_err(|_| AppError::Message(format!("{label} '{s}' bukan id yang valid."))),
        None => Ok(None),
    }
}

pub fn is_allowed_mime(mime: &str) -> bool {
    matches!(
        mime.trim().to_ascii_lowercase().as_str(),
        "image/jpeg"
            | "image/png"
            | "image/webp"
            | "video/mp4"
            | "video/quicktime"
            | "audio/mpeg"
            | "audio/mp3"
            | "audio/wav"
            | "audio/x-wav"
    )
}

pub fn inferred_asset_type(mime: &str, category_tag: Option<&str>) -> &'static str {
    if category_tag == Some("bg_music") || mime.starts_with("audio/") {
        "bg_music"
    } else if mime.starts_with("video/") {
        "video"
    } else {
        "image"
    }
}

pub fn default_extension(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/webp" => "webp",
        "video/quicktime" => "mov",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/wav" | "audio/x-wav" => "wav",
        "video/mp4" => "mp4",
        _ => "jpg",
    }
}

fn mime_for_path(path: &str) -> &'static str {
    match Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "application/octet-stream",
    }
}

fn section_column(section: &str) -> Option<&'static str> {
    match section {
        "hook" => Some("hook"),
        "opening" => Some("opening"),
        "main_narration" => Some("main_narration"),
        "supporting_explanation" => Some("supporting_explanation"),
        "closing" => Some("closing"),
        "cta" => Some("cta"),
        _ => None,
    }
}

fn numeric_text(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn array_field<'a>(v: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    v.as_array()
        .or_else(|| v.get(key).and_then(Value::as_array))
}

fn named_text(script: &Value, name: &str) -> Option<String> {
    if let Some(s) = script.get(name).and_then(Value::as_str) {
        return Some(s.to_string());
    }
    script
        .get("sections")
        .and_then(Value::as_array)?
        .iter()
        .find(|s| s.get("name").and_then(Value::as_str) == Some(name))
        .and_then(|s| s.get("text").and_then(Value::as_str))
        .map(str::to_string)
}

fn set_section(script: &mut Value, section: &str, text: &str) {
    if let Some(arr) = script.get_mut("sections").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if item.get("name").and_then(Value::as_str) == Some(section) {
                item["text"] = json!(text);
                break;
            }
        }
    }
    script[section] = json!(text);
}

fn script_from_row(row: &PgRow) -> Value {
    let meta = json_val(row, "metadata");
    let mut script = meta
        .get("script_sections")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({ "sections": [] }));
    for name in REGENERABLE_SECTIONS {
        if named_text(&script, name).is_none() {
            if let Some(text) = opt_str(row, name) {
                set_section(&mut script, name, &text);
            }
        }
    }
    script
}

async fn owned_content(pool: &PgPool, user_id: i64, id: i64) -> AppResult<PgRow> {
    sqlx::query(
        "SELECT * FROM generated_contents WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("generated_contents id={id}")))
}

fn ai_text(res: &Value) -> AppResult<String> {
    let raw = res["text"]
        .as_str()
        .ok_or_else(|| AppError::Upstream("AI tidak mengembalikan field 'text'.".into()))?;
    let parsed = parse_ai_json(raw);
    if let Some(t) = parsed.as_ref().and_then(|v| v["text"].as_str()) {
        return Ok(t.to_string());
    }
    if let Some(t) = parsed.as_ref().and_then(Value::as_str) {
        return Ok(t.to_string());
    }
    Ok(raw.trim().to_string())
}

pub async fn status_counts(pool: &PgPool, user_id: i64) -> AppResult<Value> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT status, count(*) FROM generated_contents WHERE user_id=$1 AND deleted_at IS NULL GROUP BY status",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let mut map = serde_json::Map::new();
    for (st, cnt) in rows {
        map.insert(st, json!(cnt));
    }
    Ok(Value::Object(map))
}

pub async fn list_contents(
    pool: &PgPool,
    user_id: i64,
    filters: &ContentFilters,
) -> AppResult<Vec<Value>> {
    let mut sql = String::from(
        "SELECT g.id, g.title, g.hook, g.script_text, g.caption, g.hashtags, g.cta, g.disclosure_text, g.status, \
         g.qc_report, g.metadata, g.created_at::text AS created_at, g.updated_at::text AS updated_at, \
         g.category, g.target_audience, g.narration_style, g.target_duration_seconds, g.opening, \
         g.main_narration, g.supporting_explanation, g.closing, g.suggested_visual_scenes, \
         g.approval_notes, g.revision_count, g.product_category_id, g.subcategory, g.content_format, \
         g.marketing_angle, g.experience_mode, g.experience_notes, g.affiliate_product_id, \
         g.content_idea_id, g.campaign_id, \
         ap.name AS product_name, \
         vp.id AS video_project_id, vp.template_slug AS vp_template_slug, vp.status AS vp_status, \
         vp.output_video_path AS vp_output_video_path, vp.thumbnail_path AS vp_thumbnail_path, \
         vp.duration_seconds::float8 AS vp_duration_seconds, vp.voiceover_asset_id AS vp_voiceover_asset_id, \
         vo.duration_seconds::float8 AS vo_duration_seconds, \
         rj.status AS rj_status, rj.progress_percent::integer AS rj_progress \
         FROM generated_contents g \
         LEFT JOIN affiliate_products ap ON ap.id=g.affiliate_product_id AND ap.deleted_at IS NULL \
         LEFT JOIN LATERAL (SELECT * FROM video_projects v WHERE v.generated_content_id=g.id AND v.deleted_at IS NULL ORDER BY v.id DESC LIMIT 1) vp ON true \
         LEFT JOIN media_assets vo ON vo.id=vp.voiceover_asset_id AND vo.deleted_at IS NULL \
         LEFT JOIN LATERAL (SELECT status, progress_percent FROM video_render_jobs j WHERE j.video_project_id=vp.id ORDER BY j.id DESC LIMIT 1) rj ON true \
         WHERE g.user_id=$1 AND g.deleted_at IS NULL",
    );
    let mut binds: Vec<FilterValue> = Vec::new();
    if let Some(v) = trimmed(filters.status.as_deref()) {
        sql.push_str(&format!(" AND g.status=${}", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.approval_status.as_deref()) {
        if v == "draft" {
            sql.push_str(" AND g.status IN ('idea','script_draft','voiceover_ready','ready_to_render','rendering','video_ready')");
        } else {
            sql.push_str(&format!(" AND g.status=${}", binds.len() + 2));
            binds.push(FilterValue::Text(v.to_string()));
        }
    }
    if let Some(id) = parse_filter_id(filters.category_id.as_deref(), "category_id")? {
        sql.push_str(&format!(" AND g.product_category_id=${}", binds.len() + 2));
        binds.push(FilterValue::Id(id));
    } else if let Some(v) = trimmed(filters.category.as_deref()) {
        sql.push_str(&format!(" AND g.category=${}", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.content_format.as_deref()) {
        sql.push_str(&format!(" AND g.content_format=${}", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.template_slug.as_deref()) {
        sql.push_str(&format!(" AND vp.template_slug=${}", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.experience_mode.as_deref()) {
        sql.push_str(&format!(" AND g.experience_mode=${}", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.search.as_deref()) {
        let idx = binds.len() + 2;
        sql.push_str(&format!(
            " AND (g.title ILIKE '%' || ${idx} || '%' OR g.hook ILIKE '%' || ${idx} || '%' OR g.caption ILIKE '%' || ${idx} || '%')"
        ));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(id) = parse_filter_id(filters.product_id.as_deref(), "product_id")? {
        sql.push_str(&format!(" AND g.affiliate_product_id=${}", binds.len() + 2));
        binds.push(FilterValue::Id(id));
    }
    if let Some(id) = parse_filter_id(filters.campaign_id.as_deref(), "campaign_id")? {
        sql.push_str(&format!(" AND g.campaign_id=${}", binds.len() + 2));
        binds.push(FilterValue::Id(id));
    }
    if let Some(v) = trimmed(filters.date_from.as_deref()) {
        sql.push_str(&format!(" AND g.created_at >= (${}::text)::date", binds.len() + 2));
        binds.push(FilterValue::Text(v.to_string()));
    }
    if let Some(v) = trimmed(filters.date_to.as_deref()) {
        sql.push_str(&format!(
            " AND g.created_at < ((${}::text)::date + INTERVAL '1 day')",
            binds.len() + 2
        ));
        binds.push(FilterValue::Text(v.to_string()));
    }
    sql.push_str(" ORDER BY g.updated_at DESC, g.id DESC");

    let mut q = sqlx::query(&sql).bind(user_id);
    for b in binds {
        q = match b {
            FilterValue::Text(s) => q.bind(s),
            FilterValue::Id(id) => q.bind(id),
        };
    }
    let rows = q.fetch_all(pool).await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut obj = match json!({
            "id": row.try_get::<i64, _>("id")?,
            "title": opt_str(&row, "title").unwrap_or_default(),
            "hook": opt_str(&row, "hook"),
            "script_text": opt_str(&row, "script_text"),
            "caption": opt_str(&row, "caption"),
            "hashtags": json_val(&row, "hashtags"),
            "cta": opt_str(&row, "cta"),
            "disclosure_text": opt_str(&row, "disclosure_text"),
            "status": opt_str(&row, "status").unwrap_or_default(),
            "qc_report": json_val(&row, "qc_report"),
            "metadata": json_val(&row, "metadata"),
            "created_at": opt_str(&row, "created_at"),
            "updated_at": opt_str(&row, "updated_at"),
            "category": opt_str(&row, "category").unwrap_or_default(),
            "target_audience": opt_str(&row, "target_audience"),
            "narration_style": opt_str(&row, "narration_style").unwrap_or_default(),
            "target_duration_seconds": row.try_get::<Option<i32>, _>("target_duration_seconds")?,
            "opening": opt_str(&row, "opening"),
            "main_narration": opt_str(&row, "main_narration"),
            "supporting_explanation": opt_str(&row, "supporting_explanation"),
            "closing": opt_str(&row, "closing"),
            "suggested_visual_scenes": json_val(&row, "suggested_visual_scenes"),
            "approval_notes": opt_str(&row, "approval_notes"),
        }) {
            Value::Object(m) => m,
            _ => serde_json::Map::new(),
        };
        if let Value::Object(extra) = json!({
            "revision_count": row.try_get::<i32, _>("revision_count")?,
            "product_category_id": row.try_get::<Option<i64>, _>("product_category_id")?,
            "subcategory": opt_str(&row, "subcategory"),
            "content_format": opt_str(&row, "content_format"),
            "marketing_angle": opt_str(&row, "marketing_angle"),
            "experience_mode": opt_str(&row, "experience_mode").unwrap_or_default(),
            "experience_notes": json_val(&row, "experience_notes"),
            "affiliate_product_id": row.try_get::<Option<i64>, _>("affiliate_product_id")?,
            "product_name": opt_str(&row, "product_name"),
            "content_idea_id": row.try_get::<Option<i64>, _>("content_idea_id")?,
            "campaign_id": row.try_get::<Option<i64>, _>("campaign_id")?,
            "video_project_id": row.try_get::<Option<i64>, _>("video_project_id").unwrap_or(None),
            "vp_template_slug": opt_str(&row, "vp_template_slug"),
            "vp_status": opt_str(&row, "vp_status"),
            "vp_output_video_path": opt_str(&row, "vp_output_video_path"),
            "vp_thumbnail_path": opt_str(&row, "vp_thumbnail_path"),
            "vp_duration_seconds": row.try_get::<Option<f64>, _>("vp_duration_seconds").unwrap_or(None),
            "vp_voiceover_asset_id": row.try_get::<Option<i64>, _>("vp_voiceover_asset_id").unwrap_or(None),
            "vo_duration_seconds": row.try_get::<Option<f64>, _>("vo_duration_seconds").unwrap_or(None),
            "rj_status": opt_str(&row, "rj_status"),
            "rj_progress": row.try_get::<Option<i32>, _>("rj_progress").unwrap_or(None),
        }) {
            obj.extend(extra);
        }
        out.push(Value::Object(obj));
    }
    Ok(out)
}

pub async fn update_metadata(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    caption: &str,
    hashtags: &Value,
    disclosure: &str,
) -> AppResult<()> {
    owned_content(pool, user_id, id).await?;
    sqlx::query(
        "UPDATE generated_contents SET caption=$3, hashtags=$4, disclosure_text=$5, \
         revision_count=revision_count+1, updated_at=now() WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .bind(caption)
    .bind(hashtags)
    .bind(disclosure)
    .execute(pool)
    .await?;
    activity_logs::log(
        pool,
        Some(user_id),
        "content",
        "metadata_updated",
        &format!("Metadata konten {id} diperbarui."),
        "info",
        None,
    )
    .await;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_full_script(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    title: &str,
    hook: &str,
    opening: &str,
    main_narration: &str,
    supporting_explanation: &str,
    closing: &str,
    cta: &str,
    caption: &str,
    hashtags: &Value,
    disclosure_text: &str,
    target_duration_seconds: i32,
) -> AppResult<()> {
    owned_content(pool, user_id, id).await?;
    let script_text = build_full_narration(hook, opening, main_narration, supporting_explanation, closing, cta);
    sqlx::query(
        "UPDATE generated_contents SET title=$3, hook=$4, opening=$5, main_narration=$6, \
         supporting_explanation=$7, closing=$8, cta=$9, script_text=$10, caption=$11, \
         hashtags=$12, disclosure_text=$13, target_duration_seconds=$14, \
         revision_count=revision_count+1, updated_at=now() \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .bind(title.trim())
    .bind(hook.trim())
    .bind(opening.trim())
    .bind(main_narration.trim())
    .bind(supporting_explanation.trim())
    .bind(closing.trim())
    .bind(cta.trim())
    .bind(&script_text)
    .bind(caption.trim())
    .bind(hashtags)
    .bind(disclosure_text.trim())
    .bind(target_duration_seconds)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "content_scripts",
        "script_updated",
        &format!("Draft naskah #{id} diperbarui secara manual."),
        "info",
        None,
    )
    .await;
    Ok(())
}

pub async fn decide_approval(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    decision: &str,
    notes: Option<&str>,
) -> AppResult<()> {
    let (norm_decision, target_status) = match decision.trim().to_ascii_lowercase().as_str() {
        "approved" | "approve" => ("approve", "approved"),
        "rejected" | "reject" => ("reject", "rejected"),
        "submit" | "pending_approval" => ("submit", "pending_approval"),
        "archive" | "archived" => ("archive", "archived"),
        other => {
            return Err(AppError::Message(format!(
                "Keputusan '{other}' tidak dikenal. Gunakan approve/reject/submit/archive."
            )))
        }
    };

    let mut tx = pool.begin().await?;
    let current: Option<String> = sqlx::query_scalar(
        "SELECT status FROM generated_contents WHERE id=$1 AND user_id=$2 \
         AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let from = current.ok_or_else(|| AppError::NotFound(format!("generated_contents id={id}")))?;

    let project_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM video_projects WHERE generated_content_id=$1 AND user_id=$2 AND deleted_at IS NULL ORDER BY id DESC LIMIT 1",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;

    let clean_notes = notes.map(str::trim).filter(|s| !s.is_empty());

    sqlx::query(
        "INSERT INTO content_approval_logs \
         (user_id, generated_content_id, video_project_id, from_status, to_status, decision, notes, created_at) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,now())",
    )
    .bind(user_id)
    .bind(id)
    .bind(project_id)
    .bind(&from)
    .bind(target_status)
    .bind(norm_decision)
    .bind(clean_notes)
    .execute(&mut *tx)
    .await?;

    let approved_at = if target_status == "approved" {
        Some(chrono::Utc::now())
    } else {
        None
    };
    sqlx::query(
        "UPDATE generated_contents SET status=$3, approval_notes=COALESCE($4, approval_notes), \
         approved_by=$2, approved_at=$5, updated_at=now() \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .bind(target_status)
    .bind(clean_notes)
    .bind(approved_at)
    .execute(&mut *tx)
    .await?;

    if let Some(pid) = project_id {
        let _ = sqlx::query(
            "UPDATE video_projects SET approval_status=$2, approval_notes=COALESCE($3, approval_notes), \
             approved_by=$4, approved_at=$5, updated_at=now() WHERE id=$1",
        )
        .bind(pid)
        .bind(target_status)
        .bind(clean_notes)
        .bind(user_id)
        .bind(approved_at)
        .execute(&mut *tx)
        .await;
    }

    tx.commit().await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "content_approval",
        &format!("decision_{norm_decision}"),
        &format!("Konten {id} diperbarui dari '{from}' menjadi '{target_status}'."),
        "info",
        Some(json!({ "generated_content_id": id, "decision": norm_decision })),
    )
    .await;
    Ok(())
}

pub async fn regenerate_section(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    section: &str,
    instruction: Option<&str>,
) -> AppResult<Value> {
    if !REGENERABLE_SECTIONS.contains(&section) || section_column(section).is_none() {
        return Err(AppError::Message(format!(
            "Bagian '{section}' tidak dapat diregenerasi. Pilihan: {}.",
            REGENERABLE_SECTIONS.join(", ")
        )));
    }
    let row = owned_content(pool, user_id, id).await?;
    let script = script_from_row(&row);
    let old_text = named_text(&script, section).unwrap_or_default();
    let column = section_column(section).unwrap();
    let cat = opt_str(&row, "category").unwrap_or_else(|| "Other / General".into());
    let exp_mode = opt_str(&row, "experience_mode").unwrap_or_else(|| "research_based".into());
    let exp_notes = json_val(&row, "experience_notes");
    let honesty = honesty_rules(&exp_mode, Some(&exp_notes));
    let guidance = category_guidance(&cat);

    let prompt = format!(
        "Judul: {}\nKategori: {cat}\nBagian yang diperbarui: {section}\nIsi saat ini: {old_text}\n\
         Konteks skrip (JSON): {}\nInstruksi pengguna: {}\n\
         Tulis ulang HANYA bagian tersebut dalam Bahasa Indonesia natural. Balas JSON valid berbentuk \
         {{\"text\": \"teks baru\"}} tanpa penjelasan di luar JSON.",
        opt_str(&row, "title").unwrap_or_default(),
        script,
        instruction.filter(|s| !s.trim().is_empty()).unwrap_or("Buat alternatif yang lebih segar, tajam, jujur, dan natural.")
    );
    let system = format!(
        "Anda adalah editor naskah TikTok Affiliate lintas kategori. {guidance}\n{honesty}\nKeluarkan JSON valid tanpa teks tambahan."
    );
    let messages = vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": prompt}),
    ];
    let res = ai_core::chat_with_fallback(
        pool,
        &AppConfig::from_env(),
        Some(user_id),
        messages,
        None,
    )
    .await?;
    let new_text = ai_text(&res)?;

    let mut updated = script;
    set_section(&mut updated, section, &new_text);

    let mut hook = opt_str(&row, "hook").unwrap_or_default();
    let mut opening = opt_str(&row, "opening").unwrap_or_default();
    let mut main_narration = opt_str(&row, "main_narration").unwrap_or_default();
    let mut supporting_explanation = opt_str(&row, "supporting_explanation").unwrap_or_default();
    let mut closing = opt_str(&row, "closing").unwrap_or_default();
    let mut cta = opt_str(&row, "cta").unwrap_or_default();
    match section {
        "hook" => hook = new_text.clone(),
        "opening" => opening = new_text.clone(),
        "main_narration" => main_narration = new_text.clone(),
        "supporting_explanation" => supporting_explanation = new_text.clone(),
        "closing" => closing = new_text.clone(),
        "cta" => cta = new_text.clone(),
        _ => {}
    }
    let full_script = build_full_narration(&hook, &opening, &main_narration, &supporting_explanation, &closing, &cta);

    sqlx::query(&format!(
        "UPDATE generated_contents SET metadata=jsonb_set(COALESCE(metadata,'{{}}'::jsonb), \
         '{{script_sections}}', $3::jsonb, true), {column}=$4, script_text=$5, \
         revision_count=revision_count+1, updated_at=now() \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL"
    ))
    .bind(id)
    .bind(user_id)
    .bind(&updated)
    .bind(&new_text)
    .bind(&full_script)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "content_scripts",
        "section_regenerated",
        &format!("Bagian {section} pada konten #{id} diregenerasi tanpa mengubah bagian lain."),
        "info",
        None,
    )
    .await;
    Ok(json!({ "ok": true, "section": section, "text": new_text }))
}

#[allow(clippy::too_many_arguments)]
pub async fn rewrite_with_options(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    narration_style: Option<&str>,
    duration_seconds: Option<i64>,
    content_format: Option<&str>,
    marketing_angle: Option<&str>,
    instruction: Option<&str>,
    preferred_provider: Option<String>,
) -> AppResult<()> {
    let row = owned_content(pool, user_id, id).await?;
    let title = opt_str(&row, "title").unwrap_or_else(|| "Video Affiliate".into());
    let category = opt_str(&row, "category").unwrap_or_else(|| "Other / General".into());
    let sub = opt_str(&row, "subcategory");
    let audience = opt_str(&row, "target_audience").unwrap_or_else(|| "Audiens TikTok Indonesia".into());
    let style = narration_style
        .filter(|s| NARRATION_STYLES.contains(s))
        .map(str::to_string)
        .unwrap_or_else(|| opt_str(&row, "narration_style").unwrap_or_else(|| "edukatif".into()));
    let dur = duration_seconds
        .filter(|d| DURATIONS.contains(d))
        .unwrap_or_else(|| row.try_get::<i32, _>("target_duration_seconds").unwrap_or(30) as i64);
    let fmt = content_format
        .filter(|f| CONTENT_FORMATS.contains(f))
        .map(str::to_string)
        .unwrap_or_else(|| opt_str(&row, "content_format").unwrap_or_else(|| "product_review".into()));
    let angle = marketing_angle
        .filter(|a| MARKETING_ANGLES.contains(a))
        .map(str::to_string)
        .unwrap_or_else(|| opt_str(&row, "marketing_angle").unwrap_or_else(|| "auto".into()));
    let exp_mode = opt_str(&row, "experience_mode").unwrap_or_else(|| "research_based".into());
    let exp_notes = json_val(&row, "experience_notes");
    let old = script_from_row(&row);
    let extra = instruction.filter(|s| !s.trim().is_empty()).unwrap_or("");
    let idea_ctx = format!("Skrip lama (referensi rewrite):\n{old}\nInstruksi tambahan: {extra}");

    let messages = build_script_prompt(
        &title,
        &category,
        sub.as_deref(),
        &audience,
        &style,
        dur,
        &fmt,
        &angle,
        &exp_mode,
        Some(&exp_notes),
        "",
        &idea_ctx,
    );
    let res = ai_core::chat_with_fallback(
        pool,
        &AppConfig::from_env(),
        Some(user_id),
        messages,
        preferred_provider,
    )
    .await?;
    let raw = res["text"]
        .as_str()
        .ok_or_else(|| AppError::Upstream("AI tidak mengembalikan field 'text'.".into()))?;
    let parsed = parse_ai_json(raw)
        .filter(Value::is_object)
        .ok_or_else(|| AppError::Upstream("AI tidak mengembalikan JSON skrip yang valid.".into()))?;

    let caption = parsed["caption"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| opt_str(&row, "caption").unwrap_or_default());
    let hashtags = if parsed["hashtags"].is_null() {
        json_val(&row, "hashtags")
    } else {
        parsed["hashtags"].clone()
    };
    let disclosure = parsed["disclosure_text"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| opt_str(&row, "disclosure_text").unwrap_or_default());
    let suggested_scenes = if parsed["suggested_visual_scenes"].is_array() {
        parsed["suggested_visual_scenes"].clone()
    } else {
        json_val(&row, "suggested_visual_scenes")
    };

    let hook = named_text(&parsed, "hook").unwrap_or_default();
    let opening = named_text(&parsed, "opening").unwrap_or_default();
    let main = named_text(&parsed, "main_narration").unwrap_or_default();
    let support = named_text(&parsed, "supporting_explanation").unwrap_or_default();
    let closing = named_text(&parsed, "closing").unwrap_or_default();
    let cta = named_text(&parsed, "cta").unwrap_or_default();
    let script_text = build_full_narration(&hook, &opening, &main, &support, &closing, &cta);

    sqlx::query(
        "UPDATE generated_contents SET metadata=jsonb_set(COALESCE(metadata,'{}'::jsonb), \
         '{script_sections}', $3::jsonb, true), narration_style=$4, target_duration_seconds=$5, \
         content_format=$6, marketing_angle=$7, hook=$8, opening=$9, main_narration=$10, \
         supporting_explanation=$11, closing=$12, cta=$13, script_text=$14, caption=$15, hashtags=$16, \
         disclosure_text=$17, suggested_visual_scenes=$18, revision_count=revision_count+1, updated_at=now() \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .bind(&parsed)
    .bind(&style)
    .bind(dur as i32)
    .bind(&fmt)
    .bind(&angle)
    .bind(&hook)
    .bind(&opening)
    .bind(&main)
    .bind(&support)
    .bind(&closing)
    .bind(&cta)
    .bind(&script_text)
    .bind(&caption)
    .bind(&hashtags)
    .bind(&disclosure)
    .bind(&suggested_scenes)
    .execute(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "content_scripts",
        "script_rewritten",
        &format!("Skrip konten #{id} ditulis ulang ({style}, {fmt}, {dur}s)."),
        "info",
        None,
    )
    .await;
    Ok(())
}

pub async fn rewrite(
    pool: &PgPool,
    user_id: i64,
    id: i64,
    instruction: &str,
) -> AppResult<()> {
    rewrite_with_options(pool, user_id, id, None, None, None, None, Some(instruction), None).await
}

pub fn preset_from_category_name(name: &str) -> &'static str {
    let l = name.to_ascii_lowercase();
    if l.contains("electronic") || l.contains("gadget") {
        "tech_dark"
    } else if l.contains("fashion") || l.contains("apparel") {
        "fashion_editorial"
    } else if l.contains("beauty") || l.contains("skincare") {
        "beauty_soft"
    } else if l.contains("health") {
        "health_clean"
    } else if l.contains("home") || l.contains("kitchen") {
        "home_warm"
    } else if l.contains("auto") {
        "auto_carbon"
    } else if l.contains("sport") {
        "sports_energy"
    } else if l.contains("food") || l.contains("beverage") {
        "food_terracotta"
    } else if l.contains("plant") || l.contains("garden") {
        "botanical_green"
    } else {
        "neutral_studio"
    }
}

pub async fn get_or_create_video_project(pool: &PgPool, user_id: i64, content_id: i64) -> AppResult<i64> {
    if let Some(existing) = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM video_projects WHERE generated_content_id=$1 AND user_id=$2 AND deleted_at IS NULL ORDER BY id DESC LIMIT 1",
    )
    .bind(content_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    {
        return Ok(existing);
    }

    let row = owned_content(pool, user_id, content_id).await?;
    let title = opt_str(&row, "title").unwrap_or_else(|| format!("Video Konten #{content_id}"));
    let category = opt_str(&row, "category").unwrap_or_else(|| "Other / General".into());
    let cat_id: Option<i64> = row.try_get("product_category_id").ok().flatten();
    let fmt = opt_str(&row, "content_format").unwrap_or_else(|| "product_showcase".into());
    let (tpl_slug, comp_id) = recommended_template_for_format(&fmt);
    let duration = (row.try_get::<i32, _>("target_duration_seconds").unwrap_or(30)).max(10) as f64;
    let cta = opt_str(&row, "cta").filter(|s| !s.is_empty()).unwrap_or_else(|| "Simpan video ini dan diskusi di komentar.".into());

    let preset_row: Option<(String, String)> = if let Some(cid) = cat_id {
        sqlx::query_as("SELECT theme_preset, accent_color FROM product_categories WHERE id=$1")
            .bind(cid)
            .fetch_optional(pool)
            .await
            .unwrap_or(None)
    } else {
        None
    };
    let preset = preset_row.as_ref().map(|r| r.0.clone()).unwrap_or_else(|| preset_from_category_name(&category).to_string());
    let accent = preset_row.as_ref().map(|r| r.1.as_str()).filter(|c| !c.is_empty() && *c != "#00000000");
    let tokens = theme_tokens(&preset, accent);
    let sub_style = json!({
        "position": "bottom",
        "fontSize": 44,
        "highlightColor": tokens["accentColor"],
    });

    let project_id: i64 = sqlx::query_scalar(
        "INSERT INTO video_projects (
            user_id, generated_content_id, title, composition_id, template_slug,
            product_category_id, visual_theme_preset, aspect_ratio, width, height, fps,
            duration_seconds, status, qc_status, approval_status, subtitle_enabled,
            subtitle_style, voiceover_volume, bg_music_volume, cta_text, created_at, updated_at
         ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,'9:16',1080,1920,30,$8::numeric,'draft','pending','draft',true,
            $9,1.0,0.15,$10,now(),now()
         ) RETURNING id",
    )
    .bind(user_id)
    .bind(content_id)
    .bind(&title)
    .bind(comp_id)
    .bind(tpl_slug)
    .bind(cat_id)
    .bind(&preset)
    .bind(duration.to_string())
    .bind(&sub_style)
    .bind(&cta)
    .fetch_one(pool)
    .await?;

    // Seed initial scenes from suggested_visual_scenes or defaults
    let suggested = json_val(&row, "suggested_visual_scenes");
    let mut scenes_list: Vec<Value> = suggested.as_array().cloned().unwrap_or_default();
    if scenes_list.is_empty() {
        let hook = opt_str(&row, "hook").unwrap_or_else(|| title.clone());
        let main = opt_str(&row, "main_narration").unwrap_or_else(|| title.clone());
        let closing = opt_str(&row, "closing").unwrap_or_else(|| cta.clone());
        scenes_list = vec![
            json!({ "title": "Hook", "overlay_text": hook, "narration_segment": hook, "visual_recommendation": "Close-up utama produk" }),
            json!({ "title": "Penjelasan Utama", "overlay_text": main.chars().take(90).collect::<String>(), "narration_segment": main, "visual_recommendation": "Detail fitur & cara pakai" }),
            json!({ "title": "Ringkasan & CTA", "overlay_text": closing, "narration_segment": format!("{closing} {cta}"), "visual_recommendation": "Tampilan produk utuh dan CTA" }),
        ];
    }

    let attached_assets: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM media_assets WHERE user_id=$1 AND generated_content_id=$2 AND asset_type IN ('image','video') AND deleted_at IS NULL ORDER BY display_order, id",
    )
    .bind(user_id)
    .bind(content_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let count = scenes_list.len().max(1);
    let per_scene = ((duration / count as f64) * 100.0).round() / 100.0;
    let effects = ["zoom_in", "pan_right", "zoom_out", "pan_left"];

    for (idx, s) in scenes_list.iter().enumerate() {
        let asset_id = attached_assets.get(idx).copied();
        let stitle = s["title"].as_str().unwrap_or("Scene");
        let overlay = s["overlay_text"]
            .as_str()
            .or_else(|| s["narration_segment"].as_str())
            .unwrap_or(&title);
        let narr = s["narration_segment"].as_str().unwrap_or("");
        let vis_rec = s["visual_recommendation"].as_str().unwrap_or("");
        let hkws = if s["highlight_keywords"].is_array() {
            s["highlight_keywords"].clone()
        } else {
            json!([])
        };
        let _ = sqlx::query(
            "INSERT INTO video_scenes (
                video_project_id, media_asset_id, scene_order, title, overlay_text,
                narration_segment, visual_recommendation, duration_seconds, transition_type,
                motion_effect, highlight_keywords, created_at, updated_at
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9,$10,$11,now(),now())",
        )
        .bind(project_id)
        .bind(asset_id)
        .bind((idx + 1) as i32)
        .bind(stitle.chars().take(180).collect::<String>())
        .bind(overlay.chars().take(400).collect::<String>())
        .bind(narr)
        .bind(vis_rec)
        .bind(per_scene.max(1.0).to_string())
        .bind(if idx == 0 { "fade" } else { "slide" })
        .bind(effects[idx % effects.len()])
        .bind(&hkws)
        .execute(pool)
        .await;
    }

    // Seed phrase subtitles
    let narration = opt_str(&row, "script_text")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| title.clone());
    let _ = generate_subtitles_from_text(pool, project_id, &narration, duration).await;

    Ok(project_id)
}

#[allow(clippy::too_many_arguments)]
pub async fn save_editor_draft_full(
    pool: &PgPool,
    user_id: i64,
    project_id: i64,
    title: &str,
    template_slug: &str,
    composition_id: &str,
    visual_theme_preset: &str,
    cta_text: &str,
    scenes_json: Value,
    subtitles_json: Value,
    voiceover_asset_id: Option<i64>,
    bg_music_asset_id: Option<i64>,
    voiceover_volume: f64,
    bg_music_volume: f64,
    subtitle_enabled: bool,
    subtitle_style: Value,
) -> AppResult<()> {
    let scenes = array_field(&scenes_json, "scenes")
        .ok_or_else(|| AppError::Message("scenes_json harus berupa array.".into()))?;
    let subtitles = array_field(&subtitles_json, "subtitles")
        .ok_or_else(|| AppError::Message("subtitles_json harus berupa array.".into()))?;

    let sum_duration: f64 = scenes
        .iter()
        .map(|s| {
            numeric_text(s.get("duration_seconds"))
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(3.0)
                .clamp(1.0, 45.0)
        })
        .sum();
    let total_dur = if sum_duration > 0.0 { sum_duration } else { 30.0 };

    let props = json!({
        "scenes": scenes,
        "subtitles": subtitles,
        "subtitle_enabled": subtitle_enabled,
    });

    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE video_projects SET title=$3, template_slug=$4, composition_id=$5, \
         visual_theme_preset=$6, cta_text=$7, composition_props=$8, \
         voiceover_asset_id=COALESCE($9, voiceover_asset_id), bg_music_asset_id=$10, \
         voiceover_volume=$11::numeric, bg_music_volume=$12::numeric, \
         subtitle_enabled=$13, subtitle_style=$14, duration_seconds=$15::numeric, updated_at=now() \
         WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(project_id)
    .bind(user_id)
    .bind(title.trim())
    .bind(template_slug)
    .bind(composition_id)
    .bind(visual_theme_preset)
    .bind(cta_text.trim())
    .bind(&props)
    .bind(voiceover_asset_id)
    .bind(bg_music_asset_id)
    .bind(voiceover_volume.clamp(0.1, 1.5).to_string())
    .bind(bg_music_volume.clamp(0.0, 0.5).to_string())
    .bind(subtitle_enabled)
    .bind(&subtitle_style)
    .bind(total_dur.to_string())
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("video_projects id={project_id}")));
    }

    sqlx::query("DELETE FROM video_scenes WHERE video_project_id=$1")
        .bind(project_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM subtitle_segments WHERE video_project_id=$1")
        .bind(project_id)
        .execute(&mut *tx)
        .await?;

    for (idx, s) in scenes.iter().enumerate() {
        let order = s.get("scene_order").and_then(Value::as_i64).unwrap_or((idx + 1) as i64) as i32;
        let duration = numeric_text(s.get("duration_seconds")).unwrap_or_else(|| "3".into());
        let highlights = s.get("highlight_keywords").cloned().unwrap_or(json!([]));
        let metadata = s.get("metadata").cloned().unwrap_or(Value::Null);
        sqlx::query(
            "INSERT INTO video_scenes (video_project_id, media_asset_id, scene_order, title, \
             overlay_text, narration_segment, visual_recommendation, duration_seconds, \
             transition_type, motion_effect, highlight_keywords, metadata, created_at, updated_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9,$10,$11,$12,now(),now())",
        )
        .bind(project_id)
        .bind(s.get("media_asset_id").and_then(Value::as_i64))
        .bind(order)
        .bind(s.get("title").and_then(Value::as_str))
        .bind(s.get("overlay_text").and_then(Value::as_str))
        .bind(s.get("narration_segment").and_then(Value::as_str))
        .bind(s.get("visual_recommendation").and_then(Value::as_str))
        .bind(duration)
        .bind(s.get("transition_type").and_then(Value::as_str).unwrap_or("fade"))
        .bind(s.get("motion_effect").and_then(Value::as_str).unwrap_or("zoom_in"))
        .bind(highlights)
        .bind(metadata)
        .execute(&mut *tx)
        .await?;
    }

    for (idx, s) in subtitles.iter().enumerate() {
        let order = s.get("segment_order").and_then(Value::as_i64).unwrap_or((idx + 1) as i64) as i32;
        let start = numeric_text(s.get("start_seconds")).unwrap_or_else(|| "0".into());
        let end = numeric_text(s.get("end_seconds")).unwrap_or_else(|| "2".into());
        let text = s
            .get("text")
            .or_else(|| s.get("content"))
            .and_then(Value::as_str)
            .ok_or_else(|| AppError::Message("subtitle segment tanpa 'text'.".into()))?;
        let words = crate::modules::video::pick_highlight_words(text);
        sqlx::query(
            "INSERT INTO subtitle_segments (video_project_id, segment_order, start_seconds, \
             end_seconds, text, highlight_words, timing_source, created_at, updated_at) \
             VALUES ($1,$2,$3::numeric,$4::numeric,$5,$6,$7,now(),now())",
        )
        .bind(project_id)
        .bind(order)
        .bind(start)
        .bind(end)
        .bind(text)
        .bind(json!(words))
        .bind(s.get("timing_source").and_then(Value::as_str).unwrap_or("manual"))
        .execute(&mut *tx)
        .await?;
    }

    let _ = sqlx::query(
        "UPDATE generated_contents SET status='ready_to_render', updated_at=now() \
         WHERE id=(SELECT generated_content_id FROM video_projects WHERE id=$1) \
         AND status IN ('script_draft','voiceover_ready')",
    )
    .bind(project_id)
    .execute(&mut *tx)
    .await;

    tx.commit().await?;

    let _ = crate::modules::video::export_srt(pool, project_id).await;

    activity_logs::log(
        pool,
        Some(user_id),
        "video",
        "editor_draft_saved",
        &format!(
            "Draft editor proyek {project_id} disimpan ({} scene, {} subtitle).",
            scenes.len(),
            subtitles.len()
        ),
        "info",
        None,
    )
    .await;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn upload_asset_file(
    pool: &PgPool,
    user_id: i64,
    filename: &str,
    mime: &str,
    bytes: &[u8],
    category_tag: Option<&str>,
    generated_content_id: Option<i64>,
    affiliate_product_id: Option<i64>,
    campaign_id: Option<i64>,
    product_category_id: Option<i64>,
) -> AppResult<i64> {
    let mime = mime.trim().to_ascii_lowercase();
    if !is_allowed_mime(&mime) {
        return Err(AppError::Message(format!(
            "MIME '{mime}' tidak didukung. Izinkan: JPG, PNG, WEBP, MP4, MOV, MP3, WAV."
        )));
    }
    if mime.starts_with("image/") && bytes.len() > 15 * 1024 * 1024 {
        return Err(AppError::Message("Ukuran gambar maksimal 15 MB.".into()));
    }
    if mime.starts_with("audio/") && bytes.len() > 25 * 1024 * 1024 {
        return Err(AppError::Message("Ukuran file audio maksimal 25 MB.".into()));
    }
    if mime.starts_with("video/") && bytes.len() > 100 * 1024 * 1024 {
        return Err(AppError::Message("Ukuran file video maksimal 100 MB.".into()));
    }

    let asset_type = inferred_asset_type(&mime, category_tag);
    let original_name = Path::new(filename)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("upload");
    let ext = Path::new(original_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            e.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .flat_map(char::to_lowercase)
                .take(8)
                .collect::<String>()
        })
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| default_extension(&mime).to_string());
    let file_path = format!("uploads/{user_id}/{}.{ext}", Uuid::new_v4());
    let abs_path = crate::services::storage_path(&file_path);
    tokio::fs::write(&abs_path, bytes)
        .await
        .map_err(|e| AppError::Upstream(format!("Gagal menyimpan file aset: {e}")))?;

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO media_assets (
            user_id, generated_content_id, affiliate_product_id, campaign_id, product_category_id,
            asset_type, source_type, license_status, disk, file_path, original_name,
            mime_type, file_size_bytes, category_tag, display_order, metadata, created_at, updated_at
         ) VALUES ($1,$2,$3,$4,$5,$6,'upload','owned','local',$7,$8,$9,$10,$11,1,$12,now(),now()) RETURNING id",
    )
    .bind(user_id)
    .bind(generated_content_id)
    .bind(affiliate_product_id)
    .bind(campaign_id)
    .bind(product_category_id)
    .bind(asset_type)
    .bind(&file_path)
    .bind(original_name)
    .bind(&mime)
    .bind(bytes.len() as i64)
    .bind(category_tag)
    .bind(json!({}))
    .fetch_one(pool)
    .await?;

    activity_logs::log(
        pool,
        Some(user_id),
        "media",
        "asset_uploaded",
        &format!("Aset #{id} ({original_name}) diunggah ke {file_path}."),
        "info",
        Some(json!({ "asset_id": id })),
    )
    .await;
    Ok(id)
}

pub async fn list_assets(pool: &PgPool, user_id: i64) -> AppResult<Vec<Value>> {
    let rows = sqlx::query(
        "SELECT m.id, m.asset_type, m.original_name, m.file_path, m.mime_type, m.file_size_bytes, \
         m.category_tag, m.display_order, m.generated_content_id, m.affiliate_product_id, m.campaign_id, m.product_category_id, \
         m.width, m.height, m.duration_seconds::float8 AS duration_seconds, m.created_at::text AS created_at, \
         pc.name AS category_name, ap.name AS product_name \
         FROM media_assets m \
         LEFT JOIN product_categories pc ON pc.id=m.product_category_id \
         LEFT JOIN affiliate_products ap ON ap.id=m.affiliate_product_id \
         WHERE m.user_id=$1 AND m.deleted_at IS NULL ORDER BY m.display_order ASC, m.created_at DESC, m.id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|row| {
            json!({
                "id": row.try_get::<i64, _>("id").unwrap_or_default(),
                "asset_type": opt_str(row, "asset_type").unwrap_or_default(),
                "original_name": opt_str(row, "original_name"),
                "file_path": opt_str(row, "file_path").unwrap_or_default(),
                "mime_type": opt_str(row, "mime_type"),
                "file_size_bytes": row.try_get::<Option<i64>, _>("file_size_bytes").unwrap_or(None),
                "category_tag": opt_str(row, "category_tag"),
                "display_order": row.try_get::<i32, _>("display_order").unwrap_or(0),
                "generated_content_id": row.try_get::<Option<i64>, _>("generated_content_id").unwrap_or(None),
                "affiliate_product_id": row.try_get::<Option<i64>, _>("affiliate_product_id").unwrap_or(None),
                "campaign_id": row.try_get::<Option<i64>, _>("campaign_id").unwrap_or(None),
                "product_category_id": row.try_get::<Option<i64>, _>("product_category_id").unwrap_or(None),
                "category_name": opt_str(row, "category_name"),
                "product_name": opt_str(row, "product_name"),
                "width": row.try_get::<Option<i32>, _>("width").unwrap_or(None),
                "height": row.try_get::<Option<i32>, _>("height").unwrap_or(None),
                "duration_seconds": row.try_get::<Option<f64>, _>("duration_seconds").unwrap_or(None),
                "created_at": opt_str(row, "created_at"),
            })
        })
        .collect())
}

pub async fn stream_info(
    pool: &PgPool,
    user_id: i64,
    project_id: i64,
) -> AppResult<(String, String)> {
    let row = sqlx::query(
        "SELECT COALESCE(vp.output_video_path, j.output_file_path) AS output_file_path, j.render_metrics \
         FROM video_projects vp \
         LEFT JOIN LATERAL (SELECT output_file_path, render_metrics FROM video_render_jobs WHERE video_project_id=vp.id AND output_file_path IS NOT NULL ORDER BY created_at DESC, id DESC LIMIT 1) j ON true \
         WHERE vp.user_id=$1 AND vp.id=$2 AND vp.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("video_projects id={project_id}")))?;

    let path = row
        .try_get::<Option<String>, _>("output_file_path")?
        .ok_or_else(|| AppError::NotFound(format!("video hasil render project {project_id} belum tersedia")))?;
    let rel = Path::new(&path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(AppError::Message("Path output render tidak valid.".into()));
    }
    if !PathBuf::from("storage/app").join(rel).is_file() {
        return Err(AppError::NotFound(format!("file render '{path}' tidak ada di storage/app")));
    }
    let mime = json_val(&row, "render_metrics")["mime_type"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| mime_for_path(&path).to_string());
    Ok((path, mime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_validation() {
        for s in REGENERABLE_SECTIONS {
            assert_eq!(section_column(s), Some(*s));
        }
        assert!(!REGENERABLE_SECTIONS.contains(&"invalid_section"));
        assert_eq!(section_column("invalid_section"), None);
    }

    #[test]
    fn mime_validation() {
        for m in [
            "image/jpeg",
            "image/png",
            "image/webp",
            "video/mp4",
            "video/quicktime",
            "audio/mpeg",
            "audio/wav",
        ] {
            assert!(is_allowed_mime(m), "{m} harus diterima");
        }
        for m in ["application/pdf", "image/gif", "video/x-msvideo", "text/plain"] {
            assert!(!is_allowed_mime(m), "{m} harus ditolak");
        }
    }
}
