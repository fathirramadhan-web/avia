use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::modules::activity_logs;
use crate::modules::dashboard::theme_tokens;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

pub static ACTIVE_RENDER_LOCK: Mutex<()> = Mutex::const_new(());

const STOPWORDS: &[&str] = &[
    "yang", "dan", "di", "ke", "dari", "untuk", "pada", "dengan", "ini", "itu",
    "tidak", "bisa", "akan", "adalah", "atau", "juga", "kalau", "karena", "agar",
    "kita", "kamu", "anda", "lebih", "sangat", "sudah", "harus", "dalam", "bikin",
];

pub fn resolve_binary(configured: &str, fallback: &str) -> String {
    let trimmed = configured.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    let p = Path::new(trimmed);
    if p.components().count() > 1 && !p.exists() {
        return fallback.to_string();
    }
    trimmed.to_string()
}

pub fn project_root() -> PathBuf {
    std::env::var("AVIA_PROJECT_ROOT")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.join("remotion").is_dir())
        .unwrap_or_else(|| {
            let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            manifest
                .parent()
                .map(|p| p.to_path_buf())
                .filter(|p| p.join("remotion").is_dir())
                .unwrap_or_else(|| {
                    std::env::current_dir()
                        .ok()
                        .and_then(|c| if c.join("remotion").is_dir() { Some(c) } else { c.parent().map(|p| p.to_path_buf()) })
                        .unwrap_or_else(|| PathBuf::from("."))
                })
        })
}

pub fn find_browser_executable() -> Option<String> {
    if let Ok(p) = std::env::var("PUPPETEER_EXECUTABLE_PATH") {
        if !p.trim().is_empty() && Path::new(&p).exists() {
            return Some(p);
        }
    }
    let candidates = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

pub fn check_readiness(cfg: &AppConfig) -> Value {
    let root = project_root();
    let remotion_dir = root.join(&cfg.remotion_project_path);
    let remotion_installed = remotion_dir.join("node_modules").join("remotion").is_dir();
    let ffmpeg = resolve_binary(&cfg.ffmpeg_binary, "ffmpeg");
    let ffmpeg_ok = std::process::Command::new(&ffmpeg)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let node_ok = std::process::Command::new("node")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let browser = find_browser_executable();
    let ready = node_ok && ffmpeg_ok && remotion_installed;
    let message = if ready {
        "Node.js, FFmpeg, dan Remotion v4 siap merender video vertikal 9:16 (1080×1920, 30 FPS)."
    } else {
        "Pastikan Node.js, FFmpeg, dan paket npm di folder remotion/ telah terpasang."
    };
    json!({
        "ready": ready,
        "node": node_ok,
        "ffmpeg": ffmpeg_ok,
        "remotion_installed": remotion_installed,
        "browser_executable": browser,
        "message": message,
    })
}

pub async fn dispatch_render(pool: &PgPool, project_id: i64, idempotency_key: &str) -> AppResult<i64> {
    let existing: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM video_render_jobs WHERE idempotency_key=$1 LIMIT 1",
    )
    .bind(idempotency_key)
    .fetch_optional(pool)
    .await?;
    if let Some((id,)) = existing {
        return Ok(id);
    }
    let scene_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM video_scenes WHERE video_project_id=$1",
    )
    .bind(project_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    if scene_count == 0 {
        return Err(AppError::Message(
            "Proyek belum memiliki scene. Tambahkan minimal satu scene sebelum memulai render.".into(),
        ));
    }

    let job: (i64,) = sqlx::query_as(
        "INSERT INTO video_render_jobs (video_project_id, renderer, status, stage, progress_percent, attempts, idempotency_key, created_at, updated_at)
         VALUES ($1,'remotion','queued','queued',5,0,$2,now(),now()) RETURNING id",
    )
    .bind(project_id)
    .bind(idempotency_key)
    .fetch_one(pool)
    .await?;
    sqlx::query("UPDATE video_projects SET status='queued', updated_at=now() WHERE id=$1")
        .bind(project_id)
        .execute(pool)
        .await?;
    Ok(job.0)
}

#[derive(Clone)]
pub struct RenderCtx {
    pub pool: Arc<PgPool>,
    pub cfg: Arc<AppConfig>,
    pub storage_dir: PathBuf,
}

async fn is_cancelled(pool: &PgPool, job_id: i64) -> bool {
    sqlx::query_scalar::<_, String>("SELECT status FROM video_render_jobs WHERE id=$1")
        .bind(job_id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None)
        .as_deref()
        == Some("cancelled")
}

