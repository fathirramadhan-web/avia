use crate::error::{AppError, AppResult};
use crate::modules::ai_core;
use serde_json::{json, Value};
use sqlx::PgPool;

pub const NARRATION_STYLES: &[&str] = &[
    "edukatif",
    "santai",
    "storytelling",
    "review_produk",
    "persuasif",
    "fun_facts",
];
pub const DURATIONS: &[i64] = &[15, 30, 45, 60, 90];
pub const REGENERABLE_SECTIONS: &[&str] = &[
    "hook",
    "opening",
    "main_narration",
    "supporting_explanation",
    "closing",
    "cta",
];
pub const CONTENT_FORMATS: &[&str] = &[
    "product_review",
    "product_introduction",
    "unboxing",
    "problem_solution",
    "product_comparison",
    "top_recommendations",
    "educational_content",
    "product_showcase",
    "features_benefits",
    "deal_highlights",
    "buying_guide",
    "storytelling",
    "faq",
    "tutorial",
];
pub const MARKETING_ANGLES: &[&str] = &[
    "auto",
    "problem_solving",
    "feature_focused",
    "price_value",
    "comparison",
    "convenience",
    "educational",
    "curiosity",
    "gift_recommendation",
    "lifestyle",
    "practical_demonstration",
];

pub fn narration_style_label(style: &str) -> &'static str {
    match style {
        "edukatif" => "Edukatif",
        "santai" => "Santai dan Natural",
        "storytelling" => "Storytelling",
        "review_produk" => "Review Produk",
        "persuasif" => "Persuasif",
        "fun_facts" => "Fun Facts",
        _ => "Edukatif",
    }
}

pub fn content_format_label(fmt: &str) -> &'static str {
    match fmt {
        "product_review" => "Product Review",
        "product_introduction" => "Product Introduction",
        "unboxing" => "Unboxing",
        "problem_solution" => "Problem & Solution",
        "product_comparison" => "Product Comparison",
        "top_recommendations" => "Top Recommendations",
        "educational_content" => "Educational Content",
        "product_showcase" => "Product Showcase",
        "features_benefits" => "Features & Benefits",
        "deal_highlights" => "Best Deal / Product Highlights",
        "buying_guide" => "Buying Guide",
        "storytelling" => "Storytelling",
        "faq" => "Frequently Asked Questions",
        "tutorial" => "Tutorial / How to Use",
        _ => "Product Review",
    }
}

pub fn recommended_template_for_format(fmt: &str) -> (&'static str, &'static str) {
    match fmt {
        "product_review" => ("product_review", "ProductReview"),
        "unboxing" => ("unboxing_style", "UnboxingStyle"),
        "problem_solution" => ("problem_solution", "ProblemSolution"),
        "product_comparison" => ("product_comparison", "ProductComparison"),
        "top_recommendations" => ("top_recommendations", "TopRecommendations"),
        "educational_content" | "buying_guide" | "faq" | "tutorial" => {
            ("educational_explainer", "EducationalExplainer")
        }
        "features_benefits" => ("product_features", "ProductFeatures"),
        "deal_highlights" => ("deal_highlights", "DealHighlights"),
        "storytelling" => ("storytelling", "Storytelling"),
        _ => ("product_showcase", "ProductShowcase"),
    }
}

pub fn word_budget_for_duration(seconds: i64) -> String {
    match seconds {
        s if s <= 15 => "30-40 kata total".to_string(),
        s if s <= 30 => "65-80 kata total".to_string(),
        s if s <= 45 => "100-115 kata total".to_string(),
        s if s <= 60 => "130-150 kata total".to_string(),
        _ => "190-220 kata total".to_string(),
    }
}

