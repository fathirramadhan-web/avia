use crate::frontend::{esc, layout_with_query, status_badge};
use crate::modules::content_generation::{
    content_format_label, narration_style_label, CONTENT_FORMATS, DURATIONS, MARKETING_ANGLES,
    NARRATION_STYLES, REGENERABLE_SECTIONS,
};
use crate::modules::dashboard::theme_tokens;
use axum::response::Html;
use serde_json::Value;

const ALL_STATUSES: &[(&str, &str)] = &[
    ("idea", "Idea"),
    ("script_draft", "Script Draft"),
    ("voiceover_ready", "Voiceover Ready"),
    ("ready_to_render", "Ready to Render"),
    ("rendering", "Rendering"),
    ("video_ready", "Video Ready"),
    ("pending_approval", "Pending Approval"),
    ("approved", "Approved"),
    ("rejected", "Rejected"),
    ("archived", "Archived"),
];

const TEMPLATES: &[(&str, &str, &str)] = &[
    ("product_showcase", "ProductShowcase", "Full-bleed visual produk dengan Ken Burns halus."),
    ("product_features", "ProductFeatures", "Kartu daftar fitur terstruktur dan spesifikasi."),
    ("product_comparison", "ProductComparison", "Perbandingan objektif Opsi A vs B."),
    ("top_recommendations", "TopRecommendations", "Listicle bernomor #01, #02, #03."),
    ("problem_solution", "ProblemSolution", "Transisi Masalah -> Penyebab -> Solusi."),
    ("product_review", "ProductReview", "Ulasan fakta terverifikasi & catatan jujur."),
    ("educational_explainer", "EducationalExplainer", "Struktur edukasi dengan highlight kata kunci."),
    ("unboxing_style", "UnboxingStyle", "Gaya unboxing bertahap Paket -> Isi -> Kesan."),
    ("deal_highlights", "DealHighlights", "Sorotan nilai tambah & ringkasan harga."),
    ("storytelling", "Storytelling", "Aliran bab cerita hangat dengan crossfade."),
];

const THEME_PRESETS: &[(&str, &str)] = &[
    ("tech_dark", "Tech Dark (Electronics)"),
    ("fashion_editorial", "Editorial Warm (Fashion)"),
    ("beauty_soft", "Soft Rose (Beauty)"),
    ("health_clean", "Clean Teal (Health)"),
    ("home_warm", "Warm Sand (Home & Kitchen)"),
    ("auto_carbon", "Carbon Crimson (Automotive)"),
    ("sports_energy", "Energy Orange (Sports)"),
    ("food_terracotta", "Terracotta (Food)"),
    ("botanical_green", "Botanical Green (Plants)"),
    ("neutral_studio", "Neutral Studio (General)"),
];

const CATEGORY_TAGS: &[(&str, &str)] = &[
    ("product_photo", "Foto Produk Utama"),
    ("detail_closeup", "Foto Detail / Spesifikasi"),
    ("usage_demo", "Klip Demo Pemakaian"),
    ("unboxing_clip", "Klip Unboxing / Kemasan"),
    ("lifestyle_shot", "Foto / Klip Lifestyle"),
    ("bg_music", "Musik Latar Legal"),
];