pub async fn run_render_pipeline(ctx: RenderCtx, render_job_id: i64) {
    if let Err(e) = run_inner(ctx.clone(), render_job_id).await {
        tracing::error!("render job {render_job_id} gagal: {e}");
        let _ = sqlx::query(
            "UPDATE video_render_jobs SET status='failed', stage='failed', error_message=$2, completed_at=now(), updated_at=now()
             WHERE id=$1 AND status <> 'cancelled'",
        )
        .bind(render_job_id)
        .bind(crate::crypto::redact(&e.to_string()))
        .execute(&*ctx.pool)
        .await;
        let _ = sqlx::query(
            "UPDATE video_projects SET status='failed', updated_at=now()
             WHERE id=(SELECT video_project_id FROM video_render_jobs WHERE id=$1)",
        )
        .bind(render_job_id)
        .execute(&*ctx.pool)
        .await;
        let _ = cleanup_staging(&ctx, render_job_id).await;
    }
}

async fn run_inner(ctx: RenderCtx, render_job_id: i64) -> AppResult<()> {
    if is_cancelled(&ctx.pool, render_job_id).await {
        return Ok(());
    }

    let job: (i64, Option<String>) = sqlx::query_as(
        "SELECT video_project_id, idempotency_key FROM video_render_jobs WHERE id=$1",
    )
    .bind(render_job_id)
    .fetch_one(&*ctx.pool)
    .await
    .map_err(|_| AppError::NotFound("render job".into()))?;
    let project_id = job.0;

    // Stage 1: Preparing assets & UniversalVideoProps
    set_job(&ctx, render_job_id, "preparing", "preparing_assets", 10).await?;
    set_project(&ctx, project_id, "preparing").await?;
    let _ = sqlx::query(
        "UPDATE generated_contents SET status='rendering', updated_at=now()
         WHERE id=(SELECT generated_content_id FROM video_projects WHERE id=$1)",
    )
    .bind(project_id)
    .execute(&*ctx.pool)
    .await;

    let root = project_root();
    let remotion_dir = root.join(&ctx.cfg.remotion_project_path);
    let staging_key = format!("job-{render_job_id}");
    let remotion_public_staging = remotion_dir.join("public").join("_staging").join(&staging_key);
    tokio::fs::create_dir_all(&remotion_public_staging)
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let (composition_id, props) = prepare_composition_props(&ctx, project_id, &staging_key, &remotion_public_staging).await?;
    sqlx::query("UPDATE video_projects SET composition_props=$2, updated_at=now() WHERE id=$1")
        .bind(project_id)
        .bind(&props)
        .execute(&*ctx.pool)
        .await?;

    let props_dir = ctx.storage_dir.join("renders").join("props");
    tokio::fs::create_dir_all(&props_dir).await.ok();
    let props_path = props_dir.join(format!("props-job-{render_job_id}.json"));
    tokio::fs::write(&props_path, serde_json::to_string_pretty(&props).unwrap_or_default())
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    set_job(&ctx, render_job_id, "preparing", "composition_ready", 15).await?;
    if is_cancelled(&ctx.pool, render_job_id).await {
        cleanup_staging(&ctx, render_job_id).await?;
        return Ok(());
    }

    // Stage 2: Rendering via Remotion CLI (single active render lock)
    let _guard = ACTIVE_RENDER_LOCK.lock().await;
    if is_cancelled(&ctx.pool, render_job_id).await {
        cleanup_staging(&ctx, render_job_id).await?;
        return Ok(());
    }

    set_job(&ctx, render_job_id, "rendering", "rendering_frames", 18).await?;
    let _ = sqlx::query("UPDATE video_render_jobs SET attempts=attempts+1, updated_at=now() WHERE id=$1")
        .bind(render_job_id)
        .execute(&*ctx.pool)
        .await;
    set_project(&ctx, project_id, "rendering").await?;

    let output_rel = format!("renders/videos/project-{project_id}-job-{render_job_id}.mp4");
    let output_abs = ctx.storage_dir.join(&output_rel);
    if let Some(p) = output_abs.parent() {
        tokio::fs::create_dir_all(p).await.ok();
    }

    render_remotion(&ctx, render_job_id, &composition_id, &props_path, &output_abs).await?;
    drop(_guard);

    if is_cancelled(&ctx.pool, render_job_id).await {
        cleanup_staging(&ctx, render_job_id).await?;
        return Ok(());
    }

    // Stage 3: Finalizing (FFprobe + thumbnail)
    set_job(&ctx, render_job_id, "finalizing", "finalizing", 95).await?;
    let probe = probe_video(&ctx, &output_abs).await.unwrap_or_else(|_| {
        json!({ "width": 1080, "height": 1920, "fps": 30.0, "duration_seconds": props["totalDurationSeconds"] })
    });
    let file_size = tokio::fs::metadata(&output_abs).await.map(|m| m.len() as i64).unwrap_or(0);
    let thumb_rel = format!("renders/thumbnails/project-{project_id}-job-{render_job_id}.jpg");
    let thumb_abs = ctx.storage_dir.join(&thumb_rel);
    let thumb_ok = extract_thumbnail(&ctx, &output_abs, &thumb_abs).await.is_ok();

    sqlx::query(
        "UPDATE video_render_jobs SET status='completed', stage='completed', progress_percent=100,
         output_file_path=$2, file_size_bytes=$3, render_metrics=$4, completed_at=now(), error_message=NULL, updated_at=now() WHERE id=$1",
    )
    .bind(render_job_id)
    .bind(&output_rel)
    .bind(file_size)
    .bind(json!({ "probe": probe, "thumbnail": thumb_rel, "staging_key": staging_key }))
    .execute(&*ctx.pool)
    .await?;

    let dur = probe["duration_seconds"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| probe["duration_seconds"].as_f64())
        .or_else(|| props["totalDurationSeconds"].as_f64())
        .unwrap_or(15.0);
    let width = probe["width"].as_i64().filter(|w| *w > 0).unwrap_or(1080) as i32;
    let height = probe["height"].as_i64().filter(|h| *h > 0).unwrap_or(1920) as i32;
    let fps = probe["fps"].as_f64().filter(|f| *f > 0.0).unwrap_or(30.0).round() as i16;

    sqlx::query(
        "UPDATE video_projects SET status='completed', output_video_path=$2,
         thumbnail_path=COALESCE($3, thumbnail_path), duration_seconds=$4::numeric,
         width=$5, height=$6, fps=$7, updated_at=now() WHERE id=$1",
    )
    .bind(project_id)
    .bind(&output_rel)
    .bind(if thumb_ok { Some(thumb_rel.as_str()) } else { None })
    .bind(dur.to_string())
    .bind(width)
    .bind(height)
    .bind(fps)
    .execute(&*ctx.pool)
    .await?;

    sqlx::query(
        "UPDATE generated_contents SET status='video_ready', updated_at=now()
         WHERE id=(SELECT generated_content_id FROM video_projects WHERE id=$1)",
    )
    .bind(project_id)
    .execute(&*ctx.pool)
    .await?;

    activity_logs::log(
        &ctx.pool,
        None,
        "video_render",
        "render_completed",
        &format!("Video MP4 project #{project_id} selesai dirender ({width}x{height}, {dur:.1}s)."),
        "info",
        Some(json!({ "render_job_id": render_job_id })),
    )
    .await;

    // Stage 4: Cleanup staging
    let _ = tokio::fs::remove_file(&props_path).await;
    cleanup_staging(&ctx, render_job_id).await?;
    Ok(())
}

