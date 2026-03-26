use axum::http::header;
use axum::response::{Html, IntoResponse};
use chrono::FixedOffset;
use serde_json::Value;

pub const AVIA_SVG_ICON: &str = include_str!("../assets/avia-icon.svg");
pub const AVIA_PNG_ICON: &[u8] = include_bytes!("../assets/avia-icon.png");

pub const CSS: &str = r#"
:root {
  --bg: #070b14;
  --bg-elevated: #0b101d;
  --card: #111827;
  --card-2: #0f1624;
  --input: #090e1a;
  --line: #1e293b;
  --line-strong: #2b3a52;
  --indigo-400: #818cf8;
  --indigo-500: #6366f1;
  --indigo-600: #4f46e5;
  --emerald-400: #34d399;
  --emerald-500: #10b981;
  --emerald-600: #059669;
  --cyan-400: #22d3ee;
  --text: #f1f5f9;
  --text-soft: #cbd5e1;
  --muted: #94a3b8;
  --dim: #64748b;
  --ok: #34d399;
  --warn: #fbbf24;
  --err: #fb7185;
}
* { box-sizing: border-box; margin: 0; padding: 0; }
body {
  background:
    radial-gradient(900px 420px at 18% -10%, rgba(99,102,241,.13), transparent 65%),
    radial-gradient(760px 380px at 92% 0%, rgba(16,185,129,.09), transparent 60%),
    var(--bg);
  color: var(--text);
  font-family: Inter, ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  min-height: 100vh;
  font-size: 13px;
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
}
a { color: var(--indigo-400); text-decoration: none; }
a:hover { text-decoration: underline; }
.nav-toggle { display: none; }
.app { display: flex; min-height: 100vh; }