pub fn category_guidance(category: &str) -> String {
    let lower = category.to_ascii_lowercase();
    if lower.contains("electronic") || lower.contains("gadget") {
        "Fokus kategori Electronics & Gadgets: jelaskan masalah pengguna, fitur utama yang nyata, spesifikasi penting (hanya dari data yang diberikan), kelebihan & keterbatasan praktis, serta CTA informatif.".into()
    } else if lower.contains("fashion") || lower.contains("apparel") {
        "Fokus kategori Fashion & Apparel: bahas model/desain, bahan (hanya jika diketahui), kenyamanan/kegunaan, inspirasi gaya pemakaian, kecocokan target pengguna, dan CTA natural.".into()
    } else if lower.contains("beauty") || lower.contains("skincare") {
        "Fokus kategori Beauty & Skincare: jelaskan fungsi produk berdasarkan informasi resmi/input, kandungan hanya jika tersedia & terverifikasi, cara pakai jika diketahui, serta cantumkan batasan klaim (tidak menjanjikan hasil medis/instan tanpa bukti).".into()
    } else if lower.contains("health") || lower.contains("personal care") {
        "Fokus kategori Health & Personal Care: jelaskan fungsi umum sesuai data resmi/input, cara pemakaian, dan WAJIB hindari klaim medis/penyembuhan yang tidak terverifikasi.".into()
    } else if lower.contains("home") || lower.contains("living") || lower.contains("kitchen") || lower.contains("household") {
        "Fokus kategori Home/Kitchen & Household: jelaskan fungsi harian, masalah rumah tangga yang dibantu, kepraktisan pemakaian, detail fitur penting, dan CTA natural.".into()
    } else if lower.contains("automotive") {
        "Fokus kategori Automotive & Accessories: bahas kecocokan kendaraan (jika diketahui), fungsi praktis berkendara/perawatan, fitur keamanan/material dari data tersedia, dan CTA.".into()
    } else if lower.contains("sport") || lower.contains("outdoor") {
        "Fokus kategori Sports & Outdoor: bahas skenario aktivitas, kenyamanan & daya tahan sesuai data tersedia, target pemula/aktif, dan keterbatasan produk.".into()
    } else if lower.contains("pet") {
        "Fokus kategori Pet Supplies: bahas kebutuhan hewan peliharaan, keamanan bahan/ukuran sesuai data tersedia, cara pakai, dan catatan kecocokan jenis/usia hewan.".into()
    } else if lower.contains("food") || lower.contains("beverage") {
        "Fokus kategori Food & Beverage: bahas profil rasa/varian hanya jika diketahui, komposisi/kemasan/cara penyajian dari data tersedia, hindari klaim rasa seolah sudah mencicipi bila belum mencoba.".into()
    } else if lower.contains("plant") || lower.contains("garden") || lower.contains("tanaman") {
        "Fokus kategori Plants & Gardening: bahas fungsi perawatan tanaman/media/alat, manfaat praktis untuk kesehatan tanaman atau hobi berkebun, hindari klaim botani/pestisida tak berdasar.".into()
    } else {
        format!("Fokus kategori {category}: sesuaikan alur narasi dengan konteks produk, manfaat fungsional nyata, spesifikasi yang diketahui, hal yang perlu diperhatikan sebelum membeli, dan CTA natural.")
    }
}