async fn prepare_composition_props(
    ctx: &RenderCtx,
    project_id: i64,
    staging_key: &str,
    staging_dir: &Path,
) -> AppResult<(String, Value)> {
    let vp_row = sqlx::query(
        "SELECT vp.title, vp.composition_id, vp.template_slug, vp.visual_theme_preset, vp.product_category_id,
                vp.fps, vp.voiceover_volume::float8 AS voiceover_volume, vp.bg_music_volume::float8 AS bg_music_volume,
                vp.subtitle_enabled, vp.subtitle_style, vp.cta_text, vp.voiceover_asset_id, vp.bg_music_asset_id,
                gc.category AS gc_category, gc.subcategory AS gc_subcategory, gc.content_format AS gc_format,
                gc.experience_mode AS gc_exp_mode, gc.disclosure_text AS gc_disclosure,
                ap.name AS product_name, ap.price::float8 AS product_price,
                pc.name AS cat_name, pc.theme_preset AS cat_preset, pc.accent_color AS cat_accent
         FROM video_projects vp
         LEFT JOIN generated_contents gc ON gc.id=vp.generated_content_id
         LEFT JOIN affiliate_products ap ON ap.id=gc.affiliate_product_id
         LEFT JOIN product_categories pc ON pc.id=COALESCE(vp.product_category_id, gc.product_category_id)
         WHERE vp.id=$1",
    )
    .bind(project_id)
    .fetch_one(&*ctx.pool)
    .await
    .map_err(|_| AppError::NotFound(format!("video_projects id={project_id}")))?;

    let ffmpeg = resolve_binary(&ctx.cfg.ffmpeg_binary, "ffmpeg");

    // 1. Stage voiceover
    let mut voiceover_rel: Option<String> = None;
    let vo_id: Option<i64> = vp_row.try_get("voiceover_asset_id").ok().flatten();
    if let Some(vid) = vo_id {
        if let Ok(Some(file_path)) = sqlx::query_scalar::<_, String>(
            "SELECT file_path FROM media_assets WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(vid)
        .fetch_optional(&*ctx.pool)
        .await
        {
            let src = ctx.storage_dir.join(&file_path);
            if src.is_file() {
                let dest = staging_dir.join("voiceover.wav");
                let norm = tokio::process::Command::new(&ffmpeg)
                    .args(["-y", "-i"])
                    .arg(&src)
                    .args(["-af", "loudnorm=I=-16:TP=-1.5:LRA=11", "-c:a", "pcm_s16le"])
                    .arg(&dest)
                    .output()
                    .await;
                if norm.map(|o| o.status.success()).unwrap_or(false) && dest.is_file() {
                    voiceover_rel = Some(format!("_staging/{staging_key}/voiceover.wav"));
                } else if tokio::fs::copy(&src, &dest).await.is_ok() {
                    voiceover_rel = Some(format!("_staging/{staging_key}/voiceover.wav"));
                }
            }
        }
    }

    // 2. Stage optional BG music
    let mut bg_music_rel: Option<String> = None;
    let bg_id: Option<i64> = vp_row.try_get("bg_music_asset_id").ok().flatten();
    if let Some(bid) = bg_id {
        if let Ok(Some(file_path)) = sqlx::query_scalar::<_, String>(
            "SELECT file_path FROM media_assets WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(bid)
        .fetch_optional(&*ctx.pool)
        .await
        {
            let src = ctx.storage_dir.join(&file_path);
            if src.is_file() {
                let ext = Path::new(&file_path).extension().and_then(|e| e.to_str()).unwrap_or("mp3");
                let dest_name = format!("bgmusic.{ext}");
                if tokio::fs::copy(&src, staging_dir.join(&dest_name)).await.is_ok() {
                    bg_music_rel = Some(format!("_staging/{staging_key}/{dest_name}"));
                }
            }
        }
    }

    // 3. Stage scenes
    let scene_rows = sqlx::query(
        "SELECT vs.id, vs.scene_order, vs.title, vs.overlay_text, vs.narration_segment,
                vs.duration_seconds::float8 AS duration_seconds, vs.transition_type, vs.motion_effect,
                vs.highlight_keywords, ma.asset_type AS ma_type, ma.file_path AS ma_path
         FROM video_scenes vs
         LEFT JOIN media_assets ma ON ma.id=vs.media_asset_id AND ma.deleted_at IS NULL
         WHERE vs.video_project_id=$1 ORDER BY vs.scene_order, vs.id",
    )
    .bind(project_id)
    .fetch_all(&*ctx.pool)
    .await?;

    let mut scenes_payload = Vec::new();
    let mut total_duration = 0.0;

    for (idx, s) in scene_rows.iter().enumerate() {
        let mut media_path: Option<String> = None;
        let mut media_type = "none".to_string();

        let ma_type: Option<String> = s.try_get("ma_type").ok().flatten();
        let ma_path: Option<String> = s.try_get("ma_path").ok().flatten();
        if let (Some(t), Some(fp)) = (ma_type, ma_path) {
            let src = ctx.storage_dir.join(&fp);
            if src.is_file() {
                let ext = Path::new(&fp)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("jpg")
                    .to_ascii_lowercase();
                if t == "video" {
                    media_type = "video".into();
                    let dest_name = format!("scene-{idx}.mp4");
                    let dest = staging_dir.join(&dest_name);
                    if ext == "mov" {
                        let conv = tokio::process::Command::new(&ffmpeg)
                            .args(["-y", "-i"])
                            .arg(&src)
                            .args(["-c:v", "libx264", "-preset", "veryfast", "-an", "-pix_fmt", "yuv420p"])
                            .arg(&dest)
                            .output()
                            .await;
                        if conv.map(|o| o.status.success()).unwrap_or(false) {
                            media_path = Some(format!("_staging/{staging_key}/{dest_name}"));
                        } else if tokio::fs::copy(&src, &dest).await.is_ok() {
                            media_path = Some(format!("_staging/{staging_key}/{dest_name}"));
                        }
                    } else if tokio::fs::copy(&src, &dest).await.is_ok() {
                        media_path = Some(format!("_staging/{staging_key}/{dest_name}"));
                    }
                } else if t == "image" {
                    media_type = "image".into();
                    let dest_name = format!("scene-{idx}.{ext}");
                    if tokio::fs::copy(&src, staging_dir.join(&dest_name)).await.is_ok() {
                        media_path = Some(format!("_staging/{staging_key}/{dest_name}"));
                    }
                }
            }
        }

        let dur = s.try_get::<Option<f64>, _>("duration_seconds").ok().flatten().unwrap_or(3.0).max(1.0);
        total_duration += dur;

        scenes_payload.push(json!({
            "id": s.try_get::<i64, _>("id").unwrap_or(0),
            "order": s.try_get::<i32, _>("scene_order").unwrap_or((idx + 1) as i32),
            "title": s.try_get::<Option<String>, _>("title").ok().flatten().unwrap_or_default(),
            "overlayText": s.try_get::<Option<String>, _>("overlay_text").ok().flatten().unwrap_or_default(),
            "narrationSegment": s.try_get::<Option<String>, _>("narration_segment").ok().flatten().unwrap_or_default(),
            "durationSeconds": dur,
            "mediaPath": media_path,
            "mediaType": media_type,
            "transitionType": s.try_get::<Option<String>, _>("transition_type").ok().flatten().unwrap_or_else(|| "fade".into()),
            "motionEffect": s.try_get::<Option<String>, _>("motion_effect").ok().flatten().unwrap_or_else(|| "zoom_in".into()),
            "highlightKeywords": s.try_get::<Option<Value>, _>("highlight_keywords").ok().flatten().unwrap_or_else(|| json!([])),
        }));
    }

    if scenes_payload.is_empty() {
        return Err(AppError::Message("Proyek video tidak memiliki scene.".into()));
    }

    let sub_rows = sqlx::query(
        "SELECT id, segment_order, start_seconds::float8 AS start_seconds, end_seconds::float8 AS end_seconds, text, highlight_words
         FROM subtitle_segments WHERE video_project_id=$1 ORDER BY segment_order, id",
    )
    .bind(project_id)
    .fetch_all(&*ctx.pool)
    .await
    .unwrap_or_default();

    let subtitles_payload: Vec<Value> = sub_rows
        .iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>("id").unwrap_or(0),
                "order": r.try_get::<i32, _>("segment_order").unwrap_or(0),
                "startSeconds": r.try_get::<Option<f64>, _>("start_seconds").ok().flatten().unwrap_or(0.0),
                "endSeconds": r.try_get::<Option<f64>, _>("end_seconds").ok().flatten().unwrap_or(2.0),
                "text": r.try_get::<Option<String>, _>("text").ok().flatten().unwrap_or_default(),
                "highlightWords": r.try_get::<Option<Value>, _>("highlight_words").ok().flatten().unwrap_or_else(|| json!([])),
            })
        })
        .collect();

    let cat_label = vp_row
        .try_get::<Option<String>, _>("cat_name")
        .ok()
        .flatten()
        .or_else(|| vp_row.try_get::<Option<String>, _>("gc_category").ok().flatten())
        .unwrap_or_else(|| "General Product".into());
    let preset = vp_row
        .try_get::<Option<String>, _>("visual_theme_preset")
        .ok()
        .flatten()
        .or_else(|| vp_row.try_get::<Option<String>, _>("cat_preset").ok().flatten())
        .unwrap_or_else(|| "neutral_studio".into());
    let cat_accent: Option<String> = vp_row.try_get("cat_accent").ok().flatten();
    let tokens = theme_tokens(
        &preset,
        cat_accent.as_deref().filter(|c| !c.is_empty() && *c != "#00000000"),
    );

    let sub_style = vp_row.try_get::<Option<Value>, _>("subtitle_style").ok().flatten().unwrap_or_else(|| json!({}));
    let product_name = vp_row.try_get::<Option<String>, _>("product_name").ok().flatten().unwrap_or_default();
    let price_text = vp_row
        .try_get::<Option<f64>, _>("product_price")
        .ok()
        .flatten()
        .map(|p| format!("Rp{p:.0}"))
        .unwrap_or_default();
    let composition_id = vp_row
        .try_get::<Option<String>, _>("composition_id")
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ProductShowcase".into());

    let props = json!({
        "title": vp_row.try_get::<String, _>("title").unwrap_or_default(),
        "category": cat_label,
        "subcategory": vp_row.try_get::<Option<String>, _>("gc_subcategory").ok().flatten().unwrap_or_default(),
        "productName": product_name,
        "priceText": price_text,
        "contentFormat": vp_row.try_get::<Option<String>, _>("gc_format").ok().flatten().unwrap_or_else(|| "product_showcase".into()),
        "experienceMode": vp_row.try_get::<Option<String>, _>("gc_exp_mode").ok().flatten().unwrap_or_else(|| "research_based".into()),
        "disclosureText": vp_row.try_get::<Option<String>, _>("gc_disclosure").ok().flatten().unwrap_or_default(),
        "brandName": ctx.cfg.brand_handle,
        "brandTagline": cat_label,
        "ctaText": vp_row.try_get::<Option<String>, _>("cta_text").ok().flatten().unwrap_or_default(),
        "templateSlug": vp_row.try_get::<Option<String>, _>("template_slug").ok().flatten().unwrap_or_else(|| "product_showcase".into()),
        "categoryTheme": tokens,
        "fps": vp_row.try_get::<i16, _>("fps").unwrap_or(30),
        "totalDurationSeconds": ((total_duration.max(3.0)) * 100.0).round() / 100.0,
        "voiceoverPath": voiceover_rel,
        "voiceoverVolume": vp_row.try_get::<Option<f64>, _>("voiceover_volume").ok().flatten().unwrap_or(1.0),
        "bgMusicPath": bg_music_rel,
        "bgMusicVolume": vp_row.try_get::<Option<f64>, _>("bg_music_volume").ok().flatten().unwrap_or(0.15),
        "scenes": scenes_payload,
        "subtitles": subtitles_payload,
        "subtitleStyle": {
            "enabled": vp_row.try_get::<Option<bool>, _>("subtitle_enabled").ok().flatten().unwrap_or(true),
            "position": sub_style["position"].as_str().unwrap_or("bottom"),
            "fontSize": sub_style["fontSize"].as_i64().unwrap_or(44),
            "highlightColor": sub_style["highlightColor"].as_str().unwrap_or(tokens["accentColor"].as_str().unwrap_or("#38BDF8")),
        },
    });

    Ok((composition_id, props))
}