/* Sidebar */
.sidebar {
  width: 264px;
  flex-shrink: 0;
  background: linear-gradient(180deg, #0b101d 0%, #080c17 100%);
  border-right: 1px solid var(--line);
  color: var(--text-soft);
  height: 100vh;
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
}
.side-head {
  padding: 16px 18px;
  border-bottom: 1px solid var(--line);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.brand-row { display: flex; align-items: center; gap: 11px; min-width: 0; }
.brand-logo {
  width: 34px;
  height: 34px;
  flex-shrink: 0;
  border-radius: 10px;
  overflow: hidden;
  box-shadow: 0 4px 14px rgba(99,102,241,.28);
}
.brand-logo svg { width: 100%; height: 100%; display: block; }
.side-head .brand { font-size: 14.5px; font-weight: 700; color: #fff; letter-spacing: -.01em; display: flex; align-items: center; gap: 6px; }
.side-head .tag { font-size: 11px; color: var(--muted); margin-top: 1px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.side-head .close { display: none; color: var(--muted); cursor: pointer; padding: 4px 6px; border-radius: 6px; }
.side-nav { flex: 1; overflow-y: auto; padding: 14px 10px; }
.side-nav::-webkit-scrollbar { width: 5px; }
.side-nav::-webkit-scrollbar-thumb { background: #1e293b; border-radius: 99px; }
.side-nav .group { margin-bottom: 15px; }
.side-nav .group-title {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: .09em;
  color: var(--dim);
  padding: 0 10px 6px;
}
.side-nav a {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 7.5px 10px;
  border-radius: 9px;
  color: #cbd5e1;
  font-size: 12.8px;
  margin-bottom: 2px;
  border: 1px solid transparent;
  transition: background .15s, color .15s, border-color .15s;
}
.side-nav a svg { width: 15px; height: 15px; flex-shrink: 0; opacity: .72; }
.side-nav a:hover { background: rgba(99,102,241,.10); color: #fff; text-decoration: none; }
.side-nav a:hover svg { opacity: 1; color: var(--indigo-400); }
.side-nav a.active {
  background: linear-gradient(90deg, rgba(99,102,241,.22) 0%, rgba(16,185,129,.10) 100%);
  border-color: rgba(99,102,241,.38);
  color: #fff;
  font-weight: 600;
}
.side-nav a.active svg { opacity: 1; color: var(--emerald-400); }
.side-foot {
  padding: 12px 16px;
  border-top: 1px solid var(--line);
  font-size: 12px;
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 8px;
  background: rgba(7,11,20,.55);
}
.user-chip { display: flex; align-items: center; gap: 8px; min-width: 0; }
.user-avatar {
  width: 26px; height: 26px; border-radius: 999px;
  background: linear-gradient(135deg, var(--indigo-500), var(--emerald-500));
  color: #fff; font-weight: 700; font-size: 11px;
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
}
.side-foot a, .side-foot button.link-err {
  color: #fda4af; background: none; border: none; cursor: pointer; font-size: 12px; padding: 4px 8px; border-radius: 6px;
}
.side-foot button.link-err:hover { background: rgba(251,113,133,.12); }

/* Main Content & Topbar */
.content-area { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.topbar {
  background: rgba(11, 16, 29, 0.84);
  backdrop-filter: blur(12px);
  border-bottom: 1px solid var(--line);
  padding: 12px 22px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  position: sticky;
  top: 0;
  z-index: 20;
}
.topbar-left { display: flex; align-items: center; gap: 12px; min-width: 0; }
.topbar h1 { font-size: 15.5px; font-weight: 650; margin: 0; color: #fff; letter-spacing: -.01em; }
.topbar .topsub { color: var(--muted); font-size: 12px; margin-top: 1px; }
.topbar .menu { display: none; border: 1px solid var(--line-strong); background: var(--card); border-radius: 8px; padding: 6px 10px; cursor: pointer; color: var(--text); font-size: 12px; }
.wrap { max-width: 1360px; width: 100%; margin: 0 auto; padding: 20px 22px 32px; display: grid; gap: 16px; }

h1 { font-size: 19px; font-weight: 700; margin-bottom: 4px; color: #fff; }
h2 { font-size: 14px; font-weight: 600; margin-bottom: 6px; color: #f8fafc; }
h3 { font-size: 13px; font-weight: 600; color: #f8fafc; }
p.sub, .muted { color: var(--muted); font-size: 12px; }

/* Grids */
.grid { display: grid; gap: 12px; grid-template-columns: repeat(auto-fill, minmax(195px, 1fr)); }
.grid-2 { display: grid; gap: 14px; grid-template-columns: repeat(2, minmax(0, 1fr)); }
.grid-3 { display: grid; gap: 14px; grid-template-columns: repeat(3, minmax(0, 1fr)); }
.grid-4 { display: grid; gap: 10px; grid-template-columns: repeat(4, minmax(0, 1fr)); }
.grid-6 { display: grid; gap: 12px; grid-template-columns: repeat(6, minmax(0, 1fr)); }
.split-12 { display: grid; gap: 16px; grid-template-columns: 5fr 7fr; align-items: start; }
.split-4-8 { display: grid; gap: 16px; grid-template-columns: 4fr 8fr; align-items: start; }

/* Panels & Cards */
.panel, .card {
  background: linear-gradient(180deg, rgba(21,29,47,.88) 0%, rgba(17,24,39,.96) 100%);
  border: 1px solid var(--line);
  border-radius: 13px;
  padding: 16px;
  box-shadow: inset 0 1px 0 rgba(255,255,255,.03), 0 6px 20px rgba(2,6,23,.35);
}
.card { background: linear-gradient(180deg, rgba(17,24,39,.95) 0%, rgba(13,19,32,.98) 100%); }
.kpi-card { position: relative; overflow: hidden; }
.kpi-card::after {
  content: "";
  position: absolute;
  top: 0; left: 0; right: 0; height: 2px;
  background: linear-gradient(90deg, var(--indigo-500), var(--emerald-500));
  opacity: .55;
}
.card .label, .label { color: var(--muted); font-size: 10.5px; text-transform: uppercase; letter-spacing: .06em; font-weight: 600; }
.card .value { font-size: 24px; font-weight: 700; margin-top: 5px; color: #fff; font-variant-numeric: tabular-nums; letter-spacing: -.02em; }
.card .hint, .hint { color: var(--muted); font-size: 11.5px; margin-top: 4px; }
.stack { display: grid; gap: 12px; }
.row-between { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
.row-wrap { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }

/* Forms & Controls */
form.stack-form { display: grid; gap: 10px; }
label { font-size: 12px; color: var(--text-soft); font-weight: 500; display: block; margin-bottom: 4px; }
input, select, textarea {
  width: 100%;
  background: var(--input);
  border: 1px solid var(--line-strong);
  color: var(--text);
  border-radius: 8px;
  padding: 7.5px 10px;
  font-size: 12.5px;
  font-family: inherit;
  transition: border-color .15s, box-shadow .15s;
}
input::placeholder, textarea::placeholder { color: var(--dim); }
input[type=checkbox], input[type=radio] { width: auto; accent-color: var(--indigo-500); }
input[type=range] { accent-color: var(--emerald-500); padding: 2px 0; background: transparent; border: none; }
input:focus, select:focus, textarea:focus { outline: none; border-color: var(--indigo-500); box-shadow: 0 0 0 2px rgba(99,102,241,.22); }
select option { background: #0f172a; color: #f1f5f9; }

button, .btn-primary, .btn-secondary, .btn-danger {
  border-radius: 8px;
  padding: 7.5px 13px;
  font-weight: 550;
  cursor: pointer;
  font-size: 12.5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border: 1px solid transparent;
  text-decoration: none;
  transition: transform .08s, background .15s, border-color .15s, box-shadow .15s;
}
button, .btn-primary {
  background: linear-gradient(135deg, var(--indigo-600) 0%, var(--indigo-500) 100%);
  color: #fff;
  border-color: rgba(129,140,248,.35);
  box-shadow: 0 2px 10px rgba(79,70,229,.28);
}
button:hover, .btn-primary:hover {
  background: linear-gradient(135deg, #4338ca 0%, var(--indigo-600) 100%);
  text-decoration: none;
}
button.ghost, .btn-secondary {
  background: rgba(30,41,59,.65);
  color: var(--text-soft);
  border-color: var(--line-strong);
  box-shadow: none;
}
button.ghost:hover, .btn-secondary:hover { background: rgba(51,65,85,.75); color: #fff; text-decoration: none; }
.btn-danger {
  background: rgba(244,63,94,.12);
  color: #fda4af;
  border-color: rgba(244,63,94,.32);
  box-shadow: none;
}
.btn-danger:hover { background: rgba(244,63,94,.22); color: #fff; text-decoration: none; }
.btn-emerald {
  background: linear-gradient(135deg, var(--emerald-600) 0%, var(--emerald-500) 100%);
  color: #fff;
  border-color: rgba(52,211,153,.35);
}
.btn-sm { padding: 4.5px 10px; font-size: 11.5px; }
button:disabled { opacity: .48; cursor: not-allowed; }

/* Tables */
table { width: 100%; border-collapse: collapse; font-size: 12.5px; }
th, td { text-align: left; padding: 10px 12px; border-bottom: 1px solid var(--line); vertical-align: top; }
th {
  color: var(--muted);
  font-weight: 600;
  font-size: 10.8px;
  text-transform: uppercase;
  letter-spacing: .05em;
  background: rgba(9,14,26,.75);
}
tr:hover td { background: rgba(30,41,59,.22); }
.table-wrap { overflow-x: auto; border: 1px solid var(--line); border-radius: 13px; background: var(--card); }

/* Badges & Pills */
.badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2.5px 9px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 550;
  background: rgba(148,163,184,.12);
  color: var(--text-soft);
  border: 1px solid rgba(148,163,184,.2);
}
.badge.ok { background: rgba(16,185,129,.14); color: var(--emerald-400); border-color: rgba(16,185,129,.3); }
.badge.warn { background: rgba(245,158,11,.14); color: var(--warn); border-color: rgba(245,158,11,.3); }
.badge.err { background: rgba(244,63,94,.14); color: var(--err); border-color: rgba(244,63,94,.3); }
.badge.indigo { background: rgba(99,102,241,.16); color: var(--indigo-400); border-color: rgba(99,102,241,.35); }
.pill {
  display: inline-flex; align-items: center; padding: 4.5px 11px; border-radius: 999px;
  font-size: 11.5px; font-weight: 550; border: 1px solid var(--line-strong);
  background: var(--card-2); color: var(--text-soft);
}
.pill:hover { border-color: var(--indigo-500); color: #fff; text-decoration: none; }
.pill.active {
  background: linear-gradient(135deg, var(--indigo-600), var(--indigo-500));
  color: #fff; border-color: var(--indigo-400);
}

/* Banners & Flash */
.banner, .flash { padding: 10px 14px; border-radius: 10px; font-size: 12.5px; border: 1px solid; }
.banner.warn { background: rgba(245,158,11,.10); border-color: rgba(245,158,11,.32); color: #fde68a; }
.banner.info { background: rgba(99,102,241,.10); border-color: rgba(99,102,241,.32); color: #c7d2fe; }
.banner.ok, .flash.ok { background: rgba(16,185,129,.12); border-color: rgba(16,185,129,.34); color: #6ee7b7; }
.banner.err, .flash.err { background: rgba(244,63,94,.12); border-color: rgba(244,63,94,.34); color: #fda4af; }
.empty {
  color: var(--muted); padding: 28px; text-align: center;
  border: 1px dashed var(--line-strong); border-radius: 13px; background: rgba(15,22,36,.65);
}

/* Editor 9:16 Stage & Studio Widgets */
.stage-916 {
  width: 100%; max-width: 264px; aspect-ratio: 9/16; border-radius: 16px; overflow: hidden;
  background: #050811; border: 1px solid #2b3a52; position: relative;
  display: flex; flex-direction: column; justify-content: space-between; color: #fff; margin: 0 auto;
  box-shadow: 0 12px 32px rgba(0,0,0,.55);
}
.progress-track { width: 100%; height: 8px; background: #1e293b; border-radius: 999px; overflow: hidden; }
.progress-fill { height: 100%; background: linear-gradient(90deg, var(--indigo-500), var(--emerald-500)); transition: width .3s; }
.tabs { display: flex; gap: 8px; flex-wrap: wrap; }
.tab-btn {
  padding: 9px 15px; border-radius: 10px; border: 1px solid var(--line-strong);
  background: var(--card-2); color: var(--text-soft); font-weight: 600; cursor: pointer; box-shadow: none;
}
.tab-btn.active {
  border-color: var(--indigo-500);
  background: rgba(99,102,241,.15);
  color: #fff;
}
.tpl-grid { display: grid; gap: 9px; grid-template-columns: repeat(auto-fill, minmax(195px, 1fr)); }
.tpl-card {
  border: 1px solid var(--line-strong); border-radius: 10px; padding: 10px; cursor: pointer;
  display: block; background: var(--card-2); transition: border-color .15s, background .15s;
}
.tpl-card:hover { background: #162033; border-color: var(--indigo-400); }
.tpl-card.selected { border-color: var(--emerald-500); background: rgba(16,185,129,.10); }
.subcard { background: rgba(9,14,26,.65); border: 1px solid var(--line); border-radius: 10px; padding: 11px 12px; }
.sticky-col { position: sticky; top: 72px; }
code, pre {
  font-family: "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 11.5px;
  color: #a5b4fc;
}
.mt { margin-top: 10px; }
.hidden { display: none !important; }
.divider-list > * { padding: 9px 0; border-bottom: 1px solid var(--line); }
.divider-list > *:last-child { border-bottom: none; padding-bottom: 0; }

/* Login Page */
.login-shell {
  min-height: 100vh; display: flex; align-items: center; justify-content: center; padding: 24px;
}
.login-card {
  width: 100%; max-width: 440px;
  background: linear-gradient(180deg, rgba(21,29,47,.95) 0%, rgba(13,19,32,.98) 100%);
  border: 1px solid var(--line-strong); border-radius: 18px; padding: 28px;
  box-shadow: 0 24px 60px rgba(0,0,0,.6), inset 0 1px 0 rgba(255,255,255,.05);
}

@media (max-width: 1080px) {
  .grid-6 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .split-12, .split-4-8, .grid-3 { grid-template-columns: 1fr; }
}
@media (max-width: 900px) {
  .sidebar { position: fixed; z-index: 40; transform: translateX(-100%); transition: transform .2s; }
  .side-head .close, .topbar .menu { display: inline-block; }
  #nav-toggle:checked + .app .sidebar { transform: translateX(0); }
  .wrap { padding: 14px; }
  .grid-2, .grid-4, .grid-6 { grid-template-columns: 1fr; }
}
"#;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).replace('+', " ")
}

pub fn wib_now_label() -> String {
    let wib = FixedOffset::east_opt(7 * 3600).unwrap();
    chrono::Utc::now()
        .with_timezone(&wib)
        .format("%d %b %Y %H:%M WIB")
        .to_string()
}

pub fn flash_html(query: Option<&str>) -> String {
    let mut out = String::new();
    let mut seen = std::collections::HashSet::new();
    for pair in query.unwrap_or("").split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k.is_empty() || !seen.insert(k.to_string()) {
            continue;
        }
        let val = esc(&percent_decode(v));
        let (cls, text) = match k {
            "error" | "err" | "failed" => (
                "err",
                if val.is_empty() { "Terjadi kesalahan.".to_string() } else { val },
            ),
            "saved" => (
                "ok",
                if val.is_empty() || val == "1" {
                    "Perubahan berhasil disimpan.".to_string()
                } else {
                    val
                },
            ),
            "tts" => ("ok", if val == "ok" { "Voiceover / TTS berhasil dibuat.".into() } else { format!("TTS: {val}") }),
            "generated" => ("ok", format!("Konten #{} berhasil dibuat.", if val.is_empty() { "-" } else { &val })),
            "uploaded" => ("ok", "Berkas aset berhasil diunggah.".to_string()),
            "updated" => ("ok", "Data berhasil diperbarui.".to_string()),
            "deleted" => ("ok", "Data berhasil dihapus.".to_string()),
            "published" => ("ok", format!("{val} jadwal dipublikasikan.")),
            "render" => ("ok", format!("Render Remotion #{val} dijadwalkan.")),
            "created" | "model_selected" | "key_deleted" => (
                "ok",
                format!("Pengaturan diperbarui{}.", if val.is_empty() { String::new() } else { format!(": {val}") }),
            ),
            _ => continue,
        };
        out.push_str(&format!("<div class=\"flash {cls}\">{text}</div>"));
    }
    out
}

fn nav_icon(key: &str) -> &'static str {
    match key {
        "dashboard" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="7" height="9" rx="1.5"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="14" y="12" width="7" height="9" rx="1.5"/><rect x="3" y="16" width="7" height="5" rx="1.5"/></svg>"#,
        "tiktok" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 12a4 4 0 1 0 4 4V4a5 5 0 0 0 5 5"/></svg>"#,
        "tiktok-analytics" | "analytics" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 3v18h18"/><path d="M18 17V9"/><path d="M13 17V5"/><path d="M8 17v-3"/></svg>"#,
        "readiness" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 11l3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>"#,
        "affiliate" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 2L3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4z"/><line x1="3" y1="6" x2="21" y2="6"/><path d="M16 10a4 4 0 0 1-8 0"/></svg>"#,
        "approved" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M9 12l2 2 4-4"/></svg>"#,
        "campaigns" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 11l18-5v12L3 14v-3z"/><path d="M11.6 16.8a3 3 0 1 1-5.8-1.6"/></svg>"#,
        "content" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/></svg>"#,
        "research" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/></svg>"#,
        "scripts" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" y1="19" x2="12" y2="22"/></svg>"#,
        "assets" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="M21 15l-5-5L5 21"/></svg>"#,
        "video" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="15" height="16" rx="2"/><path d="M17 8l5-3v14l-5-3z"/></svg>"#,
        "ideas" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 18h6"/><path d="M10 22h4"/><path d="M15.09 14c.18-.98.65-1.74 1.41-2.5A4.65 4.65 0 0 0 18 8 6 6 0 0 0 6 8c0 1 .23 2.23 1.5 3.5A4.61 4.61 0 0 1 8.91 14"/></svg>"#,
        "strategy" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>"#,
        "agents" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="11" width="18" height="10" rx="2"/><circle cx="12" cy="5" r="2"/><path d="M12 7v4"/></svg>"#,
        "publishing" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="4" width="18" height="18" rx="2"/><line x1="16" y1="2" x2="16" y2="6"/><line x1="8" y1="2" x2="8" y2="6"/><line x1="3" y1="10" x2="21" y2="10"/></svg>"#,
        "settings-ai" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 3l1.9 4.5L18.5 9l-4.6 1.5L12 15l-1.9-4.5L5.5 9l4.6-1.5L12 3z"/></svg>"#,
        "settings-tts" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>"#,
        "settings-general" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"#,
        _ => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>"#,
    }
}

pub fn layout_with_query(title: &str, active: &str, body: &str, query: Option<&str>) -> Html<String> {
    let item = |href: &str, label: &str, key: &str| {
        let class = if key == active { " class=\"active\"" } else { "" };
        format!("<a href=\"{href}\"{class}>{}{label}</a>", nav_icon(key))
    };
    let nav_main = item("/dashboard", "Dashboard", "dashboard");
    let nav_tiktok = [
        item("/tiktok", "Akun TikTok", "tiktok"),
        item("/tiktok/analytics", "Analytics TikTok", "tiktok-analytics"),
    ]
    .join("");
    let nav_affiliate = [
        item("/affiliate/readiness", "Kesiapan Affiliate", "readiness"),
        item("/affiliate", "Riset Produk", "affiliate"),
        item("/affiliate/approved", "Produk Disetujui", "approved"),
        item("/campaigns", "Campaign", "campaigns"),
    ]
    .join("");
    let nav_content = [
        item("/content", "Content Library & Approval", "content"),
        item("/content/research", "AI Content Research", "research"),
        item("/content/scripts", "AI Script & Voiceover", "scripts"),
        item("/content/assets", "Visual Asset Manager", "assets"),
        item("/video", "Video Producer 9:16", "video"),
    ]
    .join("");
    let nav_ops = [
        item("/ideas", "Bank Ide Konten", "ideas"),
        item("/strategy", "Strategi & Pilar Konten", "strategy"),
        item("/agents", "AI Agent", "agents"),
        item("/publishing", "Jadwal Publikasi", "publishing"),
        item("/analytics", "Analitik Sistem", "analytics"),
    ]
    .join("");
    let nav_settings = [
        item("/settings/ai-providers", "AI Provider (OpenRouter / Gemini)", "settings-ai"),
        item("/settings/tts", "Text-to-Speech (Gemini / Cloud)", "settings-tts"),
        item("/settings/general", "Pengaturan Umum & Queue", "settings-general"),
        item("/activity-logs", "Log Aktivitas", "activity-logs"),
    ]
    .join("");

    let wib_now = wib_now_label();
    Html(format!(
        "<!DOCTYPE html>\n<html lang=\"id\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{title} — AVIA Studio</title>\n<link rel=\"icon\" type=\"image/svg+xml\" href=\"/favicon.svg\">\n<link rel=\"icon\" type=\"image/png\" href=\"/icon.png\">\n<style>{CSS}</style>\n</head>\n<body>\n<input type=\"checkbox\" id=\"nav-toggle\" class=\"nav-toggle\">\n<div class=\"app\">\n<aside class=\"sidebar\">\n<div class=\"side-head\">\n<div class=\"brand-row\"><div class=\"brand-logo\">{AVIA_SVG_ICON}</div><div style=\"min-width:0\"><div class=\"brand\">AVIA Studio</div><div class=\"tag\">Universal Affiliate · @avia.studio</div></div></div>\n<label for=\"nav-toggle\" class=\"close\">✕</label>\n</div>\n<nav class=\"side-nav\">\n<div class=\"group\">{nav_main}</div>\n<div class=\"group\"><div class=\"group-title\">TikTok</div>{nav_tiktok}</div>\n<div class=\"group\"><div class=\"group-title\">Affiliate</div>{nav_affiliate}</div>\n<div class=\"group\"><div class=\"group-title\">Content &amp; Video Studio</div>{nav_content}</div>\n<div class=\"group\"><div class=\"group-title\">Operasional &amp; Modul</div>{nav_ops}</div>\n<div class=\"group\"><div class=\"group-title\">AI Provider &amp; Pengaturan</div>{nav_settings}</div>\n</nav>\n<div class=\"side-foot\"><div class=\"user-chip\"><span class=\"user-avatar\">AV</span><span>AVIA Owner</span></div><form method=\"post\" action=\"/logout\"><button type=\"submit\" class=\"link-err\">Keluar</button></form></div>\n</aside>\n<div class=\"content-area\">\n<header class=\"topbar\">\n<div class=\"topbar-left\"><label for=\"nav-toggle\" class=\"menu\">☰ Menu</label><div><h1>{title}</h1><div class=\"topsub\">Affiliate Video Intelligence Automation · Rust Axum + Remotion v4</div></div></div>\n<div class=\"row-wrap\"><span class=\"badge\">{wib_now}</span><span class=\"badge indigo\">Studio v2.0</span></div>\n</header>\n<main class=\"wrap\">{}{body}</main>\n</div>\n</div>\n</body>\n</html>",
        flash_html(query)
    ))
}

pub fn css_only() -> axum::response::Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS).into_response()
}

pub fn favicon_svg() -> axum::response::Response {
    ([(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")], AVIA_SVG_ICON).into_response()
}

pub fn icon_png() -> axum::response::Response {
    ([(header::CONTENT_TYPE, "image/png")], AVIA_PNG_ICON).into_response()
}

pub fn status_badge<'a>(st: &'a str) -> (&'static str, &'a str) {
    match st {
        "connected" | "approved" | "completed" | "video_ready" | "published" | "ok" | "info" => ("ok", st),
        "configured_untested" | "pending_approval" | "preparing" | "rendering" | "finalizing" | "queued" | "ready_to_render" | "voiceover_ready" | "token_expired" | "analyzed" | "warning" => ("warn", st),
        "failed" | "rejected" | "revoked" | "cancelled" | "error" => ("err", st),
        _ => ("", st),
    }
}

pub fn page_login(error: Option<&str>, query: Option<&str>) -> Html<String> {
    let flash = error
        .map(|e| format!("<div class=\"flash err mt\">{}</div>", esc(e)))
        .unwrap_or_default();
    let body = format!(
        "<div class=\"login-shell\">\
        <div class=\"login-card\">\
          <div class=\"brand-row\" style=\"margin-bottom:14px\">\
            <div class=\"brand-logo\" style=\"width:44px;height:44px;border-radius:12px\">{AVIA_SVG_ICON}</div>\
            <div><div class=\"badge indigo\" style=\"margin-bottom:4px\">AVIA Studio v2.0</div><h1>AVIA Affiliate AI</h1></div>\
          </div>\
          <p class=\"sub\">Masuk untuk mengelola riset produk TikTok Shop, naskah AI, voiceover Indonesia, dan produksi video 9:16.</p>\
          {}{flash}\
          <form method=\"post\" action=\"/login\" class=\"stack-form mt\" style=\"margin-top:18px\">\
            <div><label>Email</label><input type=\"email\" name=\"email\" required autofocus placeholder=\"owner@avia.local\"></div>\
            <div><label>Kata Sandi</label><input type=\"password\" name=\"password\" required placeholder=\"••••••••\"></div>\
            <div class=\"row-between\" style=\"font-size:12px\">\
              <label style=\"display:inline-flex;align-items:center;gap:6px;margin:0;color:var(--muted)\"><input type=\"checkbox\" name=\"remember\" value=\"1\"> Ingat sesi ini</label>\
              <span class=\"hint\" style=\"margin:0\">Zona waktu: WIB</span>\
            </div>\
            <button type=\"submit\" style=\"width:100%;padding:10px;margin-top:4px\">Masuk ke Studio</button>\
          </form>\
        </div>\
        </div>",
        flash_html(query)
    );
    Html(format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Masuk — AVIA Studio</title><link rel=\"icon\" type=\"image/svg+xml\" href=\"/favicon.svg\"><link rel=\"icon\" type=\"image/png\" href=\"/icon.png\"><style>{CSS}</style></head><body>{body}</body></html>"
    ))
}

pub fn page_dashboard(stats: &Value, heartbeat: Option<&str>, query: Option<&str>) -> Html<String> {
    let g = |k: &str| stats[k].as_i64().unwrap_or(0);
    let ai = &stats["providers"]["ai"];
    let tts = &stats["providers"]["tts"];
    let vid = &stats["providers"]["video"];
    let tk = &stats["providers"]["tiktok"];
    let q_stats = &stats["providers"]["queue"];

    let (ai_cls, _) = status_badge(ai["status"].as_str().unwrap_or("not_configured"));
    let (tts_cls, _) = status_badge(tts["status"].as_str().unwrap_or("not_configured"));
    let vid_ready = vid["ready"].as_bool().unwrap_or(false);
    let tk_conn = tk["account_status"].as_str() == Some("connected");

    let acts: String = stats["recent_activities"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|a| {
                    format!(
                        "<div class=\"subcard\" style=\"padding:9px 11px\">\
                         <div class=\"row-between\"><strong>{} · {}</strong><span class=\"hint\" style=\"margin:0\">{}</span></div>\
                         <div class=\"muted\" style=\"margin-top:2px\">{}</div></div>",
                        esc(a["module"].as_str().unwrap_or("-")),
                        esc(a["action"].as_str().unwrap_or("-")),
                        esc(a["created_at"].as_str().unwrap_or("")),
                        esc(a["description"].as_str().unwrap_or("")),
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    let body = format!(
        "<div class=\"grid-6\">\
        <div class=\"card kpi-card\"><div class=\"label\">Total Ide Konten</div><div class=\"value\">{}</div><div class=\"hint\">content_ideas</div></div>\
        <div class=\"card kpi-card\"><div class=\"label\">Konten Draft</div><div class=\"value\">{}</div><div class=\"hint\">script_draft</div></div>\
        <div class=\"card kpi-card\"><div class=\"label\">Menunggu Approval</div><div class=\"value\">{}</div><div class=\"hint\">Review manual aktif</div></div>\
        <div class=\"card kpi-card\"><div class=\"label\">Video Selesai Render</div><div class=\"value\">{}</div><div class=\"hint\">Remotion 9:16</div></div>\
        <div class=\"card kpi-card\"><div class=\"label\">Jadwal Publikasi</div><div class=\"value\">{}</div><div class=\"hint\">Target: {} video/hari</div></div>\
        <div class=\"card kpi-card\"><div class=\"label\">Produk Terverifikasi</div><div class=\"value\">{}</div><div class=\"hint\">Approved TikTok Shop</div></div>\
        </div>\
        <div class=\"grid-3\">\
        <div class=\"panel stack\">\
          <div class=\"row-between\"><div><div class=\"label\">AI Provider</div><h3 style=\"margin-top:2px\">{}</h3></div><span class=\"badge {ai_cls}\">{}</span></div>\
          <div class=\"muted\">Model default: <strong style=\"color:var(--text)\">{}</strong><br>Fallback: <strong style=\"color:var(--text)\">{}</strong> · OpenRouter: {} · Gemini: {}<br>Pengujian terakhir: {}</div>\
          <a href=\"/settings/ai-providers\" class=\"btn-secondary btn-sm\">Atur AI Provider</a>\
        </div>\
        <div class=\"panel stack\">\
          <div class=\"row-between\"><div><div class=\"label\">TTS Bahasa Indonesia</div><h3 style=\"margin-top:2px\">{}</h3></div><span class=\"badge {tts_cls}\">{}</span></div>\
          <div class=\"muted\">Suara aktif: <strong style=\"color:var(--text)\">{}</strong> (id-ID)<br>Provider: <code>{}</code><br>Pengujian terakhir: {}</div>\
          <a href=\"/settings/tts\" class=\"btn-secondary btn-sm\">Atur TTS Provider</a>\
        </div>\
        <div class=\"panel stack\">\
          <div class=\"row-between\"><div><div class=\"label\">Sistem Antrean &amp; Scheduler</div><h3 style=\"margin-top:2px\">Tokio Async + PostgreSQL</h3></div><span class=\"badge {}\">{}</span></div>\
          <div class=\"muted\">Antrean tertunda: <strong style=\"color:var(--text)\">{}</strong> · Gagal: <strong style=\"color:var(--text)\">{}</strong><br>Mode: <strong style=\"color:var(--text)\">{}</strong> · {}<br>Heartbeat: {}</div>\
          <a href=\"/settings/general\" class=\"btn-secondary btn-sm\">Kelola Queue &amp; Umum</a>\
        </div>\
        </div>\
        <div class=\"split-12\">\
          <div class=\"panel stack\">\
            <div class=\"row-between\"><h2>Kesiapan Alur Produksi AVIA</h2><span class=\"badge indigo\">Target: {} Video/Hari</span></div>\
            <div class=\"divider-list\">\
              <div class=\"row-between\"><div><strong>1. Koneksi OpenRouter &amp; Google Gemini</strong><div class=\"hint\">Fondasi analisis produk, strategi konten, dan penulisan naskah.</div></div><span class=\"badge {ai_cls}\">{}</span></div>\
              <div class=\"row-between\"><div><strong>2. Indonesian TTS (Gemini TTS / Cloud TTS)</strong><div class=\"hint\">Dubbing Bahasa Indonesia terkonversi WAV master &amp; MP3 preview.</div></div><span class=\"badge {tts_cls}\">{}</span></div>\
              <div class=\"row-between\"><div><strong>3. Video Rendering (Remotion v4 + FFmpeg)</strong><div class=\"hint\">{}</div></div><span class=\"badge {}\">{}</span></div>\
              <div class=\"row-between\"><div><strong>4. Akun TikTok {} &amp; Affiliate</strong><div class=\"hint\">Login Kit OAuth v2 &amp; kesiapan program TikTok Shop Affiliate.</div></div><span class=\"badge {}\">{}</span></div>\
            </div>\
          </div>\
          <div class=\"panel stack\">\
            <div class=\"row-between\"><h2>Aktivitas Terbaru</h2><a href=\"/activity-logs\" class=\"hint\">Lihat semua →</a></div>\
            {}\
          </div>\
        </div>",
        g("content_ideas"),
        g("draft_contents"),
        g("pending_approval"),
        g("rendered_videos"),
        g("scheduled_publications"),
        stats["daily_target"].as_i64().unwrap_or(1),
        g("verified_products"),
        esc(ai["name"].as_str().unwrap_or("AI Provider")),
        esc(ai["status"].as_str().unwrap_or("not_configured")),
        esc(ai["default_model"].as_str().unwrap_or("Belum dipilih")),
        if ai["fallback_enabled"].as_bool().unwrap_or(false) { "Aktif" } else { "Nonaktif" },
        esc(ai["openrouter_status"].as_str().unwrap_or("-")),
        esc(ai["gemini_status"].as_str().unwrap_or("-")),
        esc(ai["last_tested_at"].as_str().unwrap_or("Belum pernah diuji")),
        esc(tts["name"].as_str().unwrap_or("Gemini TTS")),
        esc(tts["status"].as_str().unwrap_or("not_configured")),
        esc(tts["voice_id"].as_str().unwrap_or("Kore")),
        esc(tts["slug"].as_str().unwrap_or("google_gemini_tts")),
        esc(tts["last_tested_at"].as_str().unwrap_or("Belum pernah diuji")),
        if q_stats["failed"].as_i64().unwrap_or(0) > 0 { "err" } else { "ok" },
        if q_stats["failed"].as_i64().unwrap_or(0) > 0 { "Perlu Cek" } else { "Siap" },
        q_stats["pending"].as_i64().unwrap_or(0),
        q_stats["failed"].as_i64().unwrap_or(0),
        esc(stats["operational_mode"].as_str().unwrap_or("semi_automatic")),
        esc(stats["timezone"].as_str().unwrap_or("Asia/Jakarta")),
        esc(heartbeat.unwrap_or("Belum ada catatan")),
        stats["daily_target"].as_i64().unwrap_or(1),
        if ai["configured"].as_bool().unwrap_or(false) { "Siap" } else { "Perlu Key" },
        if tts["configured"].as_bool().unwrap_or(false) { "Siap" } else { "Perlu Kredensial" },
        esc(vid["message"].as_str().unwrap_or("")),
        if vid_ready { "ok" } else { "warn" },
        if vid_ready { "Siap" } else { "Perlu Setup" },
        esc(tk["handle"].as_str().unwrap_or("@avia.studio")),
        if tk_conn { "ok" } else { "warn" },
        esc(tk["account_status"].as_str().unwrap_or("not_connected")),
        if acts.is_empty() { "<div class=\"empty\">Belum ada catatan aktivitas. Mulai dengan mengonfigurasi AI Provider atau TTS.</div>".to_string() } else { format!("<div class=\"stack\">{acts}</div>") },
    );
    layout_with_query("Dashboard", "dashboard", &body, query)
}

pub fn page_tiktok(account: Option<&Value>, oauth_ready: bool, env_name: &str, redirect_uri: &str, scopes: &str, query: Option<&str>) -> Html<String> {
    let acc_id = account.and_then(|a| a["id"].as_i64()).unwrap_or(0);
    let name = account.and_then(|a| a["display_name"].as_str()).unwrap_or("AVIA Studio");
    let handle = account.and_then(|a| a["handle"].as_str()).unwrap_or("@avia.studio");
    let status = account.and_then(|a| a["status"].as_str()).unwrap_or("not_connected");
    let ext_id = account.and_then(|a| a["external_account_id"].as_str()).unwrap_or("");
    let avatar_url = account.and_then(|a| a["avatar_url"].as_str()).unwrap_or("");
    let last_err = account.and_then(|a| a["last_error"].as_str()).unwrap_or("");
    let expires_at = account.and_then(|a| a["token_expires_at"].as_str()).unwrap_or("Belum ada token aktif");
    let connected_at = account.and_then(|a| a["connected_at"].as_str()).unwrap_or("Belum pernah terhubung");
    let (badge_cls, _) = status_badge(status);
    let is_connected = status == "connected";

    let avatar_html = if !avatar_url.is_empty() {
        format!("<img src=\"{}\" alt=\"Avatar TikTok\" style=\"width:48px;height:48px;border-radius:999px;object-fit:cover;border:1px solid var(--line-strong)\">", esc(avatar_url))
    } else {
        "<div class=\"user-avatar\" style=\"width:48px;height:48px;font-size:15px\">AV</div>".to_string()
    };

    let scope_badges: String = account
        .and_then(|a| a["scopes"].as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .map(|s| format!("<span class=\"badge ok\"><code>{}</code></span> ", esc(s)))
                .collect()
        })
        .unwrap_or_else(|| format!("<span class=\"muted\">Scope default saat OAuth: <code>{}</code></span>", esc(scopes)));

    let stats = account.map(|a| &a["profile_stats"]);
    let stats_html = if is_connected && stats.map(|s| s.is_object() && !s.as_object().unwrap().is_empty()).unwrap_or(false) {
        let s = stats.unwrap();
        let num = |k: &str| s[k].as_i64().map(|v| v.to_string()).unwrap_or_else(|| "—".into());
        let bio = s["bio_description"].as_str().unwrap_or("");
        format!(
            "<div class=\"grid-2\">\
             <div class=\"card\"><div class=\"label\">Followers</div><div class=\"value\">{}</div></div>\
             <div class=\"card\"><div class=\"label\">Total Likes</div><div class=\"value\">{}</div></div>\
             <div class=\"card\"><div class=\"label\">Video Publik</div><div class=\"value\">{}</div></div>\
             <div class=\"card\"><div class=\"label\">Following</div><div class=\"value\">{}</div></div>\
             </div>{}",
            num("follower_count"), num("likes_count"), num("video_count"), num("following_count"),
            if bio.is_empty() { String::new() } else { format!("<div class=\"subcard\"><strong>Bio:</strong> {}</div>", esc(bio)) }
        )
    } else {
        "<div class=\"empty\">Data profil TikTok belum tersedia melalui integrasi resmi. Hubungkan akun dengan scope <code>user.info.basic</code>, <code>user.info.profile</code>, dan <code>user.info.stats</code>.</div>".to_string()
    };

    let actions = if acc_id > 0 && matches!(status, "connected" | "token_expired" | "revoked") {
        format!(
            "<form method=\"post\" action=\"/tiktok/{acc_id}/sync\" style=\"display:inline\"><button type=\"submit\" class=\"btn-secondary\">Sinkronkan Info Akun</button></form>\
             <form method=\"post\" action=\"/tiktok/{acc_id}/refresh\" style=\"display:inline\"><button type=\"submit\" class=\"btn-secondary\">Refresh Token</button></form>\
             <form method=\"post\" action=\"/tiktok/{acc_id}/disconnect\" style=\"display:inline\" onsubmit=\"return confirm('Putus koneksi akun TikTok dan hapus token terenkripsi?')\"><button type=\"submit\" class=\"btn-danger\">Disconnect TikTok</button></form>"
        )
    } else {
        String::new()
    };

    let body = format!(
        "<div class=\"split-12\">\
          <div class=\"panel stack\">\
            <div class=\"row-between\">\
              <div class=\"row-wrap\">{avatar_html}<div><h3>{}</h3><div class=\"muted\">{} {}</div></div></div>\
              <span class=\"badge {badge_cls}\">{}</span>\
            </div>\
            {}\
            <div class=\"grid-2 subcard\">\
              <div><div class=\"label\">Status Token</div><div style=\"margin-top:3px\">{}</div></div>\
              <div><div class=\"label\">Terakhir Terhubung</div><div style=\"margin-top:3px\">{}</div></div>\
            </div>\
            <div><div class=\"label\">Izin OAuth (Scopes)</div><div class=\"mt\">{scope_badges}</div></div>\
            {}\
            <div class=\"row-wrap\">\
              {}\
              {actions}\
            </div>\
            <div class=\"hint\">Aplikasi menggunakan OAuth 2.0 resmi TikTok (PKCE + State CSRF), tidak pernah meminta password, dan token disimpan terenkripsi AES-256-GCM.</div>\
          </div>\
          <div class=\"stack\">\
            <div class=\"panel stack\"><h2>Informasi Akun (Display API)</h2>{stats_html}</div>\
            <div class=\"panel stack\"><div class=\"row-between\"><h2>Status Analytics TikTok</h2><a href=\"/tiktok/analytics\" class=\"hint\">Detail →</a></div>\
            <div class=\"banner info\">TikTok Display API tidak menyediakan demografi audiens, retention, atau komisi affiliate. Tidak ada angka fiktif yang ditampilkan.</div></div>\
          </div>\
        </div>",
        esc(name),
        esc(handle),
        if ext_id.is_empty() { String::new() } else { format!("· ID: <code>{}</code>", esc(ext_id)) },
        esc(status),
        if !oauth_ready {
            format!("<div class=\"banner warn\"><strong>Menunggu Kredensial TikTok Developer:</strong> Isi <code>TIKTOK_CLIENT_KEY</code>, <code>TIKTOK_CLIENT_SECRET</code>, <code>TIKTOK_REDIRECT_URI</code> di <code>.env</code>. Callback: <code>{}</code> · Mode: <strong>{}</strong></div>", esc(redirect_uri), esc(env_name))
        } else { String::new() },
        esc(expires_at),
        esc(connected_at),
        if last_err.is_empty() { String::new() } else { format!("<div class=\"banner err\"><strong>Error terakhir:</strong> {}</div>", esc(last_err)) },
        if !is_connected {
            let lbl = if matches!(status, "token_expired" | "revoked") { "Reconnect TikTok" } else { "Connect TikTok (OAuth Resmi)" };
            let dis = if oauth_ready { "" } else { "disabled" };
            format!("<form method=\"post\" action=\"/dashboard/tiktok/connect\" style=\"display:inline\"><input type=\"hidden\" name=\"platform\" value=\"web\"><button type=\"submit\" {dis}>{lbl}</button></form>")
        } else { String::new() },
    );
    layout_with_query("Akun TikTok", "tiktok", &body, query)
}

pub fn page_tiktok_analytics(account: Option<&Value>, query: Option<&str>) -> Html<String> {
    let stats = account.map(|a| &a["profile_stats"]);
    let has_stats = account.and_then(|a| a["status"].as_str()) == Some("connected")
        && stats.map(|s| s["follower_count"].is_number() || s["video_count"].is_number()).unwrap_or(false);
    let stats_cards = if has_stats {
        let s = stats.unwrap();
        let num = |k: &str| s[k].as_i64().map(|v| v.to_string()).unwrap_or_else(|| "—".into());
        format!(
            "<div class=\"grid-4\">\
             <div class=\"card kpi-card\"><div class=\"label\">Followers (API Resmi)</div><div class=\"value\">{}</div></div>\
             <div class=\"card kpi-card\"><div class=\"label\">Total Likes</div><div class=\"value\">{}</div></div>\
             <div class=\"card kpi-card\"><div class=\"label\">Video Publik</div><div class=\"value\">{}</div></div>\
             <div class=\"card kpi-card\"><div class=\"label\">Following</div><div class=\"value\">{}</div></div>\
             </div>",
            num("follower_count"), num("likes_count"), num("video_count"), num("following_count")
        )
    } else {
        "<div class=\"empty\"><span class=\"badge\">Akses Analytics Belum Tersedia</span><div style=\"margin-top:8px\"><strong>Data Analytics TikTok Belum Tersedia Melalui Integrasi Resmi.</strong><br>Hubungkan akun TikTok pada menu <a href=\"/tiktok\">Akun TikTok</a> dengan izin <code>user.info.stats</code> untuk statistik ringkas resmi.</div></div>".to_string()
    };
    let body = format!(
        "{stats_cards}\
        <div class=\"panel stack\"><h2>Kebutuhan Izin &amp; Batasan API Resmi TikTok</h2>\
        <ul style=\"padding-left:18px\" class=\"muted\">\
        <li>Statistik ringkas akun (followers, likes, video count) memerlukan OAuth aktif dengan scope <code>user.info.stats</code>.</li>\
        <li>Analytics mendalam TikTok Studio (demografi audiens, retention, average watch time) tidak tersedia lewat Display API standar.</li>\
        <li>Analytics komisi, klik produk, dan GMV memerlukan persetujuan terpisah pada TikTok Shop Partner Center.</li>\
        </ul></div>"
    );
    layout_with_query("Analytics TikTok", "tiktok-analytics", &body, query)
}

pub fn page_affiliate_readiness(account: Option<&Value>, shop_api_ready: bool, categories: &[Value], query: Option<&str>) -> Html<String> {
    let handle = account.and_then(|a| a["handle"].as_str()).unwrap_or("@avia.studio");
    let status = account.and_then(|a| a["status"].as_str()).unwrap_or("not_connected");
    let cat_pills: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| format!("<span class=\"badge indigo\">{}</span> ", esc(c["name"].as_str().unwrap_or(""))))
        .collect();
    let body = format!(
        "<div class=\"banner warn\"><strong>Verifikasi Manual Diperlukan:</strong> Keberhasilan koneksi OAuth Login Kit tidak otomatis memberikan akses katalog produk/komisi TikTok Shop Affiliate. Periksa kelayakan kreator langsung di aplikasi TikTok / TikTok Shop Creator Center.</div>\
        <div class=\"grid-2\">\
          <div class=\"panel stack\">\
            <h2>Status Komponen Integrasi</h2>\
            <div class=\"table-wrap\">\
            <table>\
              <tr><td>Akun TikTok ({})</td><td><span class=\"badge {}\">{}</span></td></tr>\
              <tr><td>Status TikTok Shop Affiliate</td><td><span class=\"badge warn\">Belum Terverifikasi via API</span></td></tr>\
              <tr><td>Akses Creator Affiliate Center</td><td><span class=\"badge\">Periksa Manual</span></td></tr>\
              <tr><td>TikTok Shop Affiliate Product API</td><td><span class=\"badge {}\">{}</span></td></tr>\
            </table>\
            </div>\
          </div>\
          <div class=\"panel stack\">\
            <h2>Persyaratan &amp; Tautan Resmi</h2>\
            <ul style=\"padding-left:18px\" class=\"muted\">\
              <li>Status keikutsertaan Program TikTok Shop Affiliate wilayah Indonesia.</li>\
              <li>Verifikasi KTP &amp; penautan rekening bank lokal di Creator Center.</li>\
              <li>Pendaftaran aplikasi Partner Center untuk akses API produk otomatis.</li>\
            </ul>\
            <div class=\"row-wrap\">\
              <a href=\"https://partner.tiktokshop.com/\" target=\"_blank\" rel=\"noopener noreferrer\" class=\"btn-secondary btn-sm\">TikTok Shop Partner Center ↗</a>\
              <a href=\"https://developers.tiktok.com/\" target=\"_blank\" rel=\"noopener noreferrer\" class=\"btn-secondary btn-sm\">TikTok for Developers ↗</a>\
            </div>\
          </div>\
        </div>\
        <div class=\"panel stack\">\
          <div class=\"row-between\"><h2>15 Kategori Universal TikTok Shop</h2><a href=\"/affiliate\" class=\"btn-primary btn-sm\">Buka Riset Produk →</a></div>\
          <div class=\"row-wrap\">{cat_pills}</div>\
        </div>",
        esc(handle),
        if status == "connected" { "ok" } else { "" },
        esc(status),
        if shop_api_ready { "ok" } else { "warn" },
        if shop_api_ready { "Kredensial Tersedia" } else { "Menunggu Akses API" },
    );
    layout_with_query("Kesiapan Affiliate", "readiness", &body, query)
}

pub fn page_affiliate(
    products: &[Value],
    categories: &[Value],
    api_configured: bool,
    active_status: &str,
    active_cat_id: i64,
    query: Option<&str>,
) -> Html<String> {
    let root_cats: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| {
            let cid = c["id"].as_i64().unwrap_or(0);
            let sel = if active_cat_id == cid { " selected" } else { "" };
            format!("<option value=\"{cid}\"{sel}>{}</option>", esc(c["name"].as_str().unwrap_or("")))
        })
        .collect();
    let root_cat_names: String = categories
        .iter()
        .filter(|c| c["parent_id"].is_null())
        .map(|c| format!("<option value=\"{}\">{}</option>", esc(c["name"].as_str().unwrap_or("")), esc(c["name"].as_str().unwrap_or(""))))
        .collect();

    let status_pills = [
        ("", "Semua"),
        ("discovered", "Ditemukan"),
        ("analyzed", "Dianalisis AI"),
        ("pending_approval", "Menunggu Persetujuan"),
        ("approved", "Disetujui (Approved)"),
        ("rejected", "Ditolak (Rejected)"),
        ("archived", "Diarsipkan"),
    ]
    .iter()
    .map(|(s, label)| {
        let active = if active_status == *s { " active" } else { "" };
        format!("<a href=\"/affiliate?status={s}\" class=\"pill{active}\">{label}</a>")
    })
    .collect::<Vec<_>>()
    .join(" ");

    let cards: String = if products.is_empty() {
        "<div class=\"empty\"><strong>Belum Ada Produk Affiliate Tersimpan.</strong><br>Klik <strong>+ Tambah Produk Manual</strong> untuk memasukkan produk dari kategori apa pun tanpa produk dummy.</div>".to_string()
    } else {
        products
            .iter()
            .map(|p| {
                let pid = p["id"].as_i64().unwrap_or(0);
                let name = esc(p["name"].as_str().unwrap_or("-"));
                let cat = esc(p["category"].as_str().unwrap_or("-"));
                let sub = p["subcategory"].as_str().filter(|s| !s.is_empty()).map(|s| format!(" · {}", esc(s))).unwrap_or_default();
                let brand = esc(p["brand"].as_str().unwrap_or("Tidak tersedia"));
                let seller = esc(p["seller_name"].as_str().unwrap_or("Tidak tersedia"));
                let price = p["price"].as_str().or_else(|| p["price"].as_f64().map(|_| "")).unwrap_or("");
                let price_str = if !price.is_empty() { format!("Rp{price}") } else if let Some(v) = p["price"].as_f64() { format!("Rp{v:.0}") } else { "Tidak tersedia".into() };
                let comm = p["commission_rate"].as_str().map(|c| format!("{c}%")).or_else(|| p["commission_rate"].as_f64().map(|v| format!("{v}%"))).unwrap_or_else(|| "Tidak tersedia".into());
                let st = p["approval_status"].as_str().unwrap_or("discovered");
                let (st_cls, _) = status_badge(st);
                let src = p["data_source_type"].as_str().unwrap_or("manual_input");
                let src_label = match src {
                    "tiktok_shop_api" | "official_api" => "API Resmi",
                    "ai_analysis" => "Analisis AI",
                    _ => "Input Manual",
                };
                let score_badge = p["quality_score"].as_str().or_else(|| p["quality_score"].as_f64().map(|_| ""))
                    .and_then(|_| p["quality_score"].as_str().map(str::to_string).or_else(|| p["quality_score"].as_f64().map(|v| format!("{v:.0}"))))
                    .map(|q| format!("<span class=\"badge ok\">Skor Kurasi AI: {q}/100</span>"))
                    .unwrap_or_default();
                let analysis_box = if p["analysis_result"].is_object() {
                    let a = &p["analysis_result"];
                    let missing = a["informasi_belum_tersedia"].as_array().map(|arr| {
                        arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", ")
                    }).unwrap_or_else(|| "-".into());
                    format!(
                        "<div class=\"banner info\"><strong>Analisis AI ({})</strong> · Rekomendasi: <strong>{}</strong><br>\
                         <span class=\"muted\">Relevansi: {} | Sudut Edukasi: {} | Ide Demo: {} | Belum tersedia: {}</span></div>",
                        esc(p["analysis_score_breakdown"]["provider_used"].as_str().unwrap_or("AI")),
                        esc(a["rekomendasi_kelayakan"].as_str().unwrap_or("-")),
                        esc(a["relevansi_niche"].as_str().unwrap_or("-")),
                        esc(a["sudut_edukasi"].as_str().unwrap_or("-")),
                        esc(a["ide_demonstrasi"].as_str().unwrap_or("-")),
                        esc(&missing),
                    )
                } else { String::new() };

                let st_opts = ["discovered", "analyzed", "pending_approval", "approved", "rejected", "archived"]
                    .iter()
                    .map(|opt| format!("<option value=\"{opt}\"{}>{opt}</option>", if *opt == st { " selected" } else { "" }))
                    .collect::<String>();

                format!(
                    "<div class=\"panel stack\">\
                      <div class=\"row-between\">\
                        <div>\
                          <div class=\"row-wrap\"><strong>{name}</strong> <span class=\"badge indigo\">{cat}{sub}</span> <span class=\"badge\">{src_label}</span> <span class=\"badge {st_cls}\">{st}</span> {score_badge}</div>\
                          <div class=\"hint\">Brand: <strong>{brand}</strong> · Seller: <strong>{seller}</strong> · Harga: <strong>{price_str}</strong> · Komisi: <strong>{comm}</strong></div>\
                        </div>\
                        <div class=\"row-wrap\">\
                          <a href=\"/content/research?product_id={pid}\" class=\"btn-secondary btn-sm\">Riset Konten →</a>\
                          <form method=\"post\" action=\"/affiliate/{pid}/analyze\" class=\"row-wrap\">\
                            <select name=\"provider\" style=\"width:auto;padding:5px 8px\"><option value=\"\">Default AI</option><option value=\"openrouter\">OpenRouter</option><option value=\"google_gemini\">Gemini</option></select>\
                            <button type=\"submit\" class=\"btn-secondary btn-sm\">Analisis AI</button>\
                          </form>\
                        </div>\
                      </div>\
                      {analysis_box}\
                      <form method=\"post\" action=\"/affiliate/{pid}/status\" class=\"row-wrap\" style=\"border-top:1px solid var(--line);padding-top:10px\">\
                        <select name=\"status\" style=\"width:auto\">{st_opts}</select>\
                        <input name=\"notes\" value=\"{}\" placeholder=\"Catatan persetujuan / alasan keputusan...\" style=\"flex:1;min-width:180px\">\
                        <button type=\"submit\" class=\"btn-sm\">Simpan Status</button>\
                      </form>\
                    </div>",
                    esc(p["approval_notes"].as_str().unwrap_or("")),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let body = format!(
        "<div class=\"panel stack\">\
          <div class=\"row-between\">\
            <div><h2>Sumber Data Produk — API Resmi &amp; Input Manual</h2><div class=\"hint\">Membedakan tegas data API Resmi vs Input Manual vs Analisis AI tanpa scraping/dummy.</div></div>\
            <div class=\"row-wrap\">\
              <span class=\"badge {}\">{}</span>\
              <button type=\"button\" onclick=\"document.getElementById('manual-prod-form').classList.toggle('hidden')\">+ Tambah Produk Manual</button>\
            </div>\
          </div>\
          {}\
          <form method=\"post\" action=\"/affiliate/search\" class=\"row-wrap\">\
            <input name=\"keyword\" required placeholder=\"Kata kunci produk lintas kategori (TWS, sunscreen, rak dapur, jaket)...\" style=\"flex:1;min-width:220px\">\
            <select name=\"category\" style=\"width:auto\"><option value=\"\">Semua Kategori TikTok Shop</option>{root_cat_names}</select>\
            <button type=\"submit\" class=\"btn-secondary\">Cari via API Resmi</button>\
          </form>\
        </div>\
        <form id=\"manual-prod-form\" method=\"post\" action=\"/affiliate/products\" class=\"panel stack-form hidden\" style=\"border-color:var(--indigo-500)\">\
          <div class=\"row-between\"><h2>Input Manual Produk Affiliate (Semua Kategori)</h2><span class=\"badge indigo\">Sumber: Input Manual</span></div>\
          <div class=\"grid-3\">\
            <div><label>Nama Produk *</label><input name=\"name\" required placeholder=\"Earbuds TWS Bluetooth 5.3\"></div>\
            <div><label>Brand</label><input name=\"brand\" placeholder=\"SoundCore\"></div>\
            <div><label>Seller / Toko</label><input name=\"seller_name\" placeholder=\"Nama toko TikTok Shop\"></div>\
          </div>\
          <div class=\"grid-3\">\
            <div><label>Kategori Produk</label><select name=\"product_category_id\">{root_cats}</select></div>\
            <div><label>Subkategori</label><input name=\"subcategory\" placeholder=\"Audio & TWS\"></div>\
            <div><label>Target Audiens</label><input name=\"target_audience\" placeholder=\"Pekerja remote, mahasiswa\"></div>\
          </div>\
          <div class=\"grid-4\">\
            <div><label>Harga (Rp)</label><input name=\"price\" type=\"number\" step=\"100\"></div>\
            <div><label>Komisi (%)</label><input name=\"commission_rate\" type=\"number\" step=\"0.1\"></div>\
            <div><label>Status Verifikasi</label><select name=\"verification_status\"><option value=\"unverified\">Belum Diverifikasi</option><option value=\"partially_verified\">Sebagian</option><option value=\"verified\">Terverifikasi</option></select></div>\
            <div><label>Kelayakan Affiliate</label><select name=\"affiliate_eligibility_status\"><option value=\"unverified\">Belum Dicek</option><option value=\"eligible\">Eligible</option><option value=\"not_eligible\">Non-Affiliate</option></select></div>\
          </div>\
          <div class=\"grid-2\">\
            <div><label>Deskripsi Produk</label><textarea name=\"description\" rows=\"2\"></textarea></div>\
            <div><label>Catatan Riset</label><textarea name=\"research_notes\" rows=\"2\"></textarea></div>\
          </div>\
          <div class=\"grid-2\">\
            <div><label>Fitur Utama (1 baris per fitur)</label><textarea name=\"features_text\" rows=\"2\"></textarea></div>\
            <div><label>Spesifikasi (Key: Value per baris)</label><textarea name=\"specifications_text\" rows=\"2\"></textarea></div>\
          </div>\
          <div class=\"grid-2\">\
            <div><label>URL Produk</label><input name=\"product_url\" type=\"url\" placeholder=\"https://shop.tiktok.com/...\"></div>\
            <div><label>URL Gambar Produk</label><input name=\"image_url\" type=\"url\" placeholder=\"https://...\"></div>\
          </div>\
          <div class=\"row-wrap\"><button type=\"submit\">Simpan Produk Manual</button><button type=\"button\" class=\"btn-secondary\" onclick=\"document.getElementById('manual-prod-form').classList.add('hidden')\">Batal</button></div>\
        </form>\
        <div class=\"row-between\">\
          <div class=\"row-wrap\">{status_pills}</div>\
          <form method=\"get\" action=\"/affiliate\" class=\"row-wrap\">\
            <select name=\"category_id\" onchange=\"this.form.submit()\" style=\"width:auto\"><option value=\"\">Filter Kategori: Semua</option>{root_cats}</select>\
          </form>\
        </div>\
        <div class=\"stack\">{cards}</div>",
        if api_configured { "ok" } else { "warn" },
        if api_configured { "TikTok Shop API Terkonfigurasi" } else { "Menunggu Akses TikTok Shop Affiliate API" },
        if api_configured { String::new() } else { "<div class=\"banner warn\">Pencarian live memerlukan persetujuan TikTok Shop Partner Center. Gunakan <strong>+ Tambah Produk Manual</strong> sementara ini.</div>".to_string() },
    );
    layout_with_query("Riset Produk Affiliate", "affiliate", &body, query)
}

pub fn page_affiliate_approved(products: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = products
        .iter()
        .map(|p| {
            let pid = p["id"].as_i64().unwrap_or(0);
            let score = p["quality_score"].as_str().map(str::to_string)
                .or_else(|| p["quality_score"].as_f64().map(|v| format!("{v:.0}")))
                .map(|q| format!("{q}/100"))
                .unwrap_or_else(|| "Belum dianalisis".into());
            format!(
                "<tr><td><strong>{}</strong></td><td><span class=\"badge indigo\">{}</span></td><td>{}</td><td>{}</td><td>{}</td><td style=\"white-space:nowrap\"><a href=\"/content/research?product_id={pid}\" class=\"btn-secondary btn-sm\">Riset</a> <a href=\"/content/scripts?product_id={pid}\" class=\"btn-primary btn-sm\">Buat Skrip →</a></td></tr>",
                esc(p["name"].as_str().unwrap_or("-")),
                esc(p["category"].as_str().unwrap_or("-")),
                score,
                esc(p["approved_at"].as_str().unwrap_or("Disetujui manual")),
                esc(p["approval_notes"].as_str().unwrap_or("—")),
            )
        })
        .collect();
    let body = if products.is_empty() {
        "<div class=\"empty\"><strong>Belum Ada Produk Disetujui.</strong><br>Setujui produk di menu <a href=\"/affiliate\">Riset Produk</a> terlebih dahulu.</div>".to_string()
    } else {
        format!("<div class=\"table-wrap\"><table><tr><th>Produk</th><th>Kategori</th><th>Skor Kurasi</th><th>Disetujui</th><th>Catatan</th><th>Aksi</th></tr>{rows}</table></div>")
    };
    layout_with_query("Produk Disetujui", "approved", &body, query)
}

pub fn page_settings_ai(ai: &Value, query: Option<&str>) -> Html<String> {
    let default_prov = ai["default_provider"].as_str().unwrap_or("openrouter");
    let fallback_on = ai["fallback_enabled"].as_bool().unwrap_or(false);
    let active_tab = ai["active_tab"].as_str().unwrap_or("openrouter");
    let or = &ai["openrouter"];
    let gem = &ai["google_gemini"];
    let (or_cls, _) = status_badge(or["connection_status"].as_str().unwrap_or("not_configured"));
    let (gem_cls, _) = status_badge(gem["connection_status"].as_str().unwrap_or("not_configured"));
    let gem_hist = gem["test_history"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(5)
                .map(|h| format!("<div class=\"subcard\" style=\"padding:8px 10px\"><div class=\"row-between\"><span class=\"badge\">{}</span><span class=\"hint\" style=\"margin:0\">{}</span></div><div class=\"muted\" style=\"margin-top:3px\">{}</div></div>", esc(h["status"].as_str().unwrap_or("-")), esc(h["tested_at_wib"].as_str().unwrap_or("")), esc(h["message"].as_str().unwrap_or(""))))
                .collect::<String>()
        })
        .unwrap_or_else(|| "<div class=\"muted\">Belum ada riwayat pengujian koneksi Google Gemini.</div>".into());

    let body = format!(
        "<div class=\"panel\">\
          <form method=\"post\" action=\"/settings/ai/routing\" class=\"row-between\">\
            <div class=\"row-wrap\">\
              <div><label>Default AI Provider</label><select name=\"default_provider\" style=\"width:auto\"><option value=\"openrouter\"{}>OpenRouter</option><option value=\"google_gemini\"{}>Google Gemini</option></select></div>\
              <label style=\"display:flex;align-items:center;gap:8px;margin-top:16px\"><input type=\"checkbox\" name=\"fallback_enabled\" value=\"1\"{}> <span><strong>Fallback Otomatis (1 Hop)</strong> — jika provider utama gagal, coba provider cadangan</span></label>\
            </div>\
            <button type=\"submit\">Simpan Routing AI</button>\
          </form>\
        </div>\
        <div class=\"tabs\">\
          <button type=\"button\" class=\"tab-btn {}\" id=\"tab-btn-or\" onclick=\"switchAiTab('openrouter')\">1. OpenRouter <span class=\"badge {or_cls}\">{}</span></button>\
          <button type=\"button\" class=\"tab-btn {}\" id=\"tab-btn-gem\" onclick=\"switchAiTab('google_gemini')\">2. Google Gemini <span class=\"badge {gem_cls}\">{}</span></button>\
        </div>\
        <div id=\"panel-openrouter\" class=\"split-12 {}\">\
          <div class=\"panel stack\">\
            <h2>Konfigurasi OpenRouter</h2>\
            <form method=\"post\" action=\"/settings/openrouter\" class=\"stack-form\">\
              <div><label>OpenRouter API Key (AES-256-GCM)</label><input type=\"password\" name=\"api_key\" placeholder=\"Tersimpan: {}\"></div>\
              <div><label>Base URL</label><input name=\"base_url\" value=\"{}\" required></div>\
              <div><label>Timeout (detik)</label><input type=\"number\" name=\"timeout\" value=\"{}\" min=\"5\" max=\"120\"></div>\
              <div class=\"row-wrap\"><button type=\"submit\">Simpan OpenRouter</button><button type=\"button\" class=\"btn-secondary\" onclick=\"testAi('openrouter')\">Test Connection</button></div>\
            </form>\
            <form method=\"post\" action=\"/settings/ai/delete-key\"><input type=\"hidden\" name=\"provider\" value=\"openrouter\"><button type=\"submit\" class=\"btn-danger btn-sm\">Hapus API Key OpenRouter</button></form>\
            <div id=\"feedback-openrouter\" class=\"hint\"></div>\
            <div class=\"subcard hint\">Model Default: <code>{}</code><br>Model Cadangan: <code>{}</code></div>\
          </div>\
          <div class=\"panel stack\">\
            <div class=\"row-between\"><h2>Daftar Model Resmi OpenRouter</h2><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"loadModels('openrouter')\">Refresh Models</button></div>\
            <div class=\"row-wrap\"><input id=\"search-openrouter\" placeholder=\"Cari model OpenRouter...\" style=\"flex:1\" oninput=\"loadModels('openrouter')\"><select id=\"tier-openrouter\" style=\"width:auto\" onchange=\"loadModels('openrouter')\"><option value=\"all\">Semua Model</option><option value=\"free\">Gratis (:free)</option><option value=\"paid\">Berbayar</option></select></div>\
            <div id=\"models-openrouter\" class=\"muted\">Klik <strong>Refresh Models</strong> untuk memuat katalog resmi OpenRouter.</div>\
          </div>\
        </div>\
        <div id=\"panel-google_gemini\" class=\"split-12 {}\">\
          <div class=\"stack\">\
            <div class=\"panel stack\">\
              <h2>Konfigurasi Google Gemini Developer API</h2>\
              <div class=\"banner info\">Gunakan API Key resmi dari <a href=\"https://aistudio.google.com/apikey\" target=\"_blank\" rel=\"noopener noreferrer\">Google AI Studio</a>. Tersimpan terenkripsi AES-256-GCM.</div>\
              <form method=\"post\" action=\"/settings/gemini\" class=\"stack-form\">\
                <div><label>Gemini API Key (Terenkripsi)</label><input type=\"password\" name=\"api_key\" placeholder=\"Tersimpan: {}\"></div>\
                <div><label>Base URL Resmi</label><input name=\"base_url\" value=\"{}\" required></div>\
                <div class=\"grid-4\">\
                  <div><label>Temp</label><input type=\"number\" step=\"0.1\" min=\"0\" max=\"2\" name=\"temperature\" value=\"{}\"></div>\
                  <div><label>Max Tokens</label><input type=\"number\" min=\"128\" max=\"65536\" name=\"max_output_tokens\" value=\"{}\"></div>\
                  <div><label>Timeout</label><input type=\"number\" min=\"5\" max=\"120\" name=\"timeout\" value=\"{}\"></div>\
                  <div><label>Max Retry</label><input type=\"number\" min=\"0\" max=\"2\" name=\"max_retries\" value=\"{}\"></div>\
                </div>\
                <div class=\"row-wrap\"><button type=\"submit\">Simpan Pengaturan</button><button type=\"button\" class=\"btn-secondary\" onclick=\"testAi('google_gemini')\">Test Connection</button></div>\
              </form>\
              <form method=\"post\" action=\"/settings/ai/delete-key\"><input type=\"hidden\" name=\"provider\" value=\"google_gemini\"><button type=\"submit\" class=\"btn-danger btn-sm\">Remove API Key</button></form>\
              <div id=\"feedback-google_gemini\" class=\"hint\"></div>\
              <div class=\"subcard hint\">Model Default Gemini: <code>{}</code></div>\
            </div>\
            <div class=\"panel stack\"><h3>Riwayat Pengujian Koneksi Gemini</h3><div class=\"stack\">{gem_hist}</div></div>\
          </div>\
          <div class=\"panel stack\">\
            <div class=\"row-between\"><h2>Daftar Model Resmi Google Gemini</h2><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"loadModels('google_gemini')\">Refresh Models</button></div>\
            <div class=\"row-wrap\"><input id=\"search-google_gemini\" placeholder=\"Cari model Gemini...\" style=\"flex:1\" oninput=\"loadModels('google_gemini')\"><label style=\"display:flex;align-items:center;gap:6px;margin:0\"><input type=\"checkbox\" id=\"gen-only\" checked onchange=\"loadModels('google_gemini')\"> Hanya generateContent</label></div>\
            <div id=\"models-google_gemini\" class=\"muted\">Klik <strong>Refresh Models</strong> untuk memuat daftar model Google Gemini Developer API.</div>\
          </div>\
        </div>\
        <script>\
        function switchAiTab(t){{\
          document.getElementById('panel-openrouter').classList.toggle('hidden',t!=='openrouter');\
          document.getElementById('panel-google_gemini').classList.toggle('hidden',t!=='google_gemini');\
          document.getElementById('tab-btn-or').classList.toggle('active',t==='openrouter');\
          document.getElementById('tab-btn-gem').classList.toggle('active',t==='google_gemini');\
        }}\
        async function testAi(p){{\
          const fb=document.getElementById('feedback-'+p);fb.textContent='Menguji koneksi...';\
          const fd=new URLSearchParams({{provider:p}});\
          const r=await fetch('/settings/ai/test',{{method:'POST',headers:{{'Accept':'application/json'}},body:fd}});\
          const d=await r.json();fb.textContent=(d.ok?'OK: ':'Gagal: ')+(d.message||'selesai');\
          if(d.ok) loadModels(p);\
        }}\
        async function loadModels(p){{\
          const box=document.getElementById('models-'+p);box.textContent='Memuat model...';\
          const q=encodeURIComponent(document.getElementById('search-'+p).value||'');\
          const tier=p==='openrouter'?'&tier='+(document.getElementById('tier-openrouter').value||'all'):'&only_generate_content='+(document.getElementById('gen-only').checked?'1':'0');\
          const r=await fetch('/settings/ai/models?provider='+p+'&search='+q+tier);\
          const d=await r.json();\
          if(!d.ok){{box.innerHTML='<div class=\"banner warn\">'+(d.message||'Gagal memuat')+'</div>';return;}}\
          box.innerHTML='<div style=\"max-height:420px;overflow-y:auto\">'+(d.models||[]).map(m=>`\
            <div class=\"row-between\" style=\"padding:9px 4px;border-bottom:1px solid var(--line)\">\
              <div><code>${{m.id}}</code> <span class=\"badge\">${{m.is_free?'Gratis':(m.supports_text_generation?'generateContent':'Model')}}</span><div class=\"hint\">${{m.name||''}}</div></div>\
              <div class=\"row-wrap\">\
                <form method=\"post\" action=\"/settings/ai/select-model\" style=\"display:inline\"><input type=\"hidden\" name=\"provider\" value=\"${{p}}\"><input type=\"hidden\" name=\"model_id\" value=\"${{m.id}}\"><input type=\"hidden\" name=\"role_type\" value=\"default\"><button type=\"submit\" class=\"btn-sm\">Default</button></form>\
                <form method=\"post\" action=\"/settings/ai/select-model\" style=\"display:inline\"><input type=\"hidden\" name=\"provider\" value=\"${{p}}\"><input type=\"hidden\" name=\"model_id\" value=\"${{m.id}}\"><input type=\"hidden\" name=\"role_type\" value=\"fallback\"><button type=\"submit\" class=\"btn-secondary btn-sm\">Fallback</button></form>\
              </div>\
            </div>`).join('')+'</div>';\
        }}\
        </script>",
        if default_prov == "openrouter" { " selected" } else { "" },
        if default_prov == "google_gemini" { " selected" } else { "" },
        if fallback_on { " checked" } else { "" },
        if active_tab == "openrouter" { "active" } else { "" },
        esc(or["connection_status"].as_str().unwrap_or("not_configured")),
        if active_tab == "google_gemini" { "active" } else { "" },
        esc(gem["connection_status"].as_str().unwrap_or("not_configured")),
        if active_tab == "openrouter" { "" } else { "hidden" },
        esc(or["masked_key"].as_str().unwrap_or("-")),
        esc(or["base_url"].as_str().unwrap_or("https://openrouter.ai/api/v1")),
        or["timeout"].as_i64().unwrap_or(30),
        esc(or["default_model"].as_str().unwrap_or("Belum dipilih")),
        esc(or["fallback_model"].as_str().unwrap_or("Belum dipilih")),
        if active_tab == "google_gemini" { "" } else { "hidden" },
        esc(gem["masked_key"].as_str().unwrap_or("-")),
        esc(gem["base_url"].as_str().unwrap_or("https://generativelanguage.googleapis.com/v1beta")),
        gem["temperature"].as_f64().unwrap_or(0.7),
        gem["max_output_tokens"].as_i64().unwrap_or(2048),
        gem["timeout"].as_i64().unwrap_or(30),
        gem["max_retries"].as_i64().unwrap_or(1),
        esc(gem["default_model"].as_str().unwrap_or("Belum dipilih")),
    );
    layout_with_query("Pengaturan AI Provider", "settings-ai", &body, query)
}

pub fn page_settings_tts(tts: &Value, active_tab: &str, query: Option<&str>) -> Html<String> {
    let def = tts["default_provider"].as_str().unwrap_or("google_gemini_tts");
    let gem = &tts["gemini"];
    let gc = &tts["google_cloud"];
    let (gem_cls, _) = status_badge(gem["profile"]["connection_status"].as_str().unwrap_or("not_configured"));
    let (gc_cls, _) = status_badge(gc["profile"]["connection_status"].as_str().unwrap_or("not_configured"));

    let gem_model = gem["model"].as_str().unwrap_or("gemini-2.5-flash-preview-tts");
    let gem_voice = gem["voice"].as_str().unwrap_or("Kore");
    let gem_pace = gem["pace_preset"].as_str().unwrap_or("normal");
    let gem_style = gem["style_instruction"].as_str().unwrap_or("");

    let model_opts: String = crate::modules::tts::SUPPORTED_TTS_MODELS
        .iter()
        .map(|(id, name, _)| format!("<option value=\"{id}\"{}>{name} ({id})</option>", if *id == gem_model { " selected" } else { "" }))
        .collect();
    let voice_opts: String = crate::modules::tts::OFFICIAL_PREBUILT_VOICES
        .iter()
        .map(|(v, trait_lbl, _)| format!("<option value=\"{v}\"{}>{v} — {trait_lbl}</option>", if *v == gem_voice { " selected" } else { "" }))
        .collect();
    let voice_guide: String = crate::modules::tts::OFFICIAL_PREBUILT_VOICES
        .iter()
        .map(|(v, tr, rec)| format!("<tr><td><strong>{v}</strong></td><td>{tr}</td><td class=\"muted\">{rec}</td></tr>"))
        .collect();

    let body = format!(
        "<div class=\"panel\">\
          <form method=\"post\" action=\"/settings/tts/provider\" class=\"row-between\">\
            <div><label>Provider TTS Utama (Default)</label><select name=\"default_tts_provider\" style=\"width:auto\"><option value=\"google_gemini_tts\"{}>Google Gemini TTS (Shared Gemini Key)</option><option value=\"google_cloud_tts\"{}>Google Cloud Text-to-Speech</option></select></div>\
            <button type=\"submit\">Simpan Provider Utama</button>\
          </form>\
        </div>\
        <div class=\"tabs\">\
          <button type=\"button\" class=\"tab-btn {}\" id=\"tts-btn-gem\" onclick=\"switchTtsTab('google_gemini_tts')\">1. Google Gemini TTS <span class=\"badge {gem_cls}\">{}</span></button>\
          <button type=\"button\" class=\"tab-btn {}\" id=\"tts-btn-gc\" onclick=\"switchTtsTab('google_cloud_tts')\">2. Google Cloud TTS <span class=\"badge {gc_cls}\">{}</span></button>\
        </div>\
        <div id=\"tts-panel-google_gemini_tts\" class=\"split-12 {}\">\
          <div class=\"panel stack\">\
            <h2>Google Gemini TTS (Bahasa Indonesia id-ID)</h2>\
            <div class=\"banner info\">Berbagi API Key Google Gemini terenkripsi dari menu AI Provider tanpa perlu Google Cloud Billing. Output PCM 24 kHz dikonversi otomatis via FFmpeg ke WAV master &amp; MP3 preview.</div>\
            <div class=\"subcard row-between\"><span>Status Gemini API Key: <strong>{}</strong></span><a href=\"/settings/ai-providers?tab=google_gemini\">Kelola di AI Provider →</a></div>\
            <form method=\"post\" action=\"/settings/tts/gemini\" class=\"stack-form\">\
              <div class=\"grid-2\">\
                <div><label>Model Gemini TTS Resmi</label><select name=\"model_id\" id=\"gem-model\">{model_opts}</select></div>\
                <div><label>Voice Prebuilt Resmi</label><select name=\"voice_id\" id=\"gem-voice\">{voice_opts}</select></div>\
              </div>\
              <div><label>Tempo Bicara</label><select name=\"pace_preset\" id=\"gem-pace\"><option value=\"slow\"{}>Pelan &amp; Tenang</option><option value=\"normal\"{}>Normal / Sedang</option><option value=\"fast\"{}>Cepat &amp; Dinamis</option></select></div>\
              <div><label>Instruksi Gaya Bicara / Tone</label><textarea name=\"style_instruction\" id=\"gem-style\" rows=\"2\">{}</textarea></div>\
              <div class=\"row-wrap\"><button type=\"submit\">Simpan Pengaturan Gemini TTS</button><button type=\"button\" class=\"btn-secondary\" onclick=\"testGeminiTts()\">Test Connection</button></div>\
            </form>\
            <div id=\"gem-tts-fb\" class=\"hint\"></div>\
          </div>\
          <div class=\"stack\">\
            <div class=\"panel stack\">\
              <h2>Preview Suara — Gemini TTS</h2>\
              <textarea id=\"gem-preview-text\" rows=\"3\">Halo, selamat datang di AVIA Studio. Hari ini kita bahas ulasan produk affiliate secara jujur.</textarea>\
              <button type=\"button\" onclick=\"previewGeminiTts()\">Generate Preview Voice</button>\
              <div id=\"gem-preview-out\" class=\"muted\"></div>\
            </div>\
            <div class=\"panel stack\"><h3>Panduan 30 Karakter Voice Resmi</h3><div class=\"table-wrap\" style=\"max-height:240px;overflow-y:auto\"><table>{voice_guide}</table></div></div>\
          </div>\
        </div>\
        <div id=\"tts-panel-google_cloud_tts\" class=\"split-12 {}\">\
          <div class=\"panel stack\">\
            <h2>Google Cloud Text-to-Speech (id-ID)</h2>\
            <form method=\"post\" action=\"/settings/tts/google-cloud\" class=\"stack-form\">\
              <div><label>Google Cloud TTS API Key</label><input type=\"password\" name=\"api_key\" placeholder=\"Tersimpan: {}\"></div>\
              <label style=\"display:flex;align-items:center;gap:6px\"><input type=\"checkbox\" name=\"clear_credential\" value=\"1\"> Hapus kredensial tersimpan</label>\
              <div class=\"grid-2\">\
                <div><label>Bahasa</label><select name=\"language_code\"><option value=\"id-ID\" selected>Bahasa Indonesia (id-ID)</option></select></div>\
                <div><label>Voice ID</label><div class=\"row-wrap\"><input name=\"voice_id\" id=\"gc-voice\" value=\"{}\" style=\"flex:1\"><button type=\"button\" class=\"btn-secondary btn-sm\" onclick=\"loadGcVoices()\">Muat</button></div></div>\
              </div>\
              <div id=\"gc-voices-list\"></div>\
              <div class=\"grid-3\">\
                <div><label>Speaking Rate (<span id=\"lbl-rate\">{}</span>x)</label><input type=\"range\" step=\"0.05\" min=\"0.5\" max=\"2.0\" name=\"speaking_rate\" id=\"gc-rate\" value=\"{}\" oninput=\"document.getElementById('lbl-rate').textContent=this.value\"></div>\
                <div><label>Pitch (<span id=\"lbl-pitch\">{}</span>)</label><input type=\"range\" step=\"0.5\" min=\"-10\" max=\"10\" name=\"pitch\" id=\"gc-pitch\" value=\"{}\" oninput=\"document.getElementById('lbl-pitch').textContent=this.value\"></div>\
                <div><label>Volume (<span id=\"lbl-gain\">{}</span> dB)</label><input type=\"range\" step=\"1\" min=\"-12\" max=\"12\" name=\"volume_gain_db\" id=\"gc-gain\" value=\"{}\" oninput=\"document.getElementById('lbl-gain').textContent=this.value\"></div>\
              </div>\
              <div class=\"row-wrap\"><button type=\"submit\">Simpan Google Cloud TTS</button><button type=\"button\" class=\"btn-secondary\" onclick=\"testGcTts()\">Test Connection</button></div>\
            </form>\
            <div id=\"gc-tts-fb\" class=\"hint\"></div>\
          </div>\
          <div class=\"panel stack\">\
            <h2>Preview Suara — Google Cloud TTS</h2>\
            <textarea id=\"gc-preview-text\" rows=\"3\">Halo, ini uji suara Google Cloud TTS Bahasa Indonesia di AVIA Studio.</textarea>\
            <button type=\"button\" class=\"btn-secondary\" onclick=\"previewGcTts()\">Putar Preview Audio</button>\
            <div id=\"gc-preview-out\" class=\"muted\"></div>\
          </div>\
        </div>\
        <script>\
        function switchTtsTab(t){{\
          document.getElementById('tts-panel-google_gemini_tts').classList.toggle('hidden',t!=='google_gemini_tts');\
          document.getElementById('tts-panel-google_cloud_tts').classList.toggle('hidden',t!=='google_cloud_tts');\
          document.getElementById('tts-btn-gem').classList.toggle('active',t==='google_gemini_tts');\
          document.getElementById('tts-btn-gc').classList.toggle('active',t==='google_cloud_tts');\
        }}\
        async function testGeminiTts(){{\
          const fb=document.getElementById('gem-tts-fb');fb.textContent='Menguji...';\
          const r=await fetch('/settings/tts/gemini/test',{{method:'POST'}});const d=await r.json();\
          fb.textContent=(d.ok?'OK: ':'Gagal: ')+(d.message||'selesai');\
        }}\
        async function previewGeminiTts(){{\
          const out=document.getElementById('gem-preview-out');out.textContent='Membuat & mengonversi audio...';\
          const fd=new URLSearchParams({{provider:'google_gemini_tts',text:document.getElementById('gem-preview-text').value,voice:document.getElementById('gem-voice').value,model:document.getElementById('gem-model').value,pace:document.getElementById('gem-pace').value,style:document.getElementById('gem-style').value}});\
          const r=await fetch('/settings/tts/preview',{{method:'POST',body:fd}});const d=await r.json();\
          if(!d.ok){{out.innerHTML='<div class=\"banner err\">'+(d.message||'Gagal')+'</div>';return;}}\
          out.innerHTML='<audio controls src=\"data:'+(d.mime_type||'audio/mpeg')+';base64,'+d.audio_base64+'\" style=\"width:100%\"></audio><div class=\"hint\">Durasi: '+(d.duration_seconds||0)+'s · <a href=\"/settings/tts/audio\">Unduh MP3</a></div>';\
        }}\
        async function testGcTts(){{\
          const fb=document.getElementById('gc-tts-fb');fb.textContent='Menguji...';\
          const r=await fetch('/settings/tts/google-cloud/test',{{method:'POST'}});const d=await r.json();\
          fb.textContent=(d.ok?'OK: ':'Gagal: ')+(d.message||'selesai');if(d.ok) loadGcVoices();\
        }}\
        async function loadGcVoices(){{\
          const r=await fetch('/settings/tts/voices?provider=google_cloud_tts');const d=await r.json();\
          const box=document.getElementById('gc-voices-list');\
          if(!d.ok){{box.innerHTML='<div class=\"hint\">'+(d.message||'Gagal memuat voices')+'</div>';return;}}\
          box.innerHTML='<select onchange=\"document.getElementById(\\'gc-voice\\').value=this.value\"><option value=\"\">-- Pilih voice ('+(d.voices||[]).length+') --</option>'+(d.voices||[]).map(v=>`<option value=\"${{v.name}}\">${{v.name}} (${{v.gender}})</option>`).join('')+'</select>';\
        }}\
        async function previewGcTts(){{\
          const out=document.getElementById('gc-preview-out');out.textContent='Menghasilkan audio...';\
          const fd=new URLSearchParams({{provider:'google_cloud_tts',text:document.getElementById('gc-preview-text').value,voice:document.getElementById('gc-voice').value}});\
          const r=await fetch('/settings/tts/preview',{{method:'POST',body:fd}});const d=await r.json();\
          if(!d.ok){{out.innerHTML='<div class=\"banner err\">'+(d.message||'Gagal')+'</div>';return;}}\
          out.innerHTML='<audio controls src=\"data:audio/mpeg;base64,'+d.audio_base64+'\" style=\"width:100%\"></audio>';\
        }}\
        </script>",
        if def == "google_gemini_tts" { " selected" } else { "" },
        if def == "google_cloud_tts" { " selected" } else { "" },
        if active_tab == "google_gemini_tts" { "active" } else { "" },
        esc(gem["profile"]["connection_status"].as_str().unwrap_or("not_configured")),
        if active_tab == "google_cloud_tts" { "active" } else { "" },
        esc(gc["profile"]["connection_status"].as_str().unwrap_or("not_configured")),
        if active_tab == "google_gemini_tts" { "" } else { "hidden" },
        if gem["has_key"].as_bool().unwrap_or(false) {
            format!("Tersimpan ({})", esc(gem["masked_key"].as_str().unwrap_or("ok")))
        } else {
            "Belum dikonfigurasi".into()
        },
        esc(gem_style),
        if gem_pace == "slow" { " selected" } else { "" },
        if gem_pace == "normal" { " selected" } else { "" },
        if gem_pace == "fast" { " selected" } else { "" },
        if active_tab == "google_cloud_tts" { "" } else { "hidden" },
        esc(gc["masked_key"].as_str().unwrap_or("Belum ada")),
        esc(gc["voice"].as_str().unwrap_or("")),
        gc["speaking_rate"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["speaking_rate"].as_f64()).unwrap_or(1.0),
        gc["speaking_rate"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["speaking_rate"].as_f64()).unwrap_or(1.0),
        gc["pitch"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["pitch"].as_f64()).unwrap_or(0.0),
        gc["pitch"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["pitch"].as_f64()).unwrap_or(0.0),
        gc["volume_gain_db"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["volume_gain_db"].as_f64()).unwrap_or(0.0),
        gc["volume_gain_db"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| gc["volume_gain_db"].as_f64()).unwrap_or(0.0),
    );
    layout_with_query("Pengaturan Text-to-Speech", "settings-tts", &body, query)
}

pub fn page_settings_general(info: &Value, query: Option<&str>) -> Html<String> {
    let brand = info["brand_name"].as_str().unwrap_or("AVIA Affiliate Studio");
    let handle = info["tiktok_handle"].as_str().unwrap_or("@avia.studio");
    let mode = info["operational_mode"].as_str().unwrap_or("semi_automatic");
    let daily = info["daily_target"].as_i64().unwrap_or(1);
    let tz = info["timezone"].as_str().unwrap_or("Asia/Jakarta");
    let hb = info["heartbeat"].as_str().unwrap_or("Belum ada catatan");
    let body = format!(
        "<div class=\"split-12\">\
          <div class=\"panel stack\">\
            <h2>Identitas &amp; Mode Operasional</h2>\
            <form method=\"post\" action=\"/settings/general\" class=\"stack-form\">\
              <div><label>Nama Brand</label><input name=\"brand_name\" value=\"{}\" required></div>\
              <div><label>Target Akun TikTok</label><input value=\"{}\" disabled></div>\
              <div class=\"grid-2\">\
                <div><label>Mode Operasional</label><select name=\"operational_mode\"><option value=\"semi_automatic\"{}>Semi-Automatic (Rekomendasi)</option><option value=\"manual\"{}>Manual</option></select></div>\
                <div><label>Target Video/Hari</label><input type=\"number\" name=\"daily_target\" min=\"1\" max=\"3\" value=\"{daily}\"></div>\
              </div>\
              <input type=\"hidden\" name=\"timezone\" value=\"{}\">\
              <button type=\"submit\">Simpan Pengaturan Umum</button>\
            </form>\
          </div>\
          <div class=\"panel stack\">\
            <h2>Status Queue &amp; Scheduler</h2>\
            <div class=\"table-wrap\">\
            <table>\
              <tr><td>Runtime Async</td><td><code>Tokio + PostgreSQL</code></td></tr>\
              <tr><td>Render Jobs Aktif/Antre</td><td><strong>{}</strong></td></tr>\
              <tr><td>Render Jobs Gagal</td><td><strong>{}</strong></td></tr>\
              <tr><td>Zona Waktu</td><td><code>{}</code></td></tr>\
              <tr><td>Heartbeat Terakhir</td><td>{}</td></tr>\
            </table>\
            </div>\
            <form method=\"post\" action=\"/settings/general/health-check\"><button type=\"submit\" class=\"btn-secondary\">Jalankan Health Check Sekarang</button></form>\
          </div>\
        </div>",
        esc(brand),
        esc(handle),
        if mode == "semi_automatic" { " selected" } else { "" },
        if mode == "manual" { " selected" } else { "" },
        esc(tz),
        info["active_jobs"].as_i64().unwrap_or(0),
        info["failed_jobs"].as_i64().unwrap_or(0),
        esc(tz),
        esc(hb),
    );
    layout_with_query("Pengaturan Umum & Queue", "settings-general", &body, query)
}

pub fn page_analytics(summary: &Value, activities: &[Value], query: Option<&str>) -> Html<String> {
    let get = |k: &str| summary[k].as_i64().unwrap_or(0);
    let rows: String = activities
        .iter()
        .map(|a| {
            let level = a["level"].as_str().unwrap_or("info");
            let (badge, _) = status_badge(level);
            format!(
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td><span class=\"badge {badge}\">{level}</span></td><td>{}</td><td>{}</td></tr>",
                esc(a["module"].as_str().unwrap_or("-")),
                esc(a["action"].as_str().unwrap_or("-")),
                esc(a["description"].as_str().unwrap_or("")),
                esc(a["created_at"].as_str().unwrap_or("")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"grid-4\">\
         <div class=\"card kpi-card\"><div class=\"label\">Postingan Terbit</div><div class=\"value\">{}</div></div>\
         <div class=\"card kpi-card\"><div class=\"label\">Video Selesai</div><div class=\"value\">{}</div></div>\
         <div class=\"card kpi-card\"><div class=\"label\">Konten Disetujui</div><div class=\"value\">{}</div></div>\
         <div class=\"card kpi-card\"><div class=\"label\">Produk Terverifikasi</div><div class=\"value\">{}</div></div>\
         </div>\
         <div class=\"banner info\">{}</div>\
         <div class=\"table-wrap\"><table><tr><th>Module</th><th>Action</th><th>Level</th><th>Description</th><th>Created</th></tr>{rows}</table></div>",
        get("published_posts"),
        get("completed_videos"),
        get("approved_contents"),
        get("verified_products"),
        esc(summary["note"].as_str().unwrap_or("")),
    );
    layout_with_query("Analitik Sistem", "analytics", &body, query)
}

pub fn page_ideas(ideas: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = ideas
        .iter()
        .map(|i| {
            let iid = i["id"].as_i64().unwrap_or(0);
            format!(
                "<tr><td>#{iid}</td><td><strong>{}</strong></td><td><span class=\"badge indigo\">{}</span></td><td>{}</td><td>{}</td><td><span class=\"badge\">{}</span></td><td>{}</td><td><a href=\"/content/scripts?idea_id={iid}\" class=\"btn-secondary btn-sm\">Buat Skrip →</a></td></tr>",
                esc(i["title"].as_str().unwrap_or("-")),
                esc(i["category"].as_str().unwrap_or("-")),
                esc(i["content_format"].as_str().unwrap_or("-")),
                esc(i["marketing_angle"].as_str().unwrap_or("-")),
                esc(i["experience_mode"].as_str().unwrap_or("-")),
                esc(i["status"].as_str().unwrap_or("-")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"panel stack\">\
          <h2>Tambah Ide Konten Manual</h2>\
          <form method=\"post\" action=\"/ideas\" class=\"stack-form\">\
            <div class=\"grid-2\">\
              <div><label>Judul</label><input name=\"title\" required placeholder=\"3 Hal Sebelum Beli TWS ANC\"></div>\
              <div><label>Kategori</label><input name=\"category\" required placeholder=\"Beauty & Skincare\"></div>\
              <div><label>Format Konten</label><input name=\"content_format\" required value=\"product_review\"></div>\
              <div><label>Marketing Angle</label><input name=\"marketing_angle\" value=\"problem_solving\"></div>\
              <div><label>Experience Mode</label><select name=\"experience_mode\"><option value=\"research_based\">research_based</option><option value=\"first_hand\">first_hand</option></select></div>\
              <div><label>Target Audiens</label><input name=\"target_audience\" value=\"Audiens TikTok Indonesia\"></div>\
            </div>\
            <div><button type=\"submit\">Tambah Ide</button></div>\
          </form>\
        </div>\
        <div class=\"table-wrap\"><table><tr><th>ID</th><th>Judul</th><th>Kategori</th><th>Format</th><th>Angle</th><th>Mode</th><th>Status</th><th>Aksi</th></tr>{rows}</table></div>"
    );
    layout_with_query("Bank Ide Konten", "ideas", &body, query)
}

pub fn page_agents(agents: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = agents
        .iter()
        .map(|a| {
            let enabled = a["is_enabled"].as_bool().unwrap_or(false);
            format!(
                "<tr><td>#{}</td><td><strong>{}</strong><div class=\"hint\">{}</div></td><td><code>{}</code></td><td>{}</td><td><span class=\"badge {}\">{}</span></td><td><span class=\"badge\">{}</span></td></tr>",
                a["id"].as_i64().unwrap_or(0),
                esc(a["name"].as_str().unwrap_or("-")),
                esc(a["slug"].as_str().unwrap_or("")),
                esc(a["module"].as_str().unwrap_or("-")),
                esc(a["role_description"].as_str().unwrap_or("")),
                if enabled { "ok" } else { "warn" },
                if enabled { "aktif" } else { "nonaktif" },
                esc(a["status"].as_str().unwrap_or("-")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"panel stack\"><h2>Tambah Konfigurasi AI Agent</h2>\
        <form method=\"post\" action=\"/agents\" class=\"stack-form\">\
          <div class=\"grid-4\">\
            <div><label>Nama Agent</label><input name=\"name\" required placeholder=\"Affiliate Research Agent\"></div>\
            <div><label>Slug</label><input name=\"slug\" required placeholder=\"research-agent\"></div>\
            <div><label>Module</label><input name=\"module\" required placeholder=\"content\"></div>\
            <div><label>Status</label><select name=\"status\"><option value=\"active\">active</option><option value=\"inactive\">inactive</option></select></div>\
          </div>\
          <div><label>Deskripsi Peran</label><input name=\"role_description\"></div>\
          <div><label>System Prompt</label><textarea name=\"system_prompt\" rows=\"3\"></textarea></div>\
          <div class=\"row-wrap\"><select name=\"is_enabled\" style=\"width:auto\"><option value=\"true\">Aktif</option><option value=\"false\">Nonaktif</option></select><button type=\"submit\">Tambah Agent</button></div>\
        </form></div>\
        <div class=\"table-wrap\"><table><tr><th>ID</th><th>Nama</th><th>Module</th><th>Peran</th><th>Aktif</th><th>Status</th></tr>{rows}</table></div>"
    );
    layout_with_query("Registri AI Agent", "agents", &body, query)
}

pub fn page_strategy(pillars: &[Value], query: Option<&str>) -> Html<String> {
    let cards: String = pillars
        .iter()
        .map(|p| {
            let active = p["is_active"].as_bool().unwrap_or(false);
            format!(
                "<div class=\"panel stack\">\
                 <div class=\"row-between\"><strong>{}</strong><span class=\"badge {}\">{}%</span></div>\
                 <div class=\"muted\">{}</div>\
                 <div class=\"hint\">{}</div>\
                 </div>",
                esc(p["name"].as_str().unwrap_or("-")),
                if active { "ok" } else { "" },
                p["target_ratio_percent"].as_i64().unwrap_or(0),
                esc(p["goal"].as_str().unwrap_or("")),
                esc(p["description"].as_str().unwrap_or("")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"panel stack\"><h2>Tambah Pilar Konten</h2>\
        <form method=\"post\" action=\"/strategy\" class=\"stack-form\">\
          <div class=\"grid-4\">\
            <div><label>Nama Pilar</label><input name=\"name\" required placeholder=\"Edukasi Produk\"></div>\
            <div><label>Slug</label><input name=\"slug\" required placeholder=\"edukasi-produk\"></div>\
            <div><label>Target Rasio (%)</label><input name=\"target_ratio_percent\" type=\"number\" min=\"0\" max=\"100\" value=\"20\" required></div>\
            <div><label>Status</label><select name=\"is_active\"><option value=\"true\">Aktif</option><option value=\"false\">Nonaktif</option></select></div>\
          </div>\
          <div class=\"grid-2\">\
            <div><label>Goal</label><input name=\"goal\"></div>\
            <div><label>Deskripsi</label><input name=\"description\"></div>\
          </div>\
          <div><button type=\"submit\">Tambah Pilar</button></div>\
        </form></div>\
        <div class=\"grid-3\">{}</div>",
        if cards.is_empty() { "<div class=\"empty\">Belum ada pilar konten.</div>".to_string() } else { cards }
    );
    layout_with_query("Strategi & Pilar Konten", "strategy", &body, query)
}

pub fn page_publishing(schedules: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = schedules
        .iter()
        .map(|s| {
            let st = s["status"].as_str().unwrap_or("-");
            let (badge, _) = status_badge(st);
            format!(
                "<tr><td>#{}</td><td>#{}</td><td>{}</td><td>{}</td><td><span class=\"badge {badge}\">{st}</span></td><td>{}</td></tr>",
                s["id"].as_i64().unwrap_or(0),
                s["video_project_id"].as_i64().unwrap_or(0),
                esc(s["platform"].as_str().unwrap_or("-")),
                esc(s["scheduled_for"].as_str().unwrap_or("-")),
                esc(s["error_message"].as_str().unwrap_or("")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"panel stack\">\
          <div class=\"row-between\"><h2>Jadwal Publikasi Video</h2><form method=\"post\" action=\"/publishing/run-due\"><button type=\"submit\" class=\"btn-secondary\">Proses Jadwal Jatuh Tempo</button></form></div>\
          <form method=\"post\" action=\"/schedules\" class=\"row-wrap\">\
            <input name=\"video_project_id\" type=\"number\" required placeholder=\"Video Project ID\" style=\"width:150px\">\
            <input name=\"scheduled_for\" required placeholder=\"2026-04-05T09:00:00+07:00\" style=\"flex:1;min-width:220px\">\
            <select name=\"platform\" style=\"width:auto\"><option>tiktok</option></select>\
            <button type=\"submit\">Jadwalkan</button>\
          </form>\
        </div>\
        <div class=\"table-wrap\"><table><tr><th>ID</th><th>Project</th><th>Platform</th><th>Jadwal</th><th>Status</th><th>Catatan</th></tr>{rows}</table></div>"
    );
    layout_with_query("Jadwal Publikasi", "publishing", &body, query)
}

pub fn page_activity_logs(logs: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = logs
        .iter()
        .map(|l| {
            let level = l["level"].as_str().unwrap_or("info");
            let (badge, _) = status_badge(level);
            format!(
                "<tr><td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td><span class=\"badge {badge}\">{level}</span></td><td>{}</td></tr>",
                esc(l["created_at"].as_str().unwrap_or("")),
                esc(l["module"].as_str().unwrap_or("-")),
                esc(l["action"].as_str().unwrap_or("-")),
                esc(l["description"].as_str().unwrap_or("")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"table-wrap\"><table><tr><th>Waktu (WIB)</th><th>Modul</th><th>Aksi</th><th>Level</th><th>Deskripsi</th></tr>{rows}</table></div>"
    );
    layout_with_query("Log Aktivitas", "activity-logs", &body, query)
}

pub fn page_campaigns(campaigns: &[Value], query: Option<&str>) -> Html<String> {
    let rows: String = campaigns
        .iter()
        .map(|c| {
            format!(
                "<tr><td>#{} <strong>{}</strong></td><td><code>{}</code></td><td>{}</td><td><span class=\"badge ok\">{}</span></td><td>{}</td><td>{}</td></tr>",
                c["id"].as_i64().unwrap_or(0),
                esc(c["name"].as_str().unwrap_or("-")),
                esc(c["slug"].as_str().unwrap_or("-")),
                esc(c["objective"].as_str().unwrap_or("-")),
                esc(c["status"].as_str().unwrap_or("-")),
                esc(c["start_date"].as_str().unwrap_or("-")),
                esc(c["end_date"].as_str().unwrap_or("-")),
            )
        })
        .collect();
    let body = format!(
        "<div class=\"panel stack\"><h2>Buat Campaign Produksi</h2>\
        <form method=\"post\" action=\"/campaigns\" class=\"stack-form\">\
          <div class=\"grid-2\">\
            <div><label>Nama Campaign</label><input name=\"name\" required placeholder=\"Ramadan Gadget Deals\"></div>\
            <div><label>Objective</label><input name=\"objective\" placeholder=\"Edukasi & konversi affiliate\"></div>\
          </div>\
          <div class=\"grid-3\">\
            <div><label>Mulai</label><input name=\"start_date\" type=\"date\" required></div>\
            <div><label>Selesai (opsional)</label><input name=\"end_date\" type=\"date\"></div>\
            <div><label>Target Video/Hari</label><input name=\"target_videos_per_day\" type=\"number\" min=\"1\" value=\"1\"></div>\
          </div>\
          <div><button type=\"submit\">Buat Campaign</button></div>\
        </form></div>\
        <div class=\"table-wrap\"><table><tr><th>Nama</th><th>Slug</th><th>Objective</th><th>Status</th><th>Mulai</th><th>Selesai</th></tr>{rows}</table></div>"
    );
    layout_with_query("Campaign", "campaigns", &body, query)
}