#[allow(clippy::too_many_arguments)]
pub fn page_content_library(
    contents: &[Value],
    status_counts: &Value,
    categories: &[Value],
    products: &[Value],
    campaigns: &[Value],
    filters: &Value,
    selected: Option<&Value>,
    approval_logs: &[Value],
    query: Option<&str>,
) -> Html<String> {
    let total_all: i64 = status_counts
        .as_object()
        .map(|m| m.values().filter_map(|v| v.as_i64()).sum())
        .unwrap_or(contents.len() as i64);

    let active_st = filters["status"].as_str().unwrap_or("");
    let mut pills = format!(
        "<a href=\"/content\" class=\"pill{}\">Semua ({total_all})</a>",
        if active_st.is_empty() { " active" } else { "" }
    );
    for (val, lbl) in ALL_STATUSES {
        let cnt = status_counts[*val].as_i64().unwrap_or(0);
        let act = if active_st == *val { " active" } else { "" };
        pills.push_str(&format!(" <a href=\"/content?status={val}\" class=\"pill{act}\">{lbl} ({cnt})</a>"));
    }

    let fval = |k: &str| esc(filters[k].as_str().unwrap_or(""));
    let cat_opts: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| {
            let id = c["id"].as_i64().unwrap_or(0).to_string();
            let sel = if filters["category_id"].as_str() == Some(&id) { " selected" } else { "" };
            format!("<option value=\"{id}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
        })
        .collect();
    let prod_opts: String = products
        .iter()
        .map(|p| {
            let id = p["id"].as_i64().unwrap_or(0).to_string();
            let sel = if filters["product_id"].as_str() == Some(&id) { " selected" } else { "" };
            format!("<option value=\"{id}\"{sel}>{}</option>", esc(p["name"].as_str().unwrap_or("")))
        })
        .collect();
    let camp_opts: String = campaigns
        .iter()
        .map(|c| {
            let id = c["id"].as_i64().unwrap_or(0).to_string();
            let sel = if filters["campaign_id"].as_str() == Some(&id) { " selected" } else { "" };
            format!("<option value=\"{id}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
        })
        .collect();
    let fmt_opts: String = CONTENT_FORMATS
        .iter()
        .map(|f| {
            let sel = if filters["format"].as_str() == Some(*f) { " selected" } else { "" };
            format!("<option value=\"{f}\"{sel}>{}</option>", content_format_label(f))
        })
        .collect();
    let tpl_opts: String = TEMPLATES
        .iter()
        .map(|(slug, comp, _)| {
            let sel = if filters["template_slug"].as_str() == Some(*slug) { " selected" } else { "" };
            format!("<option value=\"{slug}\"{sel}>{comp}</option>")
        })
        .collect();
    let ap_sel = |v: &str| if filters["approval_status"].as_str() == Some(v) { " selected" } else { "" };

    let inspect_panel = if let Some(sc) = selected {
        let cid = sc["id"].as_i64().unwrap_or(0);
        let vp_id = sc["video_project_id"].as_i64().unwrap_or(0);
        let has_video = sc["vp_output_video_path"].as_str().map(|s| !s.is_empty()).unwrap_or(false);
        let player = if vp_id > 0 && has_video {
            format!(
                "<div class=\"stage-916\"><video controls playsinline style=\"width:100%;height:100%;object-fit:contain\" src=\"/video/{vp_id}/stream\"></video></div>\
                 <div class=\"row-wrap\" style=\"justify-content:center\"><a href=\"/video/{vp_id}/export\" class=\"btn-primary btn-sm\">Download / Export MP4</a></div>"
            )
        } else {
            format!(
                "<div class=\"stage-916\" style=\"justify-content:center;align-items:center;padding:18px;text-align:center\">\
                 <div><strong>Video MP4 Belum Dirender</strong><div class=\"hint\" style=\"margin:8px 0\">Buka Video Editor untuk memilih template, visual, dan merender MP4.</div>\
                 <a href=\"/content/{cid}/editor\" class=\"btn-primary btn-sm\">Buka Video Editor</a></div></div>"
            )
        };
        let hashtags_str = sc["hashtags"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        let logs_html: String = approval_logs
            .iter()
            .filter(|l| l["content_id"].as_i64() == Some(cid))
            .take(5)
            .map(|l| {
                format!(
                    "<div class=\"subcard row-between\" style=\"padding:7px 10px\">\
                     <span><strong>{}</strong> ({} → {}) {}</span><span class=\"hint\" style=\"margin:0\">{}</span></div>",
                    esc(l["decision"].as_str().unwrap_or("")).to_uppercase(),
                    esc(l["from_status"].as_str().unwrap_or("")),
                    esc(l["to_status"].as_str().unwrap_or("")),
                    l["notes"].as_str().filter(|s| !s.is_empty()).map(|n| format!("— \"{}\"", esc(n))).unwrap_or_default(),
                    esc(l["created_at"].as_str().unwrap_or("")),
                )
            })
            .collect();

        format!(
            "<div class=\"panel stack\" style=\"border-color:var(--emerald-500)\">\
              <div class=\"row-between\">\
                <div><div class=\"row-wrap\"><span class=\"badge ok\">{}</span> <span class=\"badge indigo\">{}</span> <span class=\"badge\">{}</span></div>\
                <h2 class=\"mt\">{}</h2></div>\
                <div class=\"row-wrap\"><a href=\"/content/{cid}/editor\" class=\"btn-secondary btn-sm\">Buka Video Editor</a><a href=\"/content\" class=\"btn-secondary btn-sm\">Tutup ✕</a></div>\
              </div>\
              <div class=\"split-4-8\">\
                <div class=\"stack\">{player}</div>\
                <div class=\"stack\">\
                  <form method=\"post\" action=\"/content/{cid}/metadata\" class=\"subcard stack-form\">\
                    <div class=\"row-between\"><strong>Edit Caption, Hashtag &amp; Affiliate Disclosure</strong><button type=\"submit\" class=\"btn-secondary btn-sm\">Simpan Metadata</button></div>\
                    <div><label>Caption TikTok</label><textarea name=\"caption\" rows=\"2\">{}</textarea></div>\
                    <div class=\"grid-2\">\
                      <div><label>Hashtags</label><input name=\"hashtags\" value=\"{}\"></div>\
                      <div><label>Affiliate Disclosure</label><input name=\"disclosure\" value=\"{}\" placeholder=\"Tautan produk tersedia di keranjang kuning (affiliate).\"></div>\
                    </div>\
                  </form>\
                  <form method=\"post\" action=\"/content/{cid}/approval\" class=\"subcard stack-form\">\
                    <strong>Keputusan Persetujuan (Human-in-the-Loop)</strong>\
                    <div class=\"hint\" style=\"margin:0\">Tidak ada auto-publish otomatis ke TikTok. Setelah disetujui, ekspor MP4 untuk diunggah manual.</div>\
                    <div><label>Catatan Review / Revisi</label><textarea name=\"notes\" rows=\"2\">{}</textarea></div>\
                    <div class=\"row-wrap\">\
                      <button type=\"submit\" name=\"decision\" value=\"approve\" class=\"btn-emerald\">Setujui (Approve)</button>\
                      <button type=\"submit\" name=\"decision\" value=\"submit\" class=\"btn-secondary\">Tandai Pending Approval</button>\
                      <button type=\"submit\" name=\"decision\" value=\"reject\" class=\"btn-danger\">Tolak / Revisi</button>\
                      <button type=\"submit\" name=\"decision\" value=\"archive\" class=\"btn-secondary\">Arsipkan</button>\
                    </div>\
                  </form>\
                  {}\
                </div>\
              </div>\
            </div>",
            esc(sc["category"].as_str().unwrap_or("General")),
            esc(sc["experience_mode"].as_str().unwrap_or("research_based")),
            esc(sc["status"].as_str().unwrap_or("-")),
            esc(sc["title"].as_str().unwrap_or("-")),
            esc(sc["caption"].as_str().unwrap_or("")),
            esc(&hashtags_str),
            esc(sc["disclosure_text"].as_str().unwrap_or("")),
            esc(sc["approval_notes"].as_str().unwrap_or("")),
            if logs_html.is_empty() { String::new() } else { format!("<div class=\"stack\"><strong>Riwayat Keputusan</strong>{logs_html}</div>") },
        )
    } else {
        String::new()
    };

    let rows: String = contents
        .iter()
        .map(|c| {
            let cid = c["id"].as_i64().unwrap_or(0);
            let vp_id = c["video_project_id"].as_i64().unwrap_or(0);
            let has_mp4 = c["vp_output_video_path"].as_str().map(|s| !s.is_empty()).unwrap_or(false);
            let has_thumb = c["vp_thumbnail_path"].as_str().map(|s| !s.is_empty()).unwrap_or(false);
            let st = c["status"].as_str().unwrap_or("script_draft");
            let (st_cls, _) = status_badge(st);
            let vo_txt = if c["vp_voiceover_asset_id"].as_i64().is_some() {
                format!("<span class=\"badge ok\">VO {}s</span>", c["vo_duration_seconds"].as_f64().unwrap_or(0.0).round())
            } else {
                "<span class=\"muted\">VO belum ada</span>".into()
            };
            let mp4_txt = if has_mp4 {
                "<span class=\"badge ok\">MP4 Siap</span>".to_string()
            } else if let Some(rs) = c["rj_status"].as_str() {
                format!("<span class=\"badge warn\">{rs} ({}%)</span>", c["rj_progress"].as_i64().unwrap_or(0))
            } else {
                "<span class=\"muted\">Belum render</span>".into()
            };
            let thumb = if vp_id > 0 && has_thumb {
                format!("<img src=\"/video/{vp_id}/thumbnail\" alt=\"thumb\" style=\"width:36px;height:60px;object-fit:cover;border-radius:6px;border:1px solid var(--line-strong)\">")
            } else {
                "<div style=\"width:36px;height:60px;border-radius:6px;background:var(--input);border:1px solid var(--line-strong);color:var(--muted);display:flex;align-items:center;justify-content:center;font-size:10px\">9:16</div>".into()
            };
            let mp4_btn = if vp_id > 0 && has_mp4 {
                format!(" <a href=\"/video/{vp_id}/export\" class=\"btn-primary btn-sm\">MP4</a>")
            } else { String::new() };
            format!(
                "<tr>\
                 <td><div class=\"row-wrap\" style=\"flex-wrap:nowrap\">{thumb}<div><strong>{}</strong><div class=\"hint\">{}</div>{}</div></div></td>\
                 <td><strong>{}</strong><div class=\"hint\">{} · {} · {}s</div></td>\
                 <td><span class=\"badge {st_cls}\">{st}</span><div class=\"hint\">{}</div></td>\
                 <td>{vo_txt}<br>{mp4_txt}</td>\
                 <td style=\"white-space:nowrap\"><a href=\"/content/scripts?content_id={cid}\" class=\"btn-secondary btn-sm\">Naskah</a> <a href=\"/content/{cid}/editor\" class=\"btn-secondary btn-sm\">Editor</a> <a href=\"/content?inspect={cid}\" class=\"btn-secondary btn-sm\">Review</a>{mp4_btn}</td>\
                 </tr>",
                esc(c["title"].as_str().unwrap_or("-")),
                esc(c["hook"].as_str().unwrap_or("Draft")),
                c["product_name"].as_str().map(|pn| format!("<span class=\"badge warn\">Produk: {}</span>", esc(pn))).unwrap_or_default(),
                esc(c["category"].as_str().unwrap_or("General")),
                esc(c["content_format"].as_str().unwrap_or("-")),
                esc(c["vp_template_slug"].as_str().unwrap_or("belum pilih")),
                c["vp_duration_seconds"].as_f64().map(|d| d.round() as i64).or_else(|| c["target_duration_seconds"].as_i64()).unwrap_or(30),
                esc(c["experience_mode"].as_str().unwrap_or("research_based")),
            )
        })
        .collect();

    let body = format!(
        "<div class=\"row-between\">\
          <div class=\"row-wrap\">{pills}</div>\
          <div class=\"row-wrap\"><a href=\"/content/research\" class=\"btn-secondary\">+ Riset Produk AI</a><a href=\"/content/scripts\" class=\"btn-primary\">+ Buat Naskah &amp; Video</a></div>\
        </div>\
        <form method=\"get\" action=\"/content\" class=\"panel grid-4\">\
          <div><label>Cari Judul / Hook</label><input name=\"q\" value=\"{}\" placeholder=\"Kata kunci...\"></div>\
          <div><label>Kategori</label><select name=\"category_id\"><option value=\"\">Semua Kategori</option>{cat_opts}</select></div>\
          <div><label>Produk</label><select name=\"product_id\"><option value=\"\">Semua Produk</option>{prod_opts}</select></div>\
          <div><label>Format Konten</label><select name=\"format\"><option value=\"\">Semua Format</option>{fmt_opts}</select></div>\
          <div><label>Template Video</label><select name=\"template_slug\"><option value=\"\">Semua Template</option>{tpl_opts}</select></div>\
          <div><label>Campaign</label><select name=\"campaign_id\"><option value=\"\">Semua Campaign</option>{camp_opts}</select></div>\
          <div><label>Status Approval</label><select name=\"approval_status\"><option value=\"\">Semua Status</option><option value=\"draft\"{}>Draft / Produksi</option><option value=\"pending_approval\"{}>Pending Approval</option><option value=\"approved\"{}>Approved</option><option value=\"rejected\"{}>Rejected</option><option value=\"archived\"{}>Archived</option></select></div>\
          <div class=\"row-wrap\" style=\"align-items:end\"><button type=\"submit\" style=\"flex:1\">Terapkan Filter</button><a href=\"/content\" class=\"btn-secondary\">Reset</a></div>\
        </form>\
        {inspect_panel}\
        {}",
        fval("q"),
        ap_sel("draft"),
        ap_sel("pending_approval"),
        ap_sel("approved"),
        ap_sel("rejected"),
        ap_sel("archived"),
        if contents.is_empty() {
            "<div class=\"empty\">Belum ada konten yang sesuai filter.</div>".to_string()
        } else {
            format!("<div class=\"table-wrap\"><table><tr><th>Konten &amp; Thumbnail</th><th>Kategori, Format &amp; Template</th><th>Status Pipeline</th><th>Voiceover &amp; Render</th><th>Aksi</th></tr>{rows}</table></div>")
        },
    );
    layout_with_query("Content Library & Approval", "content", &body, query)
}

pub fn page_research(
    ideas: &[Value],
    categories: &[Value],
    products: &[Value],
    prefill_product_id: Option<i64>,
    saved_only: bool,
    cat_filter: i64,
    query: Option<&str>,
) -> Html<String> {
    let cat_opts: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| {
            let cid = c["id"].as_i64().unwrap_or(0);
            format!("<option value=\"{cid}\">{}</option>", esc(c["name"].as_str().unwrap_or("")))
        })
        .collect();
    let cat_filter_opts: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| {
            let cid = c["id"].as_i64().unwrap_or(0);
            let sel = if cat_filter == cid { " selected" } else { "" };
            format!("<option value=\"{cid}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
        })
        .collect();
    let prod_opts: String = products
        .iter()
        .map(|p| {
            let pid = p["id"].as_i64().unwrap_or(0);
            let sel = if prefill_product_id == Some(pid) { " selected" } else { "" };
            format!(
                "<option value=\"{pid}\"{sel}>[{}] {} ({})</option>",
                esc(p["approval_status"].as_str().unwrap_or("")),
                esc(p["name"].as_str().unwrap_or("")),
                esc(p["category"].as_str().unwrap_or("")),
            )
        })
        .collect();

    let latest_analysis = ideas
        .iter()
        .find(|i| i["research_analysis"].is_object() && !i["research_analysis"].as_object().unwrap().is_empty());
    let analysis_card = if let Some(idea) = latest_analysis {
        let a = &idea["research_analysis"];
        let join_arr = |k: &str| {
            a[k].as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" · "))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "-".into())
        };
        format!(
            "<div class=\"panel stack\" style=\"border-color:rgba(16,185,129,.4)\">\
              <div class=\"row-between\"><h2>Ringkasan Analisis Produk AI Terbaru (15 Poin)</h2><span class=\"badge warn\">Verifikasi Ulang Fakta</span></div>\
              <p class=\"muted\">{}</p>\
              <div class=\"grid-2\">\
                <div class=\"subcard\"><strong>Fungsi &amp; Masalah Diselesaikan</strong><div class=\"muted mt\">{}</div><div class=\"hint\">Masalah: {}</div></div>\
                <div class=\"subcard\"><strong>USP &amp; Target Pengguna</strong><div class=\"muted mt\">{}</div><div class=\"hint\">Target: {}</div></div>\
                <div class=\"subcard\"><strong style=\"color:var(--emerald-400)\">Keunggulan Utama</strong><div class=\"muted mt\">{}</div></div>\
                <div class=\"subcard\"><strong style=\"color:var(--warn)\">Kekurangan / Keterbatasan</strong><div class=\"muted mt\">{}</div></div>\
                <div class=\"subcard\"><strong>Angle &amp; Format Disarankan</strong><div class=\"muted mt\">Angle: {}<br>Format: {}</div></div>\
                <div class=\"subcard\" style=\"border-color:rgba(245,158,11,.32)\"><strong style=\"color:var(--warn)\">Info Belum Diketahui &amp; Perlu Verifikasi</strong><div class=\"muted mt\">Belum diketahui: {}<br>Verifikasi: {}</div></div>\
              </div>\
            </div>",
            esc(a["product_summary"].as_str().unwrap_or("-")),
            esc(&join_arr("functions_and_uses")),
            esc(&join_arr("problems_solved")),
            esc(a["unique_selling_point"].as_str().unwrap_or("-")),
            esc(&join_arr("target_users")),
            esc(&join_arr("main_advantages")),
            esc(&join_arr("limitations_to_note")),
            esc(&join_arr("selling_angles")),
            esc(&join_arr("recommended_video_formats")),
            esc(&join_arr("unknown_information")),
            esc(&join_arr("claims_needing_verification")),
        )
    } else {
        String::new()
    };

    let idea_cards: String = if ideas.is_empty() {
        "<div class=\"empty\">Belum ada ide konten. Jalankan Analisis Produk &amp; Generate Ide AI di sebelah kiri.</div>".to_string()
    } else {
        ideas
            .iter()
            .map(|i| {
                let iid = i["id"].as_i64().unwrap_or(0);
                let saved = i["saved_to_library"].as_bool().unwrap_or(false);
                let exp = i["experience_mode"].as_str().unwrap_or("research_based");
                let needs_verif = i["needs_fact_verification"].as_bool().unwrap_or(false);
                let pname = i["product_name"].as_str().unwrap_or("");
                format!(
                    "<div class=\"panel stack\">\
                      <div class=\"row-between\">\
                        <div><div class=\"row-wrap\"><strong>{}</strong> <span class=\"badge indigo\">{}</span> <span class=\"badge\">{}</span> <span class=\"badge\">{}s</span> <span class=\"badge {}\">{}</span> {}</div>\
                        {}</div>\
                        <div class=\"row-wrap\">\
                          <form method=\"post\" action=\"/research/idea-save\" style=\"display:inline\"><input type=\"hidden\" name=\"idea_id\" value=\"{iid}\"><button type=\"submit\" class=\"btn-secondary btn-sm\">{}</button></form>\
                          <a href=\"/content/scripts?idea_id={iid}\" class=\"btn-primary btn-sm\">Buat Naskah →</a>\
                          <form method=\"post\" action=\"/research/idea-delete\" style=\"display:inline\"><input type=\"hidden\" name=\"idea_id\" value=\"{iid}\"><button type=\"submit\" class=\"btn-danger btn-sm\">Hapus</button></form>\
                        </div>\
                      </div>\
                      <div class=\"grid-2 subcard\">\
                        <div><div class=\"label\">Hook 3 Detik Pertama</div><div class=\"muted\" style=\"margin-top:3px\">\"{}\"</div></div>\
                        <div><div class=\"label\">Ringkasan Konsep</div><div class=\"muted\" style=\"margin-top:3px\">{}</div></div>\
                        <div><div class=\"label\">Rekomendasi Visual</div><div class=\"muted\" style=\"margin-top:3px\">{}</div></div>\
                        <div><div class=\"label\">Rekomendasi CTA</div><div class=\"muted\" style=\"margin-top:3px\">{}</div></div>\
                      </div>\
                    </div>",
                    esc(i["title"].as_str().unwrap_or("-")),
                    esc(i["category"].as_str().unwrap_or("General")),
                    esc(i["content_format"].as_str().unwrap_or("-")),
                    i["estimated_duration_seconds"].as_i64().unwrap_or(30),
                    if exp == "first_hand" { "ok" } else { "" },
                    if exp == "first_hand" { "First-Hand" } else { "Research-Based" },
                    if needs_verif { "<span class=\"badge warn\">Perlu Verifikasi</span>" } else { "" },
                    if pname.is_empty() { String::new() } else { format!("<div class=\"hint\">Produk: <strong>{}</strong></div>", esc(pname)) },
                    if saved { "Lepas Simpan" } else { "Simpan" },
                    esc(i["hook_concept"].as_str().unwrap_or("-")),
                    esc(i["concept_summary"].as_str().unwrap_or("-")),
                    esc(i["visual_recommendation"].as_str().filter(|s| !s.is_empty()).unwrap_or("—")),
                    esc(i["cta_recommendation"].as_str().filter(|s| !s.is_empty()).unwrap_or("—")),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let body = format!(
        "<div class=\"split-12\">\
          <div class=\"stack\">\
            <form method=\"post\" action=\"/research/generate\" class=\"panel stack-form\">\
              <h2>Universal AI Product Research</h2>\
              <div><label>Pilih Produk Tersimpan (Opsional)</label><select name=\"affiliate_product_id\"><option value=\"\">— Isi Manual di Bawah —</option>{prod_opts}</select></div>\
              <div class=\"grid-2\">\
                <div><label>Nama Produk</label><input name=\"product_name\" placeholder=\"Mini Vacuum / Sunscreen\"></div>\
                <div><label>Kategori Produk</label><select name=\"product_category_id\">{cat_opts}</select></div>\
              </div>\
              <div class=\"grid-3\">\
                <div><label>Subkategori</label><input name=\"subcategory\" placeholder=\"Audio & TWS, Skincare...\"></div>\
                <div><label>Harga (Rp)</label><input name=\"price\" type=\"number\" step=\"100\"></div>\
                <div><label>Komisi (Opsional)</label><input name=\"commission_info\" placeholder=\"10%\"></div>\
              </div>\
              <div><label>Deskripsi &amp; Keunggulan Produk (Fakta Nyata)</label><textarea name=\"product_description\" rows=\"2\"></textarea></div>\
              <div><label>Keunggulan Utama (pisahkan koma)</label><input name=\"product_advantages\"></div>\
              <div class=\"subcard stack\">\
                <strong>Mode Kejujuran Konten</strong>\
                <div class=\"row-wrap\">\
                  <label style=\"display:inline-flex;align-items:center;gap:6px;margin:0\"><input type=\"radio\" name=\"experience_mode\" value=\"research_based\" checked onclick=\"document.getElementById('res-fh').classList.add('hidden')\"> Research-Based (belum mencoba)</label>\
                  <label style=\"display:inline-flex;align-items:center;gap:6px;margin:0\"><input type=\"radio\" name=\"experience_mode\" value=\"first_hand\" onclick=\"document.getElementById('res-fh').classList.remove('hidden')\"> First-Hand (sudah mencoba)</label>\
                </div>\
                <div id=\"res-fh\" class=\"stack hidden\">\
                  <textarea name=\"experience_usage\" rows=\"2\" placeholder=\"Pengalaman nyata pemakaian...\"></textarea>\
                  <input name=\"experience_pros\" placeholder=\"Kelebihan yang dirasakan\">\
                  <input name=\"experience_cons\" placeholder=\"Kekurangan yang ditemukan\">\
                  <input name=\"experience_results\" placeholder=\"Hasil penggunaan nyata (opsional)\">\
                </div>\
              </div>\
              <div><label>Target Audiens</label><input name=\"target_audience\" value=\"Pengguna TikTok Indonesia sesuai kategori produk\" required></div>\
              <div><label>Tujuan Konten</label><input name=\"content_goal\" value=\"Edukasi objektif, membantu keputusan beli, interaksi natural\" required></div>\
              <div><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"document.getElementById('res-extra').classList.toggle('hidden')\">+ Tambah URL Produk &amp; Catatan Manual (Opsional)</button></div>\
              <div id=\"res-extra\" class=\"subcard stack hidden\">\
                <div><label>URL Produk (referensi — tidak di-scrape)</label><input type=\"url\" name=\"product_url\" placeholder=\"https://shop.tiktok.com/...\"></div>\
                <div><label>Informasi Tambahan Manual</label><textarea name=\"manual_notes\" rows=\"2\" placeholder=\"Promo, garansi, atau batasan produk...\"></textarea></div>\
              </div>\
              <div class=\"grid-2\">\
                <div><label>Jumlah Ide</label><select name=\"count\"><option value=\"2\">2 ide</option><option value=\"3\">3 ide</option><option value=\"4\" selected>4 ide</option><option value=\"5\">5 ide</option><option value=\"6\">6 ide</option></select></div>\
                <div><label>AI Provider</label><select name=\"preferred_provider\"><option value=\"\">Otomatis (Default + Fallback)</option><option value=\"openrouter\">OpenRouter</option><option value=\"google_gemini\">Google Gemini</option></select></div>\
              </div>\
              <button type=\"submit\">Analisis Produk &amp; Generate Ide AI</button>\
            </form>\
            <form method=\"post\" action=\"/categories\" class=\"panel stack-form\">\
              <h3>Tambah Kategori / Subkategori Dinamis</h3>\
              <div class=\"grid-2\">\
                <input name=\"name\" required placeholder=\"Nama kategori baru\">\
                <select name=\"parent_id\"><option value=\"\">Kategori Utama (Root)</option>{cat_opts}</select>\
              </div>\
              <button type=\"submit\" class=\"btn-secondary btn-sm\">+ Tambah Kategori</button>\
            </form>\
          </div>\
          <div class=\"stack\">\
            {analysis_card}\
            <div class=\"panel row-between\">\
              <div class=\"row-wrap\"><a href=\"/content/research\" class=\"pill{}\">Semua</a><a href=\"/content/research?saved=1\" class=\"pill{}\">Tersimpan</a></div>\
              <form method=\"get\" action=\"/content/research\"><select name=\"category_id\" onchange=\"this.form.submit()\" style=\"width:auto\"><option value=\"\">Semua Kategori</option>{cat_filter_opts}</select></form>\
            </div>\
            {idea_cards}\
          </div>\
        </div>",
        if !saved_only && cat_filter == 0 { " active" } else { "" },
        if saved_only { " active" } else { "" },
    );
    layout_with_query("AI Content Research", "research", &body, query)
}

#[allow(clippy::too_many_arguments)]
pub fn page_scripts(
    scripts: &[Value],
    active: Option<&Value>,
    prefill_idea: Option<&Value>,
    categories: &[Value],
    products: &[Value],
    campaigns: &[Value],
    tts_name: &str,
    query: Option<&str>,
) -> Html<String> {
    let cat_opts: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| {
            let cid = c["id"].as_i64().unwrap_or(0);
            let cname = c["name"].as_str().unwrap_or("");
            let sel = if prefill_idea.and_then(|i| i["product_category_id"].as_i64()) == Some(cid) {
                " selected"
            } else {
                ""
            };
            format!("<option value=\"{cid}\"{sel}>{}</option>", esc(cname))
        })
        .collect();
    let prod_opts: String = products
        .iter()
        .map(|p| format!("<option value=\"{}\">{}</option>", p["id"].as_i64().unwrap_or(0), esc(p["name"].as_str().unwrap_or(""))))
        .collect();
    let camp_opts: String = campaigns
        .iter()
        .map(|c| format!("<option value=\"{}\">{}</option>", c["id"].as_i64().unwrap_or(0), esc(c["name"].as_str().unwrap_or(""))))
        .collect();

    let prefill_fmt = prefill_idea.and_then(|i| i["content_format"].as_str()).unwrap_or("product_review");
    let fmt_opts: String = CONTENT_FORMATS
        .iter()
        .map(|f| format!("<option value=\"{f}\"{}>{}</option>", if *f == prefill_fmt { " selected" } else { "" }, content_format_label(f)))
        .collect();
    let angle_opts: String = MARKETING_ANGLES
        .iter()
        .map(|a| format!("<option value=\"{a}\">{a}</option>"))
        .collect();
    let style_opts: String = NARRATION_STYLES
        .iter()
        .map(|s| format!("<option value=\"{s}\">{}</option>", narration_style_label(s)))
        .collect();
    let dur_opts: String = DURATIONS
        .iter()
        .map(|d| format!("<option value=\"{d}\"{}>{d} detik</option>", if *d == 30 { " selected" } else { "" }))
        .collect();

    let saved_list: String = scripts
        .iter()
        .map(|sc| {
            let id = sc["id"].as_i64().unwrap_or(0);
            let is_act = active.and_then(|a| a["id"].as_i64()) == Some(id);
            format!(
                "<a href=\"/content/scripts?content_id={id}\" style=\"display:block;padding:9px 11px;border-radius:9px;border:1px solid {};background:{};margin-bottom:6px\">\
                 <strong style=\"color:var(--text)\">{}</strong><div class=\"hint\">{}s · {} · {}</div></a>",
                if is_act { "var(--indigo-500)" } else { "var(--line)" },
                if is_act { "rgba(99,102,241,.16)" } else { "var(--input)" },
                esc(sc["title"].as_str().unwrap_or("-")),
                sc["target_duration_seconds"].as_i64().unwrap_or(30),
                esc(sc["category"].as_str().unwrap_or("General")),
                esc(sc["status"].as_str().unwrap_or("-")),
            )
        })
        .collect();

    let right_col = if let Some(sc) = active {
        let cid = sc["id"].as_i64().unwrap_or(0);
        let vo_id = sc["vp_voiceover_asset_id"].as_i64();
        let vo_player = vo_id
            .map(|vid| format!("<audio controls style=\"width:100%;height:36px\" src=\"/content/assets/{vid}/preview\"></audio>"))
            .unwrap_or_else(|| "<div class=\"hint\">Belum ada voiceover. Generate di bawah via TTS aktif.</div>".into());
        let sec_opts: String = REGENERABLE_SECTIONS
            .iter()
            .map(|s| format!("<option value=\"{s}\">{s}</option>"))
            .collect();
        let cur_style = sc["narration_style"].as_str().unwrap_or("edukatif");
        let rw_style_opts: String = NARRATION_STYLES
            .iter()
            .map(|s| format!("<option value=\"{s}\"{}>{}</option>", if *s == cur_style { " selected" } else { "" }, narration_style_label(s)))
            .collect();
        let cur_dur = sc["target_duration_seconds"].as_i64().unwrap_or(30);
        let rw_dur_opts: String = DURATIONS
            .iter()
            .map(|d| format!("<option value=\"{d}\"{}>{d}d</option>", if *d == cur_dur { " selected" } else { "" }))
            .collect();
        let cur_fmt = sc["content_format"].as_str().unwrap_or("product_review");
        let rw_fmt_opts: String = CONTENT_FORMATS
            .iter()
            .map(|f| format!("<option value=\"{f}\"{}>{}</option>", if *f == cur_fmt { " selected" } else { "" }, content_format_label(f)))
            .collect();
        let hashtags_str = sc["hashtags"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();

        format!(
            "<div class=\"panel row-between\">\
              <div><div class=\"row-wrap\"><span class=\"badge ok\">{}</span> <span class=\"badge indigo\">{}</span> <span class=\"badge\">{}s · Revisi #{}</span> <span class=\"badge warn\">{}</span></div>\
              <h2 class=\"mt\">{}</h2></div>\
              <div class=\"row-wrap\"><a href=\"/content/assets?content_id={cid}\" class=\"btn-secondary btn-sm\">Kelola Aset Visual</a><a href=\"/content/{cid}/editor\" class=\"btn-primary btn-sm\">Lanjutkan ke Video Editor →</a></div>\
            </div>\
            <div class=\"panel stack\">\
              <div class=\"row-between\"><div><h3>Voiceover Bahasa Indonesia (TTS)</h3><div class=\"hint\">Provider aktif: <strong>{}</strong></div></div></div>\
              {vo_player}\
              <form method=\"post\" action=\"/content/voiceover\" class=\"grid-4\" style=\"align-items:end\">\
                <input type=\"hidden\" name=\"content_id\" value=\"{cid}\">\
                <div><label>Provider TTS</label><select name=\"tts_provider\"><option value=\"\">Default</option><option value=\"google_gemini_tts\">Google Gemini TTS</option><option value=\"google_cloud_tts\">Google Cloud TTS</option></select></div>\
                <div><label>Suara Gemini</label><select name=\"voice\"><option value=\"\">Default</option><option value=\"Kore\">Kore</option><option value=\"Aoede\">Aoede</option><option value=\"Puck\">Puck</option><option value=\"Charon\">Charon</option><option value=\"Fenrir\">Fenrir</option></select></div>\
                <div><label>Arahan Gaya Baca</label><input name=\"style_prompt\" placeholder=\"Santai, jelas, informatif\"></div>\
                <button type=\"submit\">Generate VO</button>\
              </form>\
            </div>\
            <div class=\"grid-2\">\
              <form method=\"post\" action=\"/content/{cid}/regenerate\" class=\"panel stack-form\">\
                <h3>Regenerate Bagian Tertentu</h3>\
                <div class=\"row-wrap\"><select name=\"section\" style=\"flex:1\">{sec_opts}</select><button type=\"submit\" class=\"btn-secondary btn-sm\">Regenerate</button></div>\
                <input name=\"instruction\" placeholder=\"Instruksi opsional...\">\
              </form>\
              <form method=\"post\" action=\"/content/{cid}/rewrite\" class=\"panel stack-form\">\
                <h3>Tulis Ulang Seluruh Naskah (Rewrite)</h3>\
                <div class=\"row-wrap\"><select name=\"narration_style\" style=\"flex:1\">{rw_style_opts}</select><select name=\"duration_seconds\" style=\"width:auto\">{rw_dur_opts}</select><button type=\"submit\" class=\"btn-secondary btn-sm\">Rewrite</button></div>\
                <select name=\"content_format\">{rw_fmt_opts}</select>\
              </form>\
            </div>\
            <form method=\"post\" action=\"/content/{cid}/script-update\" class=\"panel stack-form\">\
              <div class=\"row-between\"><h3>Edit Manual Naskah &amp; Metadata TikTok</h3><button type=\"submit\">Simpan Draft Naskah</button></div>\
              <div class=\"grid-2\">\
                <div><label>Judul Konten</label><input name=\"title\" value=\"{}\" required></div>\
                <div><label>Durasi Target</label><select name=\"target_duration_seconds\">{rw_dur_opts}</select></div>\
              </div>\
              <div class=\"grid-2\">\
                <div><label>1. Hook (3 Detik Pertama)</label><textarea name=\"hook\" rows=\"2\">{}</textarea></div>\
                <div><label>2. Opening</label><textarea name=\"opening\" rows=\"2\">{}</textarea></div>\
              </div>\
              <div><label>3. Main Narration</label><textarea name=\"main_narration\" rows=\"3\">{}</textarea></div>\
              <div><label>4. Supporting Explanation</label><textarea name=\"supporting_explanation\" rows=\"2\">{}</textarea></div>\
              <div class=\"grid-2\">\
                <div><label>5. Closing</label><textarea name=\"closing\" rows=\"2\">{}</textarea></div>\
                <div><label>6. CTA</label><textarea name=\"cta\" rows=\"2\">{}</textarea></div>\
              </div>\
              <div class=\"grid-2\">\
                <div><label>Caption TikTok</label><textarea name=\"caption\" rows=\"2\">{}</textarea></div>\
                <div class=\"stack\"><div><label>Hashtags</label><input name=\"hashtags_text\" value=\"{}\"></div><div><label>Affiliate Disclosure</label><input name=\"disclosure_text\" value=\"{}\"></div></div>\
              </div>\
            </form>",
            esc(sc["category"].as_str().unwrap_or("General")),
            esc(sc["experience_mode"].as_str().unwrap_or("research_based")),
            cur_dur,
            sc["revision_count"].as_i64().unwrap_or(0),
            esc(sc["status"].as_str().unwrap_or("-")),
            esc(sc["title"].as_str().unwrap_or("-")),
            esc(tts_name),
            esc(sc["title"].as_str().unwrap_or("")),
            esc(sc["hook"].as_str().unwrap_or("")),
            esc(sc["opening"].as_str().unwrap_or("")),
            esc(sc["main_narration"].as_str().unwrap_or("")),
            esc(sc["supporting_explanation"].as_str().unwrap_or("")),
            esc(sc["closing"].as_str().unwrap_or("")),
            esc(sc["cta"].as_str().unwrap_or("")),
            esc(sc["caption"].as_str().unwrap_or("")),
            esc(&hashtags_str),
            esc(sc["disclosure_text"].as_str().unwrap_or("")),
        )
    } else {
        "<div class=\"empty\">Pilih naskah di sebelah kiri atau generate naskah baru terlebih dahulu.</div>".into()
    };

    let body = format!(
        "<div class=\"split-4-8\">\
          <div class=\"stack\">\
            <form method=\"post\" action=\"/content/generate\" class=\"panel stack-form\">\
              <h2>Generate Naskah Video Universal</h2>\
              {}\
              <div><label>Judul / Topik Video</label><input name=\"title\" required value=\"{}\" placeholder=\"3 Hal Sebelum Beli TWS ANC\"></div>\
              <div class=\"grid-2\">\
                <div><label>Kategori</label><select name=\"product_category_id\">{cat_opts}</select></div>\
                <div><label>Subkategori</label><input name=\"subcategory\" placeholder=\"Audio & TWS\"></div>\
                <div><label>Format Konten</label><select name=\"content_format\">{fmt_opts}</select></div>\
                <div><label>Marketing Angle</label><select name=\"marketing_angle\">{angle_opts}</select></div>\
                <div><label>Gaya Narasi</label><select name=\"narration_style\">{style_opts}</select></div>\
                <div><label>Durasi</label><select name=\"duration_seconds\">{dur_opts}</select></div>\
              </div>\
              <div class=\"grid-2\">\
                <div><label>Produk Affiliate</label><select name=\"affiliate_product_id\"><option value=\"\">— Opsional —</option>{prod_opts}</select></div>\
                <div><label>Campaign</label><select name=\"campaign_id\"><option value=\"\">— Opsional —</option>{camp_opts}</select></div>\
              </div>\
              <div><label>Mode Pengalaman</label><select name=\"experience_mode\" onchange=\"document.getElementById('scr-fh').classList.toggle('hidden',this.value!=='first_hand')\"><option value=\"research_based\">Research-Based (belum mencoba)</option><option value=\"first_hand\">First-Hand (sudah mencoba)</option></select></div>\
              <div id=\"scr-fh\" class=\"stack hidden\">\
                <input name=\"experience_usage\" placeholder=\"Pengalaman pemakaian nyata\">\
                <input name=\"experience_pros\" placeholder=\"Kelebihan yang dirasakan\">\
                <input name=\"experience_cons\" placeholder=\"Kekurangan yang ditemukan\">\
              </div>\
              <div><label>Target Audiens</label><input name=\"target_audience\" value=\"Audiens TikTok Indonesia\" required></div>\
              <div><label>Detail Produk Tambahan (Opsional)</label><textarea name=\"product_context\" rows=\"2\"></textarea></div>\
              <div><label>AI Provider</label><select name=\"preferred_provider\"><option value=\"\">Auto + Fallback</option><option value=\"openrouter\">OpenRouter</option><option value=\"google_gemini\">Google Gemini</option></select></div>\
              <button type=\"submit\">Generate Naskah AI</button>\
            </form>\
            <div class=\"panel stack\"><h3>Daftar Naskah Terbaru ({})</h3><div style=\"max-height:320px;overflow-y:auto\">{saved_list}</div></div>\
          </div>\
          <div class=\"stack\">{right_col}</div>\
        </div>",
        prefill_idea
            .map(|i| format!("<input type=\"hidden\" name=\"content_idea_id\" value=\"{}\"><div class=\"banner ok\">Dari ide riset: <strong>{}</strong></div>", i["id"].as_i64().unwrap_or(0), esc(i["title"].as_str().unwrap_or(""))))
            .unwrap_or_default(),
        esc(prefill_idea.and_then(|i| i["title"].as_str()).unwrap_or("")),
        scripts.len(),
    );
    layout_with_query("AI Script & Voiceover Studio", "scripts", &body, query)
}

pub fn page_assets(
    assets: &[Value],
    categories: &[Value],
    products: &[Value],
    campaigns: &[Value],
    contents: &[Value],
    filters: &Value,
    query: Option<&str>,
) -> Html<String> {
    let tag_opts: String = CATEGORY_TAGS
        .iter()
        .map(|(k, lbl)| format!("<option value=\"{k}\">{lbl}</option>"))
        .collect();
    let make_cat_opts = |sel_id: Option<i64>| -> String {
        categories
            .iter()
            .filter(|c| c["parent_id"].is_null())
            .map(|c| {
                let id = c["id"].as_i64().unwrap_or(0);
                let sel = if sel_id == Some(id) { " selected" } else { "" };
                format!("<option value=\"{id}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
            })
            .collect()
    };
    let make_prod_opts = |sel_id: Option<i64>| -> String {
        products
            .iter()
            .map(|p| {
                let id = p["id"].as_i64().unwrap_or(0);
                let sel = if sel_id == Some(id) { " selected" } else { "" };
                format!("<option value=\"{id}\"{sel}>{}</option>", esc(p["name"].as_str().unwrap_or("")))
            })
            .collect()
    };
    let make_camp_opts = |sel_id: Option<i64>| -> String {
        campaigns
            .iter()
            .map(|c| {
                let id = c["id"].as_i64().unwrap_or(0);
                let sel = if sel_id == Some(id) { " selected" } else { "" };
                format!("<option value=\"{id}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
            })
            .collect()
    };
    let make_cont_opts = |sel_id: Option<i64>| -> String {
        contents
            .iter()
            .map(|c| {
                let id = c["id"].as_i64().unwrap_or(0);
                let sel = if sel_id == Some(id) { " selected" } else { "" };
                format!("<option value=\"{id}\"{sel}>{}</option>", esc(c["title"].as_str().unwrap_or("")))
            })
            .collect()
    };

    let cards: String = if assets.is_empty() {
        "<div class=\"empty\">Belum ada aset visual/audio. Unggah file di formulir sebelah kiri.</div>".into()
    } else {
        assets
            .iter()
            .map(|a| {
                let aid = a["id"].as_i64().unwrap_or(0);
                let atype = a["asset_type"].as_str().unwrap_or("image");
                let media_el = match atype {
                    "video" => format!("<video muted playsinline controls style=\"width:100%;height:170px;object-fit:cover;background:#050811\" src=\"/content/assets/{aid}/preview\"></video>"),
                    "bg_music" | "audio" | "voiceover" => format!("<div style=\"height:170px;background:#050811;color:#fff;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:12px\"><span class=\"badge ok\">{atype}</span><audio controls style=\"width:100%;margin-top:8px\" src=\"/content/assets/{aid}/preview\"></audio></div>"),
                    _ => format!("<img src=\"/content/assets/{aid}/preview\" alt=\"{}\" style=\"width:100%;height:170px;object-fit:cover;background:#050811\">", esc(a["original_name"].as_str().unwrap_or("asset"))),
                };
                format!(
                    "<div class=\"panel stack\" style=\"padding:0;overflow:hidden\">\
                      {media_el}\
                      <div class=\"stack\" style=\"padding:12px\">\
                        <div><strong>{}</strong><div class=\"hint\">{} · {} KB</div></div>\
                        <form method=\"post\" action=\"/content/assets/update\" class=\"stack\" style=\"gap:6px\">\
                          <input type=\"hidden\" name=\"asset_id\" value=\"{aid}\">\
                          <select name=\"product_category_id\"><option value=\"\">Kategori: Umum</option>{}</select>\
                          <select name=\"affiliate_product_id\"><option value=\"\">Produk: Umum</option>{}</select>\
                          <select name=\"generated_content_id\"><option value=\"\">Konten: Galeri Umum</option>{}</select>\
                          <div class=\"row-wrap\">\
                            <input type=\"number\" name=\"display_order\" value=\"{}\" min=\"1\" max=\"999\" style=\"width:70px\" title=\"Urutan tampil\">\
                            <button type=\"submit\" class=\"btn-secondary btn-sm\" style=\"flex:1\">Simpan</button>\
                          </div>\
                        </form>\
                        <form method=\"post\" action=\"/content/assets/delete\" onsubmit=\"return confirm('Hapus aset ini?')\"><input type=\"hidden\" name=\"asset_id\" value=\"{aid}\"><button type=\"submit\" class=\"btn-danger btn-sm\" style=\"width:100%\">Hapus Aset</button></form>\
                      </div>\
                    </div>",
                    esc(a["original_name"].as_str().unwrap_or("-")),
                    esc(a["category_tag"].as_str().unwrap_or(atype)),
                    a["file_size_bytes"].as_i64().unwrap_or(0) / 1024,
                    make_cat_opts(a["product_category_id"].as_i64()),
                    make_prod_opts(a["affiliate_product_id"].as_i64()),
                    make_cont_opts(a["generated_content_id"].as_i64()),
                    a["display_order"].as_i64().unwrap_or(1),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let t = filters["type"].as_str().unwrap_or("");
    let f_cat = filters["category_id"].as_str().and_then(|s| s.parse::<i64>().ok());
    let f_prod = filters["product_id"].as_str().and_then(|s| s.parse::<i64>().ok());
    let f_camp = filters["campaign_id"].as_str().and_then(|s| s.parse::<i64>().ok());
    let body = format!(
        "<div class=\"split-4-8\">\
          <form method=\"post\" action=\"/content/assets/upload\" enctype=\"multipart/form-data\" class=\"panel stack-form sticky-col\">\
            <h2>Unggah Aset Visual / Audio Legal</h2>\
            <div class=\"hint\" style=\"margin:0\">Sistem tidak mengambil gambar sembarangan dari internet. Unggah aset milik sendiri atau berlisensi resmi.</div>\
            <div><label>Pilih File (JPG/PNG/WEBP/MP4/MOV/MP3/WAV)</label><input type=\"file\" name=\"file\" required></div>\
            <div><label>Jenis / Label Visual</label><select name=\"category_tag\">{tag_opts}</select></div>\
            <div><label>Kategori Produk</label><select name=\"product_category_id\"><option value=\"\">— Pilih Kategori —</option>{}</select></div>\
            <div><label>Tautkan Produk</label><select name=\"affiliate_product_id\"><option value=\"\">— Opsional —</option>{}</select></div>\
            <div class=\"grid-2\">\
              <div><label>Campaign</label><select name=\"campaign_id\"><option value=\"\">— Umum —</option>{}</select></div>\
              <div><label>Konten</label><select name=\"generated_content_id\"><option value=\"\">— Galeri Umum —</option>{}</select></div>\
            </div>\
            <button type=\"submit\">Unggah Aset</button>\
          </form>\
          <div class=\"stack\">\
            <form method=\"get\" action=\"/content/assets\" class=\"panel row-wrap\">\
              <select name=\"type\" onchange=\"this.form.submit()\" style=\"width:auto\"><option value=\"\">Media: Semua</option><option value=\"image\"{}>Gambar</option><option value=\"video\"{}>Video</option><option value=\"bg_music\"{}>Musik Latar</option></select>\
              <select name=\"category_id\" onchange=\"this.form.submit()\" style=\"width:auto\"><option value=\"\">Kategori: Semua</option>{}</select>\
              <select name=\"product_id\" onchange=\"this.form.submit()\" style=\"width:auto;max-width:190px\"><option value=\"\">Produk: Semua</option>{}</select>\
              <select name=\"campaign_id\" onchange=\"this.form.submit()\" style=\"width:auto;max-width:170px\"><option value=\"\">Campaign: Semua</option>{}</select>\
              <a href=\"/content/assets\" class=\"btn-secondary btn-sm\" style=\"margin-left:auto\">Reset ({})</a>\
            </form>\
            <div class=\"grid-3\">{cards}</div>\
          </div>\
        </div>",
        make_cat_opts(None),
        make_prod_opts(None),
        make_camp_opts(None),
        make_cont_opts(None),
        if t == "image" { " selected" } else { "" },
        if t == "video" { " selected" } else { "" },
        if t == "bg_music" { " selected" } else { "" },
        make_cat_opts(f_cat),
        make_prod_opts(f_prod),
        make_camp_opts(f_camp),
        assets.len(),
    );
    layout_with_query("Visual Asset Manager", "assets", &body, query)
}

#[allow(clippy::too_many_arguments)]
pub fn page_editor(
    content: &Value,
    project: &Value,
    scenes: &[Value],
    assets: &[Value],
    subtitles: &[Value],
    latest_job: Option<&Value>,
    query: Option<&str>,
) -> Html<String> {
    let cid = content["id"].as_i64().unwrap_or(0);
    let pid = project["id"].as_i64().unwrap_or(0);
    let template_slug = project["template_slug"].as_str().unwrap_or("product_showcase");
    let preset = project["visual_theme_preset"].as_str().unwrap_or("neutral_studio");
    let tokens = theme_tokens(preset, None);
    let has_mp4 = project["output_video_path"].as_str().map(|s| !s.is_empty()).unwrap_or(false);
    let vo_id = project["voiceover_asset_id"].as_i64();
    let bg_id = project["bg_music_asset_id"].as_i64();
    let sub_enabled = project["subtitle_enabled"].as_bool().unwrap_or(true);
    let sub_style = &project["subtitle_style"];
    let sub_pos = sub_style["position"].as_str().unwrap_or("bottom");
    let sub_size = sub_style["fontSize"].as_i64().unwrap_or(44);
    let sub_color = sub_style["highlightColor"].as_str().unwrap_or(tokens["accentColor"].as_str().unwrap_or("#38BDF8"));

    let job_status = latest_job.and_then(|j| j["status"].as_str()).unwrap_or(project["status"].as_str().unwrap_or("draft"));
    let job_pct = latest_job.and_then(|j| j["progress_percent"].as_i64()).unwrap_or(0);
    let job_stage = latest_job.and_then(|j| j["stage"].as_str()).unwrap_or("Siap dirender");
    let job_err = latest_job.and_then(|j| j["error_message"].as_str()).unwrap_or("");
    let job_id = latest_job.and_then(|j| j["id"].as_i64()).unwrap_or(0);

    let scenes_preview_json = serde_json::to_string(
        &scenes
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mid = s["media_asset_id"].as_i64();
                let img = mid.and_then(|aid| {
                    assets.iter()
                        .find(|a| a["id"].as_i64() == Some(aid) && a["asset_type"].as_str() == Some("image"))
                        .map(|_| format!("/content/assets/{aid}/preview"))
                });
                serde_json::json!({
                    "index": i,
                    "title": s["title"].as_str().unwrap_or("Scene"),
                    "overlay": s["overlay_text"].as_str().unwrap_or(""),
                    "duration": s["duration_seconds"].as_f64().unwrap_or(3.0),
                    "imageUrl": img,
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".into());

    let stage_box = if has_mp4 {
        format!(
            "<div class=\"stage-916\"><video controls playsinline style=\"width:100%;height:100%;object-fit:contain\" src=\"/video/{pid}/stream\"></video></div>\
             <div class=\"hint\" style=\"text-align:center;color:var(--emerald-400)\">MP4 Hasil Render Tersedia</div>"
        )
    } else {
        let first_title = scenes.first().and_then(|s| s["title"].as_str()).unwrap_or("Scene 1");
        let first_overlay = scenes.first().and_then(|s| s["overlay_text"].as_str()).unwrap_or(project["title"].as_str().unwrap_or(""));
        let first_sub = subtitles.first().and_then(|s| s["text"].as_str()).unwrap_or(first_overlay);
        let scene_btns: String = scenes
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let dur = s["duration_seconds"].as_f64().unwrap_or(3.0);
                format!(
                    "<button type=\"button\" class=\"btn-secondary btn-sm scene-btn\" data-idx=\"{i}\" onclick=\"selectPreviewScene({i})\">S{} ({dur:.0}s)</button>",
                    i + 1
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "<div class=\"stage-916\" id=\"stage-preview\" style=\"padding:14px;background:linear-gradient(160deg, {} 0%, {} 55%, {} 100%)\">\
              <img id=\"stage-img\" alt=\"\" style=\"position:absolute;inset:0;width:100%;height:100%;object-fit:cover;opacity:.45;display:none\">\
              <div class=\"row-between\" style=\"position:relative;z-index:2\"><span class=\"badge\" id=\"stage-tpl-badge\" style=\"background:{};color:{};border:none\">{}</span><span class=\"badge\" id=\"stage-scene-idx\">Scene 1/{}</span></div>\
              <div style=\"position:relative;z-index:2;background:rgba(0,0,0,.6);padding:12px;border-radius:10px;border:1px solid rgba(255,255,255,.15)\">\
                <div id=\"stage-title\" style=\"font-size:11px;font-weight:700;color:{}\">{}</div>\
                <div id=\"stage-overlay\" style=\"font-size:13px;font-weight:700;margin-top:4px\">{}</div>\
              </div>\
              <div style=\"position:relative;z-index:2;display:grid;gap:6px\">\
                <div id=\"stage-sub\" style=\"background:rgba(0,0,0,.78);padding:8px 10px;border-radius:8px;text-align:center;font-size:11.5px;font-weight:600\">{}</div>\
                <div style=\"text-align:center;font-size:9.5px;color:rgba(255,255,255,.7)\">Safe-Area TikTok 9:16</div>\
              </div>\
            </div>\
            <div class=\"row-wrap\" style=\"justify-content:center\">{scene_btns}</div>",
            tokens["bgPrimary"].as_str().unwrap_or("#090D16"),
            tokens["bgSecondary"].as_str().unwrap_or("#111827"),
            tokens["bgPrimary"].as_str().unwrap_or("#090D16"),
            tokens["badgeBg"].as_str().unwrap_or("#38BDF8"),
            tokens["badgeText"].as_str().unwrap_or("#000"),
            esc(template_slug),
            scenes.len().max(1),
            tokens["accentColor"].as_str().unwrap_or("#38BDF8"),
            esc(first_title),
            esc(first_overlay),
            esc(first_sub),
        )
    };

    let render_ctrl = if job_id > 0 && matches!(job_status, "failed" | "cancelled") {
        format!("<form method=\"post\" action=\"/video/render-retry\"><input type=\"hidden\" name=\"job_id\" value=\"{job_id}\"><button type=\"submit\" class=\"btn-secondary btn-sm\">Retry Render #{job_id}</button></form>")
    } else if job_id > 0 && matches!(job_status, "queued" | "preparing" | "rendering") {
        format!("<form method=\"post\" action=\"/video/render-cancel\"><input type=\"hidden\" name=\"job_id\" value=\"{job_id}\"><button type=\"submit\" class=\"btn-danger btn-sm\">Batalkan Render</button></form>")
    } else {
        String::new()
    };

    let preset_opts: String = THEME_PRESETS
        .iter()
        .map(|(k, lbl)| format!("<option value=\"{k}\"{}>{lbl}</option>", if *k == preset { " selected" } else { "" }))
        .collect();
    let tpl_cards: String = TEMPLATES
        .iter()
        .map(|(slug, comp, desc)| {
            let chk = if *slug == template_slug { " checked" } else { "" };
            let sel_cls = if *slug == template_slug { " selected" } else { "" };
            format!(
                "<label class=\"tpl-card{sel_cls}\"><div class=\"row-wrap\"><input type=\"radio\" name=\"template_slug\" value=\"{slug}\"{chk} onchange=\"document.querySelectorAll('.tpl-card').forEach(c=>c.classList.remove('selected'));this.closest('.tpl-card').classList.add('selected');const b=document.getElementById('stage-tpl-badge');if(b)b.textContent='{slug}';\"> <strong>{comp}</strong></div><div class=\"hint\">{desc}</div></label>"
            )
        })
        .collect();

    let visual_opts = |sel: Option<i64>| -> String {
        let mut s = "<option value=\"\">— Visual Otomatis Studio Kategori —</option>".to_string();
        for a in assets.iter().filter(|a| matches!(a["asset_type"].as_str(), Some("image") | Some("video"))) {
            let id = a["id"].as_i64().unwrap_or(0);
            s.push_str(&format!(
                "<option value=\"{id}\"{}>[{}] {}</option>",
                if sel == Some(id) { " selected" } else { "" },
                esc(a["asset_type"].as_str().unwrap_or("")),
                esc(a["original_name"].as_str().unwrap_or("-")),
            ));
        }
        s
    };
    let bg_opts = {
        let mut s = "<option value=\"\">— Tanpa Musik Latar —</option>".to_string();
        for a in assets.iter().filter(|a| matches!(a["asset_type"].as_str(), Some("bg_music") | Some("audio"))) {
            let id = a["id"].as_i64().unwrap_or(0);
            s.push_str(&format!(
                "<option value=\"{id}\"{}>{}</option>",
                if bg_id == Some(id) { " selected" } else { "" },
                esc(a["original_name"].as_str().unwrap_or("-")),
            ));
        }
        s
    };

    let scene_rows: String = scenes
        .iter()
        .enumerate()
        .map(|(idx, sc)| {
            let dur = sc["duration_seconds"].as_str().map(str::to_string)
                .or_else(|| sc["duration_seconds"].as_f64().map(|v| format!("{v}")))
                .unwrap_or_else(|| "5".into());
            let motion = sc["motion_effect"].as_str().unwrap_or("zoom_in");
            let trans = sc["transition_type"].as_str().unwrap_or("fade");
            let motion_opts: String = ["zoom_in", "zoom_out", "pan_left", "pan_right", "static"]
                .iter()
                .map(|m| format!("<option value=\"{m}\"{}>{m}</option>", if *m == motion { " selected" } else { "" }))
                .collect();
            let trans_opts: String = ["fade", "slide", "zoom", "cut"]
                .iter()
                .map(|t| format!("<option value=\"{t}\"{}>{t}</option>", if *t == trans { " selected" } else { "" }))
                .collect();
            format!(
                "<tr class=\"scene-row\">\
                 <td><input name=\"scene_title\" value=\"{}\"></td>\
                 <td><input name=\"scene_duration\" type=\"number\" step=\"0.5\" min=\"1\" max=\"45\" value=\"{dur}\" style=\"width:72px\"></td>\
                 <td><select name=\"scene_media\">{}</select></td>\
                 <td><select name=\"scene_motion\">{motion_opts}</select></td>\
                 <td><select name=\"scene_transition\">{trans_opts}</select></td>\
                 <td><input name=\"scene_overlay\" value=\"{}\"></td>\
                 <td><button type=\"button\" class=\"btn-danger btn-sm\" onclick=\"this.closest('tr').remove()\">Hapus</button></td>\
                 </tr>",
                esc(sc["title"].as_str().unwrap_or(&format!("Scene {}", idx + 1))),
                visual_opts(sc["media_asset_id"].as_i64()),
                esc(sc["overlay_text"].as_str().unwrap_or("")),
            )
        })
        .collect();

    let sub_rows: String = subtitles
        .iter()
        .map(|s| {
            let start = s["start_seconds"].as_str().map(str::to_string)
                .or_else(|| s["start_seconds"].as_f64().map(|v| format!("{v}")))
                .unwrap_or_else(|| "0".into());
            let end = s["end_seconds"].as_str().map(str::to_string)
                .or_else(|| s["end_seconds"].as_f64().map(|v| format!("{v}")))
                .unwrap_or_else(|| "2".into());
            let src = s["timing_source"].as_str().unwrap_or("estimasi");
            let src_cls = if src == "manual" { "ok" } else { "" };
            format!(
                "<tr class=\"sub-row\">\
                 <td><input name=\"sub_start\" type=\"number\" step=\"0.1\" value=\"{start}\" style=\"width:72px\"></td>\
                 <td><input name=\"sub_end\" type=\"number\" step=\"0.1\" value=\"{end}\" style=\"width:72px\"></td>\
                 <td><input name=\"sub_text\" value=\"{}\"></td>\
                 <td><span class=\"badge {src_cls}\">{src}</span></td>\
                 <td><button type=\"button\" class=\"btn-danger btn-sm\" onclick=\"this.closest('tr').remove()\">Hapus</button></td>\
                 </tr>",
                esc(s["text"].as_str().unwrap_or("")),
            )
        })
        .collect();

    let media_opts_json = serde_json::to_string(&visual_opts(None)).unwrap_or_else(|_| "\"\"".into());
    let vo_preview = vo_id
        .map(|vid| format!("<audio controls style=\"width:100%;height:34px\" src=\"/content/assets/{vid}/preview\"></audio>"))
        .unwrap_or_else(|| "<div class=\"hint\">Belum ada voiceover.</div>".into());

    let body = format!(
        "<div class=\"row-between\">\
          <div class=\"row-wrap\"><a href=\"/content\" class=\"btn-secondary btn-sm\">← Content Library</a> <a href=\"/content/scripts?content_id={cid}\" class=\"btn-secondary btn-sm\">Edit Naskah</a> <strong>{}</strong></div>\
          <div class=\"row-wrap\">\
            {}\
            <a href=\"/content?inspect={cid}\" class=\"btn-secondary btn-sm\">Review &amp; Approval</a>\
            <form method=\"post\" action=\"/video/{pid}/render-start\" style=\"display:inline\"><button type=\"submit\">Render Video (Remotion)</button></form>\
          </div>\
        </div>\
        <div class=\"split-4-8\">\
          <div class=\"stack sticky-col\">\
            <div class=\"panel stack\">\
              <div class=\"row-between\"><strong>Preview Vertikal 9:16</strong><span class=\"badge indigo\">1080×1920 · 30 FPS</span></div>\
              {stage_box}\
              <div class=\"subcard stack\">\
                <div class=\"row-between\"><strong>Status Render Remotion</strong><span class=\"badge\" id=\"render-status-lbl\">{job_status}</span></div>\
                <div class=\"progress-track\"><div class=\"progress-fill\" id=\"render-prog-bar\" style=\"width:{job_pct}%\"></div></div>\
                <div class=\"row-between\"><span class=\"hint\" id=\"render-stage-lbl\" style=\"margin:0\">{job_stage}</span><span class=\"hint\" id=\"render-pct-lbl\" style=\"margin:0\">{job_pct}%</span></div>\
                {}\
                {render_ctrl}\
              </div>\
              <div class=\"subcard stack\">\
                <strong>Voiceover Audio</strong>\
                {vo_preview}\
                <form method=\"post\" action=\"/content/voiceover\"><input type=\"hidden\" name=\"content_id\" value=\"{cid}\"><button type=\"submit\" class=\"btn-secondary btn-sm\" style=\"width:100%\">Generate / Regenerate Voiceover</button></form>\
              </div>\
            </div>\
          </div>\
          <div class=\"stack\">\
            <form method=\"post\" action=\"/content/{cid}/editor\" class=\"stack\">\
              <div class=\"panel stack\">\
                <div class=\"row-between\"><h2>1. Template Remotion &amp; Tema Visual</h2><button type=\"submit\">Simpan Draft Editor</button></div>\
                <div class=\"grid-3\">\
                  <div><label>Judul Video</label><input name=\"title\" value=\"{}\" required></div>\
                  <div><label>Tema Visual Kategori</label><select name=\"visual_theme_preset\">{preset_opts}</select></div>\
                  <div><label>Teks CTA Penutup</label><input name=\"cta_text\" value=\"{}\"></div>\
                </div>\
                <div class=\"tpl-grid\">{tpl_cards}</div>\
              </div>\
              <div class=\"panel stack\">\
                <div class=\"row-between\"><h2>2. Scene Timeline &amp; Aset Visual</h2><a href=\"/content/assets?content_id={cid}\" class=\"btn-secondary btn-sm\">+ Unggah Aset</a></div>\
                <div class=\"table-wrap\"><table id=\"scenes\"><tr><th>Judul</th><th>Durasi (d)</th><th>Media</th><th>Motion</th><th>Transisi</th><th>Overlay</th><th></th></tr>{scene_rows}</table></div>\
                <div><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"addScene()\">+ Tambah Scene</button></div>\
              </div>\
              <div class=\"panel stack\">\
                <div class=\"row-between\"><h2>3. Subtitle &amp; Gaya Teks</h2><label style=\"margin:0;display:inline-flex;align-items:center;gap:6px\"><input type=\"checkbox\" name=\"subtitle_enabled\" value=\"true\"{} onchange=\"const s=document.getElementById('stage-sub');if(s)s.style.display=this.checked?'block':'none';\"> Aktifkan Subtitle</label></div>\
                <div class=\"grid-3\">\
                  <div><label>Posisi Safe-Area</label><select name=\"subtitle_position\"><option value=\"bottom\"{}>Bawah</option><option value=\"center\"{}>Tengah</option><option value=\"top\"{}>Atas</option></select></div>\
                  <div><label>Ukuran Huruf (px)</label><input type=\"number\" name=\"subtitle_font_size\" min=\"28\" max=\"64\" value=\"{sub_size}\"></div>\
                  <div><label>Warna Highlight</label><input name=\"subtitle_highlight_color\" value=\"{}\"></div>\
                </div>\
                <div class=\"table-wrap\"><table id=\"subs\"><tr><th>Mulai (d)</th><th>Selesai (d)</th><th>Teks</th><th>Sumber</th><th></th></tr>{sub_rows}</table></div>\
                <div><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"addSub()\">+ Tambah Subtitle</button></div>\
              </div>\
              <div class=\"panel stack\">\
                <h2>4. Mixing Audio &amp; Musik Latar</h2>\
                <div class=\"grid-3\">\
                  <div><label>Volume Voiceover</label><input type=\"number\" step=\"0.05\" min=\"0.1\" max=\"1.5\" name=\"voiceover_volume\" value=\"{}\"></div>\
                  <div><label>Musik Latar</label><select name=\"bg_music_asset_id\">{bg_opts}</select></div>\
                  <div><label>Volume Musik</label><input type=\"number\" step=\"0.02\" min=\"0\" max=\"0.5\" name=\"bg_music_volume\" value=\"{}\"></div>\
                </div>\
                <div><button type=\"submit\">Simpan Perubahan Editor</button></div>\
              </div>\
            </form>\
            <form method=\"post\" action=\"/video/regenerate-subtitles\"><input type=\"hidden\" name=\"project_id\" value=\"{pid}\"><button type=\"submit\" class=\"btn-secondary btn-sm\">Regenerate Subtitle Otomatis dari Naskah</button></form>\
          </div>\
        </div>\
        <script>\
        const MEDIA={media_opts_json};\
        const SCENES={scenes_preview_json};\
        function selectPreviewScene(i){{\
          const sc=SCENES[i];if(!sc)return;\
          const idxEl=document.getElementById('stage-scene-idx');if(idxEl)idxEl.textContent='Scene '+(i+1)+'/'+SCENES.length;\
          const tEl=document.getElementById('stage-title');if(tEl)tEl.textContent=sc.title||'Scene';\
          const oEl=document.getElementById('stage-overlay');if(oEl)oEl.textContent=sc.overlay||'';\
          const img=document.getElementById('stage-img');\
          if(img){{if(sc.imageUrl){{img.src=sc.imageUrl;img.style.display='block';}}else{{img.style.display='none';}}}}\
          document.querySelectorAll('.scene-btn').forEach(b=>b.classList.toggle('btn-primary',Number(b.dataset.idx)===i));\
        }}\
        function addScene(){{const t=document.querySelector('#scenes');const tr=t.insertRow();\
          tr.innerHTML='<td><input name=\"scene_title\" value=\"Scene\"></td><td><input name=\"scene_duration\" type=\"number\" step=\"0.5\" value=\"3\" style=\"width:72px\"></td><td><select name=\"scene_media\">'+MEDIA+'</select></td><td><select name=\"scene_motion\"><option>zoom_in</option><option>zoom_out</option><option>pan_left</option><option>pan_right</option><option>static</option></select></td><td><select name=\"scene_transition\"><option>fade</option><option>slide</option><option>zoom</option><option>cut</option></select></td><td><input name=\"scene_overlay\"></td><td><button type=\"button\" class=\"btn-danger btn-sm\" onclick=\"this.closest(\\'tr\\').remove()\">Hapus</button></td>';}}\
        function addSub(){{const t=document.querySelector('#subs');const tr=t.insertRow();\
          tr.innerHTML='<td><input name=\"sub_start\" type=\"number\" step=\"0.1\" value=\"0\" style=\"width:72px\"></td><td><input name=\"sub_end\" type=\"number\" step=\"0.1\" value=\"3\" style=\"width:72px\"></td><td><input name=\"sub_text\"></td><td><span class=\"badge ok\">manual</span></td><td><button type=\"button\" class=\"btn-danger btn-sm\" onclick=\"this.closest(\\'tr\\').remove()\">Hapus</button></td>';}}\
        const curSt={job_st_json};\
        if(['queued','preparing','rendering','finalizing'].includes(curSt)){{\
          const timer=setInterval(async()=>{{try{{const r=await fetch('/video/{pid}/render-status');const d=await r.json();\
            if(d.job){{document.getElementById('render-status-lbl').textContent=d.job.status;\
              document.getElementById('render-prog-bar').style.width=(d.job.progress_percent||0)+'%';\
              document.getElementById('render-stage-lbl').textContent=d.job.stage||'';\
              document.getElementById('render-pct-lbl').textContent=(d.job.progress_percent||0)+'%';\
              if(['completed','failed','cancelled'].includes(d.job.status)){{clearInterval(timer);if(d.job.status==='completed')location.reload();}}}}\
          }}catch(e){{}}}},3000);\
        }}\
        </script>",
        esc(project["title"].as_str().unwrap_or("Video Editor")),
        if has_mp4 { format!("<a href=\"/video/{pid}/export\" class=\"btn-secondary btn-sm\">Download MP4</a>") } else { String::new() },
        if job_err.is_empty() { String::new() } else { format!("<div class=\"banner err\">{}</div>", esc(job_err)) },
        esc(project["title"].as_str().unwrap_or("")),
        esc(project["cta_text"].as_str().unwrap_or("")),
        if sub_enabled { " checked" } else { "" },
        if sub_pos == "bottom" { " selected" } else { "" },
        if sub_pos == "center" { " selected" } else { "" },
        if sub_pos == "top" { " selected" } else { "" },
        esc(sub_color),
        project["voiceover_volume"].as_str().or_else(|| project["voiceover_volume"].as_f64().map(|_| "")).unwrap_or("1.0"),
        project["bg_music_volume"].as_str().or_else(|| project["bg_music_volume"].as_f64().map(|_| "")).unwrap_or("0.15"),
        job_st_json = serde_json::to_string(job_status).unwrap_or_else(|_| "\"draft\"".into()),
    );
    layout_with_query("Video Editor & Remotion", "content", &body, query)
}

pub fn page_video(jobs: &[Value], readiness: &Value, query: Option<&str>) -> Html<String> {
    let rows: String = if jobs.is_empty() {
        String::new()
    } else {
        jobs.iter()
            .map(|j| {
                let jid = j["id"].as_i64().unwrap_or(0);
                let pid = j["video_project_id"].as_i64().unwrap_or(0);
                let cid = j["generated_content_id"].as_i64().unwrap_or(0);
                let st = j["status"].as_str().unwrap_or("-");
                let pct = j["progress_percent"].as_i64().unwrap_or(0);
                let (badge, _) = status_badge(st);
                let ctrl = match st {
                    "completed" => format!("<a href=\"/video/{pid}/stream\" class=\"btn-secondary btn-sm\">Stream</a> <a href=\"/video/{pid}/export\" class=\"btn-primary btn-sm\">MP4</a>"),
                    "failed" | "cancelled" => format!("<form method=\"post\" action=\"/video/render-retry\" style=\"display:inline\"><input type=\"hidden\" name=\"job_id\" value=\"{jid}\"><button type=\"submit\" class=\"btn-secondary btn-sm\">Retry</button></form>"),
                    "queued" | "preparing" | "rendering" => format!("<form method=\"post\" action=\"/video/render-cancel\" style=\"display:inline\"><input type=\"hidden\" name=\"job_id\" value=\"{jid}\"><button type=\"submit\" class=\"btn-danger btn-sm\">Cancel</button></form>"),
                    _ => String::new(),
                };
                format!(
                    "<tr><td>#{jid} → project #{pid}</td><td><strong>{}</strong></td><td><span class=\"badge {badge}\">{st}</span><div class=\"hint\">{}</div></td><td>{pct}%</td><td>{}</td><td style=\"white-space:nowrap\"><a href=\"/content/{cid}/editor\" class=\"btn-secondary btn-sm\">Editor</a> {ctrl}</td></tr>",
                    esc(j["project_title"].as_str().unwrap_or("-")),
                    esc(j["stage"].as_str().unwrap_or("")),
                    esc(j["error_message"].as_str().unwrap_or("")),
                )
            })
            .collect()
    };
    let ready = readiness["ready"].as_bool().unwrap_or(false);
    let body = format!(
        "<div class=\"panel row-between\">\
          <div><h2>Kesiapan Render Remotion v4</h2><div class=\"muted\">{}</div></div>\
          <div class=\"row-wrap\">\
            <span class=\"badge {}\">Node: {}</span>\
            <span class=\"badge {}\">FFmpeg: {}</span>\
            <span class=\"badge {}\">Remotion: {}</span>\
          </div>\
        </div>\
        {}",
        esc(readiness["message"].as_str().unwrap_or("")),
        if readiness["node"].as_bool().unwrap_or(false) { "ok" } else { "err" },
        readiness["node"].as_bool().unwrap_or(false),
        if readiness["ffmpeg"].as_bool().unwrap_or(false) { "ok" } else { "err" },
        readiness["ffmpeg"].as_bool().unwrap_or(false),
        if ready { "ok" } else { "warn" },
        readiness["remotion_installed"].as_bool().unwrap_or(false),
        if rows.is_empty() {
            "<div class=\"empty\">Belum ada job render Remotion. Mulai render dari menu Content Library → Editor.</div>".to_string()
        } else {
            format!("<div class=\"table-wrap\"><table><tr><th>Job</th><th>Project</th><th>Status &amp; Stage</th><th>Progres</th><th>Error</th><th>Aksi</th></tr>{rows}</table></div>")
        },
    );
    layout_with_query("Video Producer 9:16", "video", &body, query)
}