async fn set_job(ctx: &RenderCtx, id: i64, status: &str, stage: &str, pct: i16) -> AppResult<()> {
    sqlx::query("UPDATE video_render_jobs SET status=$2, stage=$3, progress_percent=$4, started_at=COALESCE(started_at,now()), updated_at=now() WHERE id=$1")
        .bind(id)
        .bind(status)
        .bind(stage)
        .bind(pct)
        .execute(&*ctx.pool)
        .await?;
    Ok(())
}

async fn set_project(ctx: &RenderCtx, id: i64, status: &str) -> AppResult<()> {
    sqlx::query("UPDATE video_projects SET status=$2, updated_at=now() WHERE id=$1")
        .bind(id)
        .bind(status)
        .execute(&*ctx.pool)
        .await?;
    Ok(())
}

async fn render_remotion(
    ctx: &RenderCtx,
    render_job_id: i64,
    composition: &str,
    props: &Path,
    output: &Path,
) -> AppResult<()> {
    let root = project_root();
    let remotion_dir = root.join(&ctx.cfg.remotion_project_path);
    let cli_js = remotion_dir
        .join("node_modules")
        .join("@remotion")
        .join("cli")
        .join("remotion-cli.js");
    if !cli_js.is_file() {
        return Err(AppError::Upstream(format!(
            "Remotion belum terpasang di {}. Jalankan `npm install` di folder remotion/.",
            remotion_dir.display()
        )));
    }

    let props_abs = props.canonicalize().unwrap_or_else(|_| props.to_path_buf());
    let output_abs = if output.is_absolute() {
        output.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(output)
    };

    let concurrency = std::env::var("REMOTION_CONCURRENCY")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(2)
        .clamp(1, 4);

    let mut cmd = tokio::process::Command::new("node");
    cmd.arg(&cli_js)
        .arg("render")
        .arg("src/index.ts")
        .arg(composition)
        .arg(&output_abs)
        .arg(format!("--props={}", props_abs.display()))
        .arg("--codec=h264")
        .arg("--audio-codec=aac")
        .arg("--pixel-format=yuv420p")
        .arg(format!("--concurrency={concurrency}"))
        .arg("--overwrite")
        .arg("--log=info")
        .current_dir(&remotion_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(browser) = find_browser_executable() {
        cmd.arg(format!("--browser-executable={browser}"));
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::Upstream(format!("Remotion tidak bisa dijalankan: {e}")))?;

    let mut err_tail = String::new();
    if let Some(stderr) = child.stderr.take() {
        let pool = ctx.pool.clone();
        let mut lines = BufReader::new(stderr).lines();
        let mut last_pct = 18i16;
        while let Ok(Some(line)) = lines.next_line().await {
            if err_tail.len() > 1500 {
                err_tail.clear();
            }
            err_tail.push_str(&line);
            err_tail.push('\n');
            if let Some(pct) = parse_remotion_progress(&line) {
                if pct > last_pct {
                    last_pct = pct;
                    let _ = sqlx::query(
                        "UPDATE video_render_jobs SET progress_percent=$2, stage='rendering_frames', updated_at=now() WHERE id=$1",
                    )
                    .bind(render_job_id)
                    .bind(pct)
                    .execute(&*pool)
                    .await;
                }
            } else if line.contains("Stitching") {
                let _ = sqlx::query(
                    "UPDATE video_render_jobs SET progress_percent=94, stage='stitching_mp4', updated_at=now() WHERE id=$1",
                )
                .bind(render_job_id)
                .execute(&*pool)
                .await;
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| AppError::Upstream(format!("Menunggu proses Remotion gagal: {e}")))?;

    if !status.success() || !output_abs.is_file() {
        return Err(AppError::Upstream(format!(
            "Render Remotion gagal: {}",
            err_tail.chars().rev().take(600).collect::<String>().chars().rev().collect::<String>()
        )));
    }
    Ok(())
}

fn parse_remotion_progress(line: &str) -> Option<i16> {
    let idx = line.find("Rendered ")?;
    let rest = &line[idx + 9..];
    let token = rest.split_whitespace().next()?;
    let (cur_s, tot_s) = token.split_once('/')?;
    let cur = cur_s.parse::<f64>().ok()?;
    let tot = tot_s.parse::<f64>().ok()?.max(1.0);
    let pct = (18.0 + (cur / tot) * 74.0).round() as i16;
    Some(pct.clamp(18, 92))
}

async fn probe_video(ctx: &RenderCtx, path: &Path) -> AppResult<Value> {
    let ffprobe = resolve_binary(&ctx.cfg.ffprobe_binary, "ffprobe");
    let out = tokio::process::Command::new(&ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate,codec_name",
            "-show_entries",
            "format=duration",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;
    let body: Value = serde_json::from_slice(&out.stdout).unwrap_or(json!({}));
    let stream = &body["streams"][0];
    let fps = stream["r_frame_rate"]
        .as_str()
        .and_then(|f| f.split_once('/'))
        .and_then(|(a, b)| a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).map(|(x, y)| if y > 0.0 { x / y } else { 30.0 }))
        .unwrap_or(30.0);
    Ok(json!({
        "width": stream["width"].as_i64().unwrap_or(1080),
        "height": stream["height"].as_i64().unwrap_or(1920),
        "fps": fps,
        "video_codec": stream["codec_name"].as_str(),
        "duration_seconds": body["format"]["duration"].as_str(),
    }))
}

async fn extract_thumbnail(ctx: &RenderCtx, video_path: &Path, thumb: &Path) -> AppResult<()> {
    if let Some(p) = thumb.parent() {
        tokio::fs::create_dir_all(p).await.ok();
    }
    let ffmpeg = resolve_binary(&ctx.cfg.ffmpeg_binary, "ffmpeg");
    let status = tokio::process::Command::new(&ffmpeg)
        .args(["-y", "-ss", "00:00:00.500", "-i"])
        .arg(video_path)
        .args(["-frames:v", "1", "-q:v", "3"])
        .arg(thumb)
        .output()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;
    if !status.status.success() {
        return Err(AppError::Upstream("Gagal ekstrak thumbnail".into()));
    }
    Ok(())
}

pub fn segment_indonesian_phrases(text: &str) -> Vec<String> {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return Vec::new();
    }
    let mut sentences: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in normalized.chars() {
        current.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                sentences.push(trimmed);
            }
            current.clear();
        }
    }
    let rem = current.trim().to_string();
    if !rem.is_empty() {
        sentences.push(rem);
    }

    let mut chunks: Vec<String> = Vec::new();
    for sentence in sentences {
        let words: Vec<&str> = sentence.split_whitespace().collect();
        if words.len() <= 8 {
            chunks.push(sentence);
            continue;
        }
        let mut buf: Vec<&str> = Vec::new();
        for w in words {
            buf.push(w);
            let ends_comma = w.ends_with(',') || w.ends_with(';');
            if buf.len() >= 7 || (ends_comma && buf.len() >= 4) {
                chunks.push(buf.join(" "));
                buf.clear();
            }
        }
        if !buf.is_empty() {
            if buf.len() <= 2 && !chunks.is_empty() {
                if let Some(last) = chunks.last_mut() {
                    last.push(' ');
                    last.push_str(&buf.join(" "));
                }
            } else {
                chunks.push(buf.join(" "));
            }
        }
    }
    chunks
}