pub fn honesty_rules(mode: &str, experience_notes: Option<&Value>) -> String {
    if mode == "first_hand" {
        let mut facts = Vec::new();
        if let Some(notes) = experience_notes {
            for (k, label) in [
                ("usage_experience", "Pengalaman pemakaian nyata"),
                ("felt_pros", "Kelebihan yang benar-benar dirasakan"),
                ("found_cons", "Kekurangan yang ditemukan"),
                ("visible_results", "Hasil penggunaan yang dapat ditampilkan"),
            ] {
                if let Some(v) = notes[k].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    facts.push(format!("- {label}: {v}"));
                }
            }
        }
        let detail_block = if facts.is_empty() {
            "- Pengguna menandai pernah mencoba produk, namun detail pengalaman spesifik belum diisi. JANGAN mengarang detail hasil/pengalaman tambahan di luar data produk.".to_string()
        } else {
            facts.join("\n")
        };
        format!(
            "MODE KEJUJURAN: FIRST-HAND PRODUCT EXPERIENCE (Pengguna pernah mencoba produk).\n\
             - Anda BOLEH menyusun narasi sudut pandang pengalaman HANYA berdasarkan fakta pengalaman yang benar-benar diberikan pengguna di bawah ini:\n\
             {detail_block}\n\
             - DILARANG menambahkan pengalaman pribadi, hasil uji coba, atau testimoni fiktif yang tidak disebutkan pengguna."
        )
    } else {
        "MODE KEJUJURAN: RESEARCH-BASED PRODUCT CONTENT (Pengguna BELUM pernah mencoba produk ini).\n\
         - Gunakan pendekatan berbasis riset, informasi produk resmi/manual yang tersedia, fitur, fungsi, perbandingan data, atau hal yang perlu diperhatikan sebelum membeli.\n\
         - DILARANG KERAS menulis kalimat yang memberi kesan pengguna sudah mencoba/memakai produk ini!\n\
         - HINDARI mutlak frasa seperti: \"Saya sudah mencoba produk ini\", \"Setelah saya gunakan\", \"Menurut pengalaman saya\", \"Saya pakai setiap hari\", \"Rasanya enak banget waktu saya coba\", atau klaim pengalaman pribadi sejenis.\n\
         - Gunakan frasa jujur berbasis informasi, misalnya: \"Berdasarkan informasi produk...\", \"Dari spesifikasinya...\", \"Hal yang menarik untuk dicek sebelum beli...\", \"Cocok dipertimbangkan jika kamu butuh...\"."
            .to_string()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_script_prompt(
    title: &str,
    category: &str,
    subcategory: Option<&str>,
    target_audience: &str,
    narration_style: &str,
    duration: i64,
    content_format: &str,
    marketing_angle: &str,
    experience_mode: &str,
    experience_notes: Option<&Value>,
    product_context: &str,
    idea_context: &str,
) -> Vec<Value> {
    let guidance = category_guidance(category);
    let honesty = honesty_rules(experience_mode, experience_notes);
    let scene_count = if duration <= 15 {
        3
    } else if duration <= 30 {
        4
    } else if duration <= 45 {
        5
    } else {
        6
    };
    let budget = word_budget_for_duration(duration);
    let style_label = narration_style_label(narration_style);
    let format_label = content_format_label(content_format);

    let system = format!(
        "Anda adalah Universal TikTok Affiliate Scriptwriter profesional berbahasa Indonesia untuk video pendek vertikal 9:16.\n\
         Konten 100% mengikuti kategori & konteks produk yang sedang dibuat — JANGAN memaksakan topik tanaman untuk kategori non-tanaman.\n\n\
         {guidance}\n\n{honesty}\n\n\
         ATURAN PENULISAN & KEPATUHAN:\n\
         1. Bahasa Indonesia natural, mengalir seperti percakapan kreator TikTok Indonesia, tidak kaku/robotik, tidak berulang.\n\
         2. Hindari klaim berlebihan tanpa dasar seperti \"wajib beli\", \"paling bagus sedunia\", \"termurah\", atau klaim medis/hasil instan tanpa bukti.\n\
         3. DILARANG mengarang harga, spesifikasi, garansi, sertifikasi, atau fitur yang tidak ada pada data input.\n\
         4. Jika ini konten produk affiliate, isi `disclosure_text` dengan disclosure singkat & jelas (mis. \"Tautan produk tersedia di keranjang kuning (affiliate).\").\n\
         5. Panjang total narasi lisan (hook + opening + main_narration + supporting_explanation + closing + cta): sekitar {budget} agar pas untuk durasi {duration} detik.\n\
         6. Visual scene suggestions HARUS relevan dengan kategori produk ({category}).\n\
         7. Kembalikan HANYA JSON valid dengan struktur persis:\n\
         {{\"title\": string, \"selected_angle\": string, \"hook\": string, \"opening\": string, \
         \"main_narration\": string, \"supporting_explanation\": string, \"closing\": string, \"cta\": string, \
         \"caption\": string, \"hashtags\": [string], \"disclosure_text\": string, \
         \"suggested_visual_scenes\": [{{\"scene_order\": number, \"title\": string, \"narration_segment\": string, \
         \"overlay_text\": string, \"visual_recommendation\": string, \"highlight_keywords\": [string]}}], \
         \"qc_report\": {{\"word_count\": number, \"estimated_duration_seconds\": number, \"warnings\": [string]}}}}\n\
         Pastikan `suggested_visual_scenes` memiliki {scene_count} scene berurutan."
    );

    let mut lines = vec![
        format!("Judul / Topik: {title}"),
        format!(
            "Kategori Produk: {category}{}",
            subcategory.filter(|s| !s.trim().is_empty()).map(|s| format!(" — Subkategori: {s}")).unwrap_or_default()
        ),
        format!("Format Konten: {format_label} ({content_format})"),
        format!("Marketing Angle: {marketing_angle}"),
        format!("Gaya Narasi: {style_label} ({narration_style})"),
        format!("Target Durasi: {duration} detik"),
        format!("Target Audiens: {target_audience}"),
    ];
    if !idea_context.trim().is_empty() {
        lines.push(format!("Konteks Ide / Riset:\n{idea_context}"));
    }
    if !product_context.trim().is_empty() {
        lines.push(format!("Data Produk Terverifikasi/Input:\n{product_context}"));
    }

    vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": lines.join("\n")}),
    ]
}