pub fn pick_highlight_words(phrase: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    for w in phrase.split_whitespace() {
        let clean: String = w
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let lc = clean.to_ascii_lowercase();
        if clean.chars().count() >= 5
            && !STOPWORDS.contains(&lc.as_str())
            && !candidates.contains(&clean)
        {
            candidates.push(clean);
        }
        if candidates.len() >= 2 {
            break;
        }
    }
    candidates
}

fn format_srt_time(sec: f64) -> String {
    let s = sec.max(0.0);
    let total = s.floor() as u64;
    let ms = ((s - s.floor()) * 1000.0).round() as u64;
    let (total, ms) = if ms >= 1000 { (total + 1, 0) } else { (total, ms) };
    let hh = total / 3600;
    let mm = (total / 60) % 60;
    let ss = total % 60;
    format!("{hh:02}:{mm:02}:{ss:02},{ms:03}")
}

pub async fn export_srt(pool: &PgPool, project_id: i64) -> AppResult<String> {
    let rows: Vec<(f64, f64, String)> = sqlx::query_as(
        "SELECT start_seconds::float8, end_seconds::float8, text FROM subtitle_segments WHERE video_project_id=$1 ORDER BY segment_order, id",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    let mut lines = Vec::with_capacity(rows.len());
    for (idx, (start, end, text)) in rows.iter().enumerate() {
        lines.push(format!(
            "{}\n{} --> {}\n{}\n",
            idx + 1,
            format_srt_time(*start),
            format_srt_time(*end),
            text.trim()
        ));
    }
    let rel = format!("renders/subtitles/project-{project_id}.srt");
    let abs = crate::services::storage_path(&rel);
    tokio::fs::write(&abs, lines.join("\n"))
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;
    let _ = sqlx::query("UPDATE video_projects SET subtitle_path=$2, updated_at=now() WHERE id=$1")
        .bind(project_id)
        .bind(&rel)
        .execute(pool)
        .await;
    Ok(rel)
}

pub async fn generate_subtitles_from_text(
    pool: &PgPool,
    project_id: i64,
    narration: &str,
    total_duration: f64,
) -> AppResult<usize> {
    let mut phrases = segment_indonesian_phrases(narration);
    if phrases.is_empty() {
        phrases.push("AVIA Studio".to_string());
    }
    let total_dur = total_duration.max(3.0);
    let counts: Vec<usize> = phrases
        .iter()
        .map(|p| p.split_whitespace().count().max(1))
        .collect();
    let sum_words: f64 = counts.iter().sum::<usize>().max(1) as f64;

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM subtitle_segments WHERE video_project_id=$1")
        .bind(project_id)
        .execute(&mut *tx)
        .await?;

    let mut cursor = 0.0;
    for (idx, phrase) in phrases.iter().enumerate() {
        let is_last = idx + 1 == phrases.len();
        let share = (counts[idx] as f64 / sum_words) * total_dur;
        let mut end = if is_last {
            (total_dur * 100.0).round() / 100.0
        } else {
            ((cursor + share.max(1.1)).min(total_dur) * 100.0).round() / 100.0
        };
        if end <= cursor {
            end = ((cursor + 0.8) * 100.0).round() / 100.0;
        }
        let hwords = json!(pick_highlight_words(phrase));
        sqlx::query(
            "INSERT INTO subtitle_segments (video_project_id,segment_order,start_seconds,end_seconds,text,highlight_words,timing_source,created_at,updated_at) \
             VALUES ($1,$2,$3::numeric,$4::numeric,$5,$6,'estimated',now(),now())",
        )
        .bind(project_id)
        .bind((idx + 1) as i32)
        .bind(((cursor * 100.0).round() / 100.0).to_string())
        .bind(end.to_string())
        .bind(phrase)
        .bind(&hwords)
        .execute(&mut *tx)
        .await?;
        cursor = end;
    }
    tx.commit().await?;
    let _ = export_srt(pool, project_id).await;
    Ok(phrases.len())
}

pub async fn regenerate_subtitles(
    pool: &PgPool,
    project_id: i64,
    user_id: i64,
    duration_override: Option<f64>,
) -> AppResult<(usize, f64)> {
    let project: Option<(Option<i64>, Option<f64>, Option<f64>)> = sqlx::query_as(
        "SELECT vp.generated_content_id, vp.duration_seconds::float8, vo.duration_seconds::float8
         FROM video_projects vp
         LEFT JOIN media_assets vo ON vo.id=vp.voiceover_asset_id
         WHERE vp.id=$1 AND vp.user_id=$2 AND vp.deleted_at IS NULL",
    )
    .bind(project_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let (content_id, project_duration, vo_duration) =
        project.ok_or_else(|| AppError::NotFound("video project".into()))?;
    let content_id = content_id.ok_or_else(|| AppError::NotFound("generated_content untuk project".into()))?;
    let narration: Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT script_text, hook, opening, main_narration, supporting_explanation, closing, cta \
         FROM generated_contents WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
    )
    .bind(content_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    let (script, hook, opening, main, support, closing, cta) =
        narration.ok_or_else(|| AppError::NotFound("generated_content".into()))?;
    let text = script
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            [hook, opening, main, support, closing, cta]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
        });
    if text.split_whitespace().next().is_none() {
        return Err(AppError::Message("Narasi konten kosong; buat skrip dulu.".into()));
    }
    let duration = duration_override
        .filter(|d| d.is_finite() && *d > 0.0)
        .or(vo_duration.filter(|d| *d > 0.5))
        .unwrap_or(project_duration.unwrap_or(30.0).max(1.0));

    let count = generate_subtitles_from_text(pool, project_id, &text, duration).await?;
    activity_logs::log(
        pool,
        Some(user_id),
        "video",
        "subtitles_regenerated",
        &format!("{count} subtitle project #{project_id} dibangkitkan dari narasi."),
        "info",
        Some(json!({ "project_id": project_id, "segments": count })),
    )
    .await;
    Ok((count, duration))
}

async fn cleanup_staging(ctx: &RenderCtx, render_job_id: i64) -> AppResult<()> {
    let root = project_root();
    let remotion_staging = root
        .join(&ctx.cfg.remotion_project_path)
        .join("public")
        .join("_staging")
        .join(format!("job-{render_job_id}"));
    if remotion_staging.is_dir() {
        let _ = tokio::fs::remove_dir_all(&remotion_staging).await;
    }
    let legacy_staging = ctx.storage_dir.join(format!("renders/staging/job-{render_job_id}"));
    if legacy_staging.is_dir() {
        let _ = tokio::fs::remove_dir_all(&legacy_staging).await;
    }
    Ok(())
}