#[derive(Debug, Default)]
pub struct GenerateScriptOpts {
    pub product_category_id: Option<i64>,
    pub subcategory: Option<String>,
    pub affiliate_product_id: Option<i64>,
    pub content_idea_id: Option<i64>,
    pub campaign_id: Option<i64>,
}

fn section_from_parsed(parsed: &Value, name: &str) -> String {
    if let Some(s) = parsed.get(name).and_then(Value::as_str) {
        return s.trim().to_string();
    }
    if let Some(arr) = parsed.get("sections").and_then(Value::as_array) {
        if let Some(found) = arr
            .iter()
            .find(|s| s.get("name").and_then(Value::as_str) == Some(name))
            .and_then(|s| s.get("text").and_then(Value::as_str))
        {
            return found.trim().to_string();
        }
    }
    String::new()
}

pub fn build_full_narration(
    hook: &str,
    opening: &str,
    main_narration: &str,
    supporting_explanation: &str,
    closing: &str,
    cta: &str,
) -> String {
    [hook, opening, main_narration, supporting_explanation, closing, cta]
        .into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[allow(clippy::too_many_arguments)]
pub async fn generate_script(
    pool: &PgPool,
    user_id: i64,
    title: &str,
    category: &str,
    target_audience: &str,
    narration_style: &str,
    duration: i64,
    content_format: &str,
    marketing_angle: &str,
    experience_mode: &str,
    experience_notes: Option<Value>,
    product_context: &str,
    preferred_provider: Option<String>,
) -> AppResult<i64> {
    generate_script_with_opts(
        pool,
        user_id,
        title,
        category,
        target_audience,
        narration_style,
        duration,
        content_format,
        marketing_angle,
        experience_mode,
        experience_notes,
        product_context,
        preferred_provider,
        GenerateScriptOpts::default(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn generate_script_with_opts(
    pool: &PgPool,
    user_id: i64,
    title: &str,
    category: &str,
    target_audience: &str,
    narration_style: &str,
    duration: i64,
    content_format: &str,
    marketing_angle: &str,
    experience_mode: &str,
    experience_notes: Option<Value>,
    product_context: &str,
    preferred_provider: Option<String>,
    opts: GenerateScriptOpts,
) -> AppResult<i64> {
    if !NARRATION_STYLES.contains(&narration_style) {
        return Err(AppError::Message(format!("Gaya narasi '{narration_style}' tidak dikenal.")));
    }
    if !DURATIONS.contains(&duration) {
        return Err(AppError::Message(format!("Durasi {duration}s tidak didukung. Pilihan: 15/30/45/60/90 detik.")));
    }
    if !CONTENT_FORMATS.contains(&content_format) {
        return Err(AppError::Message(format!("Format konten '{content_format}' tidak dikenal.")));
    }
    if !MARKETING_ANGLES.contains(&marketing_angle) {
        return Err(AppError::Message(format!("Marketing angle '{marketing_angle}' tidak dikenal.")));
    }
    let exp_mode = if experience_mode == "first_hand" {
        "first_hand"
    } else {
        "research_based"
    };

    let mut resolved_cat_id = opts.product_category_id;
    let mut resolved_cat_name = category.trim().to_string();
    let mut resolved_sub = opts.subcategory.clone().unwrap_or_default();
    let mut full_product_ctx = product_context.trim().to_string();
    let mut idea_ctx = String::new();
    let mut product_id = opts.affiliate_product_id;

    if let Some(iid) = opts.content_idea_id {
        let row: Option<(Option<i64>, Option<i64>, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<Value>)> =
            sqlx::query_as(
                "SELECT affiliate_product_id, product_category_id, category, subcategory, product_name, concept_summary, hook_concept, visual_recommendation, research_analysis
                 FROM content_ideas WHERE id=$1 AND user_id=$2 AND deleted_at IS NULL",
            )
            .bind(iid)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
        if let Some((apid, pcid, cat, sub, pname, concept, hook_c, vis, analysis)) = row {
            if product_id.is_none() {
                product_id = apid;
            }
            if resolved_cat_id.is_none() {
                resolved_cat_id = pcid;
            }
            if resolved_cat_name.is_empty() {
                resolved_cat_name = cat;
            }
            if resolved_sub.is_empty() {
                resolved_sub = sub.unwrap_or_default();
            }
            let mut parts = Vec::new();
            if let Some(c) = concept.filter(|s| !s.is_empty()) {
                parts.push(format!("Konsep ide: {c}"));
            }
            if let Some(h) = hook_c.filter(|s| !s.is_empty()) {
                parts.push(format!("Hook awal: {h}"));
            }
            if let Some(v) = vis.filter(|s| !s.is_empty()) {
                parts.push(format!("Saran visual: {v}"));
            }
            if let Some(usp) = analysis.as_ref().and_then(|a| a["unique_selling_point"].as_str()) {
                parts.push(format!("USP: {usp}"));
            }
            if let Some(p) = pname.filter(|s| !s.is_empty()) {
                if full_product_ctx.is_empty() {
                    full_product_ctx = format!("Produk dari riset: {p}");
                }
            }
            idea_ctx = parts.join("\n");
        }
    }

    if let Some(pid) = product_id {
        let row: Option<(String, String, Option<i64>, Option<String>, Option<String>, Option<String>, Option<Value>, Option<Value>, Option<String>, Option<String>, Option<String>, Option<String>)> =
            sqlx::query_as(
                "SELECT name, category, product_category_id, subcategory, brand, description, features, specifications, seller_name, data_source_type, price::text, commission_rate::text
                 FROM affiliate_products WHERE id=$1 AND (user_id=$2 OR user_id IS NULL) AND deleted_at IS NULL",
            )
            .bind(pid)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
        if let Some((pname, pcat, pcid, psub, brand, desc, feats, specs, seller, src, price, comm)) = row {
            if resolved_cat_id.is_none() {
                resolved_cat_id = pcid;
            }
            if resolved_cat_name.is_empty() {
                resolved_cat_name = pcat.clone();
            }
            if resolved_sub.is_empty() {
                resolved_sub = psub.clone().unwrap_or_default();
            }
            let prod_block = format!(
                "Nama Produk: {pname}\nKategori: {pcat}\nBrand: {}\nDeskripsi: {}\nFitur: {}\nSpesifikasi: {}\nHarga: {}\nKomisi: {}\nSeller: {}\nSumber Data: {}",
                brand.as_deref().unwrap_or("Tidak tersedia"),
                desc.as_deref().unwrap_or("Tidak tersedia"),
                feats.as_ref().map(|v| v.to_string()).unwrap_or_else(|| "Tidak tersedia".into()),
                specs.as_ref().map(|v| v.to_string()).unwrap_or_else(|| "Tidak tersedia".into()),
                price.map(|p| format!("Rp{p}")).unwrap_or_else(|| "Tidak tersedia".into()),
                comm.map(|c| format!("{c}%")).unwrap_or_else(|| "Tidak tersedia".into()),
                seller.as_deref().unwrap_or("Tidak tersedia"),
                src.as_deref().unwrap_or("manual_input"),
            );
            full_product_ctx = if full_product_ctx.is_empty() {
                prod_block
            } else {
                format!("{prod_block}\nCatatan tambahan:\n{full_product_ctx}")
            };
        }
    }

    if resolved_cat_id.is_none() && !resolved_cat_name.is_empty() {
        resolved_cat_id = crate::modules::product_catalog::resolve(pool, None, Some(&resolved_cat_name))
            .await
            .unwrap_or(None);
    }
    if resolved_cat_name.is_empty() {
        resolved_cat_name = "Other / General".to_string();
    }

    let messages = build_script_prompt(
        title,
        &resolved_cat_name,
        Some(&resolved_sub),
        target_audience,
        narration_style,
        duration,
        content_format,
        marketing_angle,
        exp_mode,
        experience_notes.as_ref(),
        &full_product_ctx,
        &idea_ctx,
    );

    let res = ai_core::chat_with_fallback(
        pool,
        &crate::config::AppConfig::from_env(),
        Some(user_id),
        messages,
        preferred_provider,
    )
    .await?;

    let text = res["text"].as_str().unwrap_or("");
    let parsed: Value = parse_ai_json(text)
        .ok_or_else(|| AppError::Upstream("AI tidak mengembalikan JSON skrip yang valid.".into()))?;

    let final_title = parsed["title"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(title)
        .chars()
        .take(220)
        .collect::<String>();

    let hook = section_from_parsed(&parsed, "hook");
    let opening = section_from_parsed(&parsed, "opening");
    let main_narration = section_from_parsed(&parsed, "main_narration");
    let supporting_explanation = section_from_parsed(&parsed, "supporting_explanation");
    let closing = section_from_parsed(&parsed, "closing");
    let cta = section_from_parsed(&parsed, "cta");
    let script_text = build_full_narration(
        &hook,
        &opening,
        &main_narration,
        &supporting_explanation,
        &closing,
        &cta,
    );

    let caption = parsed["caption"].as_str().unwrap_or("").trim().to_string();
    let hashtags = if parsed["hashtags"].is_array() {
        parsed["hashtags"].clone()
    } else {
        json!(["#tiktokshop", "#rekomendasi"])
    };
    let disclosure = parsed["disclosure_text"]
        .as_str()
        .unwrap_or("Tautan produk tersedia di keranjang kuning (affiliate).")
        .trim()
        .to_string();

    let chosen_angle = parsed["selected_angle"]
        .as_str()
        .filter(|a| MARKETING_ANGLES.contains(a) && *a != "auto")
        .unwrap_or_else(|| {
            if marketing_angle == "auto" {
                "problem_solving"
            } else {
                marketing_angle
            }
        });

    let suggested_scenes = if parsed["suggested_visual_scenes"].is_array() {
        parsed["suggested_visual_scenes"].clone()
    } else {
        json!([])
    };

    let qc = parsed["qc_report"].clone();
    let meta = json!({
        "provider_used": res["provider_used"],
        "model_used": res["model"],
        "fallback_used": res["fallback_used"],
        "script_sections": parsed,
    });

    let exp_notes_col = if exp_mode == "first_hand" {
        experience_notes.clone()
    } else {
        None
    };

    let row: (i64,) = sqlx::query_as(
        "INSERT INTO generated_contents (
            user_id, campaign_id, content_idea_id, affiliate_product_id,
            title, category, product_category_id, subcategory,
            target_audience, narration_style, content_format, marketing_angle,
            experience_mode, experience_notes, target_duration_seconds,
            hook, opening, main_narration, supporting_explanation, closing, cta, script_text,
            caption, hashtags, disclosure_text, suggested_visual_scenes,
            status, revision_count, qc_report, metadata, created_at, updated_at
         ) VALUES (
            $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,
            $16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26,'script_draft',0,$27,$28,now(),now()
         ) RETURNING id",
    )
    .bind(user_id)
    .bind(opts.campaign_id)
    .bind(opts.content_idea_id)
    .bind(product_id)
    .bind(&final_title)
    .bind(&resolved_cat_name)
    .bind(resolved_cat_id)
    .bind(if resolved_sub.is_empty() { None } else { Some(&resolved_sub) })
    .bind(target_audience)
    .bind(narration_style)
    .bind(content_format)
    .bind(chosen_angle)
    .bind(exp_mode)
    .bind(&exp_notes_col)
    .bind(duration as i32)
    .bind(&hook)
    .bind(&opening)
    .bind(&main_narration)
    .bind(&supporting_explanation)
    .bind(&closing)
    .bind(&cta)
    .bind(&script_text)
    .bind(&caption)
    .bind(&hashtags)
    .bind(&disclosure)
    .bind(&suggested_scenes)
    .bind(&qc)
    .bind(&meta)
    .fetch_one(pool)
    .await?;

    if let Some(iid) = opts.content_idea_id {
        let _ = sqlx::query(
            "UPDATE content_ideas SET saved_to_library=true, status='script_draft', updated_at=now() WHERE id=$1 AND user_id=$2",
        )
        .bind(iid)
        .bind(user_id)
        .execute(pool)
        .await;
    }

    crate::modules::activity_logs::log(
        pool,
        Some(user_id),
        "content_scripts",
        "script_generated",
        &format!("Naskah video '{final_title}' ({resolved_cat_name} · {content_format} · {duration}s) dibuat."),
        "info",
        Some(json!({ "generated_content_id": row.0, "experience_mode": exp_mode })),
    )
    .await;

    Ok(row.0)
}

pub fn parse_ai_json(text: &str) -> Option<Value> {
    let cleaned = text.trim();
    let candidate = if cleaned.starts_with("```") {
        let inner = cleaned.trim_start_matches("```json").trim_start_matches("```");
        inner.trim_end_matches("```").trim()
    } else {
        cleaned
    };
    if let Ok(v) = serde_json::from_str::<Value>(candidate) {
        return Some(v);
    }

    let start = candidate.find('{')?;
    let bytes = candidate.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, b) in bytes.iter().enumerate().skip(start) {
        match *b {
            b'\\' if in_str => {
                esc = !esc;
            }
            b'"' if !esc => in_str = !in_str,
            b'{' if !in_str => depth += 1,
            b'}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&candidate[start..=i]).ok();
                }
            }
            _ => {}
        }
        if *b != b'\\' {
            esc = false;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets_and_validation() {
        assert_eq!(word_budget_for_duration(30), "65-80 kata total");
        assert!(DURATIONS.contains(&30));
        assert!(!DURATIONS.contains(&20));
        assert!(CONTENT_FORMATS.contains(&"unboxing"));
    }
    #[test]
    fn prompt_has_honesty_rules() {
        let msgs = build_script_prompt(
            "t", "Beauty & Skincare", None, "audiens", "edukatif", 15, "tutorial", "auto",
            "research_based", None, "", "",
        );
        let sys = msgs[0]["content"].as_str().unwrap();
        assert!(sys.contains("RESEARCH-BASED"));
        assert!(sys.contains("DILARANG"));
        let notes = json!({ "usage_experience": "Dipakai 7 hari", "felt_pros": "Ringan" });
        let msgs2 = build_script_prompt(
            "t", "Beauty & Skincare", None, "audiens", "edukatif", 15, "tutorial", "auto",
            "first_hand", Some(&notes), "", "",
        );
        let sys2 = msgs2[0]["content"].as_str().unwrap();
        assert!(sys2.contains("FIRST-HAND"));
        assert!(sys2.contains("Dipakai 7 hari"));
    }
    #[test]
    fn json_extraction() {
        let v = parse_ai_json("blabla {\"hook\":\"h\"} blabla");
        assert_eq!(v.unwrap()["hook"], "h");
        let w = parse_ai_json("```json\n{\"hook\":\"x\"}\n```");
        assert_eq!(w.unwrap()["hook"], "x");
    }
}
