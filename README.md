<p align="center">
  <img src="docs/brand/avia-icon.png" alt="AVIA Studio Icon" width="112" height="112" />
</p>

# AVIA — Affiliate Video Intelligence & Automation Studio

**AVIA** adalah platform studio internal berbasis **Rust (Axum 0.8 + SQLx + PostgreSQL)** dan **Remotion v4** untuk mengotomasi alur produksi konten **TikTok Affiliate** secara end-to-end — mulai dari koneksi akun resmi TikTok, kurasi produk lintas **15 kategori universal**, riset konten **15 poin berbasis AI**, penulisan naskah **14 format / 10 marketing angle**, sintesis voiceover Bahasa Indonesia, penyuntingan adegan vertikal **9:16 (1080×1920, 30 fps)**, hingga gerbang persetujuan manusia (*human-in-the-loop*) dan penjadwalan publikasi idempoten.

---

## Prinsip Inti & Filosofi Sistem

1. **Universal Cross-Category (15 Kategori TikTok Shop):** Tidak terkunci pada satu niche — mencakup *Electronics & Gadgets*, *Fashion & Apparel*, *Beauty & Skincare*, *Health & Personal Care*, *Home & Living*, *Kitchen & Household*, *Automotive*, *Sports & Outdoor*, *Baby & Kids*, *Pet Supplies*, *Food & Beverage*, *Books & Education*, *Toys & Hobbies*, *Plants & Gardening*, hingga *General / Custom*, masing-masing dengan preset tema visual Remotion.
2. **Honesty & Anti-Hallucination Guardrails:** Membedakan tegas pengalaman **`hands_on`** (*sudah coba langsung*) vs **`research_based`** (*berbasis riset spesifikasi/ulasan*), melarang klaim medis/berlebihan (*overclaim*), serta wajib menyertakan disclosure affiliate.
3. **Zero Fake Metrics:** Token OAuth TikTok **Display API** (`user.info.basic`, `profile`, `stats`) tidak pernah disalahartikan sebagai akses katalog/komisi **TikTok Shop Partner Center**. Jika kredensial atau metrik eksternal belum tersedia, aplikasi menampilkan status jujur tanpa angka fiktif.
4. **Human-in-the-Loop Approval:** AI membantu riset dan draf produksi, tetapi setiap konten wajib melewati status peninjauan (`pending_approval` → `approved` / `rejected`) sebelum dapat dijadwalkan untuk publikasi.

---

## Arsitektur Sistem

AVIA dibangun sebagai **binary backend Rust tunggal (`avia-rs`)** yang menyajikan halaman web SSR (*Server-Side Rendered HTML* dalam tema **Studio Modern Dark/Obsidian + Indigo–Emerald**), REST JSON API, worker latar belakang asinkron (`tokio::spawn`), serta integrasi CLI ke **Remotion v4** dan **FFmpeg**.

```
┌───────────────────────────────────────────────────────────────────────────┐
│                         Browser (AVIA Studio UI)                          │
│  Sidebar 4-Seksi · SSR HTML/JS Modular · Studio Dark · Remotion Preview   │
└──────────────────────────────┬──────────────────────────────┬─────────────┘
                               │ HTTP Form / Cookie Session   │ JSON Polling
                               ▼                              ▼
┌───────────────────────────────────────────────────────────────────────────┐
│                    Rust Backend — Axum 0.8 + Tokio                        │
│  ┌──────────────┐  ┌─────────────────────────┐  ┌──────────────────────┐  │
│  │ auth.rs      │  │ routes.rs               │  │ frontend.rs          │  │
│  │ security.rs  │  │ (SSR Pages + /api/*)    │  │ frontend_studio.rs   │  │
│  │ crypto.rs    │  └───────────┬─────────────┘  └──────────────────────┘  │
│  └──────────────┘              ▼                                          │
│  ┌─────────────────────────────────────────────────────────────────────┐  │
│  │ Domain Modules (rust-backend/src/modules/)                          │  │
│  │ • dashboard.rs          (metrik, kesiapan, kategori)                │  │
│  │ • tiktok.rs             (OAuth v2 PKCE, state CSRF, user info/sync) │  │
│  │ • product_catalog.rs    (kurasi, 15 kategori, preset tema)          │  │
│  │ • ai_core.rs            (OpenRouter & Gemini multi-provider routing)│  │
│  │ • integrations.rs       (15-pt research, ideas, strategy, schedules)│  │
│  │ • content_generation.rs (14 format, 10 angle, 6 gaya, regen bagian) │  │
│  │ • tts.rs                (Gemini TTS & Google Cloud TTS + FFmpeg)    │  │
│  │ • content_studio.rs     (asset manager, library, approval, scenes)  │  │
│  │ • video.rs              (SRT subtitles, Remotion CLI render runner) │  │
│  │ • activity_logs.rs      (audit trail ter-redaksi)                   │  │
│  └────────────┬───────────────────────────────────────┬────────────────┘  │
└───────────────┼───────────────────────────────────────┼───────────────────┘
                │ SQLx PgPool                           │ Process Spawn / HTTP
                ▼                                       ▼
┌─────────────────────────────────┐     ┌───────────────────────────────────┐
│   PostgreSQL 17/18 (22 Tabel)   │     │ External Services & Media Workers │
│ • JSONB metadata & props        │     │ • OpenRouter API & Google Gemini  │
│ • AES-256-GCM encrypted tokens  │     │ • Gemini TTS & Google Cloud TTS   │
│ • Idempotency keys (render/pub) │     │ • TikTok OAuth v2 & Shop Partner  │
└─────────────────────────────────┘     │ • Remotion v4 (1080×1920 @ 30fps) │
                                        │ • FFmpeg / FFprobe (audio/thumbs) │
                                        └───────────────────────────────────┘
```

### Struktur Direktori Utama

| Path | Peran |
|---|---|
| [`rust-backend/src/main.rs`](rust-backend/src/main.rs) | Entrypoint server Axum (`127.0.0.1:8000`), pemulihan render job macet (`recover_stale_render_jobs`), dan scheduler latar belakang 60 detik (`spawn_scheduler`). |
| [`rust-backend/src/routes.rs`](rust-backend/src/routes.rs) | Router penuh halaman SSR studio, endpoint aksi form, callback OAuth TikTok, streaming/ekspor video, dan JSON `/api/*`. |
| [`rust-backend/src/frontend.rs`](rust-backend/src/frontend.rs) | Shell UI **Studio Dark**, stylesheet `/app.css`, ikon AVIA `/favicon.svg` & `/icon.png`, serta halaman Dashboard, TikTok, Affiliate, Settings, Strategy, Agents, Campaigns, Ideas, Publishing, Analytics, Activity Logs. |
| [`rust-backend/src/frontend_studio.rs`](rust-backend/src/frontend_studio.rs) | Antarmuka Content Library & Approval drawer, AI Content Research 15-poin, AI Script & Voiceover Studio, Visual Asset Manager, Modular Video Editor (`S1/S2/S3`), dan Video Pipeline monitor. |
| [`rust-backend/src/crypto.rs`](rust-backend/src/crypto.rs) | Enkripsi **AES-256-GCM** untuk API key/token OAuth & fungsi redaksi rahasia sebelum masuk ke log. |
| [`rust-backend/migrations/`](rust-backend/migrations/20261124000001_full_schema.sql) | Skema lengkap **22 tabel PostgreSQL** lengkap dengan indeks dan kolom JSONB. |
| [`rust-backend/src/bin/seed.rs`](rust-backend/src/bin/seed.rs) | Seeder awal akun owner, provider AI/TTS default, dan 15 kategori induk + seluruh subkategorinya. |
| [`remotion/src/Root.tsx`](remotion/src/Root.tsx) | Registrasi **10 komposisi video vertikal 9:16 (`1080×1920`, `30 fps`)** dengan `calculateDynamicMetadata`. |

---

## Alur Kerja End-to-End (7 Tahap Produksi)

```
[1] Setup & OAuth ──▶ [2] Kurasi Produk ──▶ [3] AI Research 15-Poin ──▶ [4] Script & TTS
                                                                                │
[7] Jadwal & Audit ◀── [6] Human Approval ◀── [5] Editor & Render Remotion ◀────┘
```

### Tahap 1 — Autentikasi, Provider AI & Koneksi TikTok
- Login di `/login` menggunakan password ter-hash **bcrypt** dan cookie sesi `HttpOnly`.
- Konfigurasi API key **OpenRouter** atau **Google Gemini** di `/settings/ai-providers` (tersimpan terenkripsi AES-256-GCM), lalu pilih model **Default** dan **Fallback**.
- Konfigurasi **Gemini TTS** / **Google Cloud TTS** di `/settings/tts` dan uji pratinjau audio Bahasa Indonesia (`id-ID`).
- Hubungkan akun TikTok melalui `/tiktok` via alur **OAuth 2.0 + PKCE (`S256`)**, dan pantau keterpisahan status **TikTok Shop Affiliate** di `/affiliate/readiness`.

### Tahap 2 — Riset & Kurasi Produk Affiliate (`/affiliate` → `/affiliate/approved`)
- Tambahkan produk secara manual lintas **15 kategori universal** (atau sinkronkan via TikTok Shop Partner API jika kredensial tersedia).
- Evaluasi skor kurasi (`quality_score`) dan catatan kelayakan, lalu ubah status produk ke **`approved`** sebelum masuk ke alur produksi konten.

### Tahap 3 — AI Content Research 15 Poin & Bank Ide (`/content/research`, `/ideas`)
- Input produk disetujui, tautan produk, info komisi, catatan manual, serta mode pengalaman (`research_based` vs `hands_on`).
- Engine menghasilkan analisis **15 dimensi** (audiens inti, pain points, hook potensial, sudut pembeda, penanganan keberatan/objection, bukti klaim jujur, risiko overclaim/kebijakan, skenario visual, CTA, dan ringkasan ide konten) yang bisa langsung disimpan ke Bank Ide (`/ideas`).

### Tahap 4 — AI Script Generator & Indonesian Voiceover (`/content/scripts`)
- Susun naskah berdasarkan **14 format konten**:
  `product_review`, `product_introduction`, `unboxing`, `problem_solution`, `product_comparison`, `top_recommendations`, `educational_content`, `product_showcase`, `features_benefits`, `deal_highlights`, `buying_guide`, `storytelling`, `faq`, `tutorial`
- Kombinasikan dengan **10 marketing angle** (`problem_solving`, `feature_focused`, `price_value`, `comparison`, `convenience`, `educational`, `curiosity`, `gift_recommendation`, `lifestyle`, `practical_demonstration`), **6 gaya narasi** (`edukatif`, `santai`, `storytelling`, `review_produk`, `persuasif`, `fun_facts`), serta durasi **15s / 30s / 45s / 60s / 90s**.
- Regenerasi bagian spesifik (`hook`, `opening`, `main_narration`, `supporting_explanation`, `closing`, `cta`) atau *rewrite* teks secara instan, lalu sintesis voiceover Bahasa Indonesia dengan pengatur kecepatan (*speaking rate*), *pitch*, dan *volume gain (dB)*.

### Tahap 5 — Visual Asset Manager & Video Editor 9:16 (`/content/assets`, `/content/:id/editor`, `/video`)
- Unggah/kelola aset media berizin (`media_assets`) dengan filter 4 dimensi (`type`, `category_id`, `product_id`, `campaign_id`) dan penautan ulang ke produk/campaign.
- Atur susunan adegan modular **`video_scenes`** (`S1 / S2 / S3`), jenis transisi, teks subtitle + penanda **`timing_source`**, serta pilih salah satu dari **10 template Remotion v4** di `remotion/src/Root.tsx`:
  - `ProductShowcase` · `ProductFeatures` · `ProductComparison` · `TopRecommendations` · `ProblemSolution` · `ProductReview` · `EducationalExplainer` · `UnboxingStyle` · `DealHighlights` · `Storytelling`
- Jalankan antrean render di `/video` (`video_render_jobs` dengan `idempotency_key`) secara asinkron untuk menghasilkan MP4 `1080×1920`, thumbnail `.jpg`, dan file subtitle `.srt`.

### Tahap 6 — Human-in-the-Loop Content Library & Approval (`/content`)
- Tinjau seluruh konten beserta video MP4 hasil render pada panel **Review & Approval**, lengkapi caption/hashtag/disclosure, lalu setujui (`approved`) atau kembalikan untuk revisi (`rejected`).

### Tahap 7 — Penjadwalan Publikasi, Strategi & Audit (`/publishing`, `/strategy`, `/activity-logs`)
- Kelola pilar konten (`/strategy`), campaign target harian (`/campaigns`), dan registri AI Agent (`/agents`).
- Jadwalkan video yang telah disetujui di `/publishing` menggunakan zona waktu **WIB (`Asia/Jakarta`)** dan `idempotency_key`; scheduler di `main.rs` mengevaluasi jadwal jatuh tempo tiap 60 detik.
- Setiap aksi penting (auth, riset, AI calls, TTS, render, approval) terekam di `/activity-logs` dalam format WIB dengan token/rahasia ter-redaksi.

---

## Peta Route Aplikasi & API

| Grup | Route Utama | Fungsi |
|---|---|---|
| **Auth & Core** | `GET /health`, `GET/POST /login`, `POST /logout`, `GET /dashboard` | Kesehatan layanan, sesi owner, ringkasan produksi & kesiapan sistem |
| **TikTok** | `GET /tiktok`, `GET /tiktok/analytics`, `POST /dashboard/tiktok/connect`, `GET /dashboard/tiktok/callback`, `POST /tiktok/{id}/{refresh,sync,disconnect}` | Koneksi OAuth v2 PKCE, sinkronisasi profil Display API, manajemen token terenkripsi |
| **Affiliate** | `GET /affiliate/readiness`, `GET /affiliate`, `GET /affiliate/approved`, `POST /affiliate/products`, `POST /affiliate/search`, `POST /affiliate/{id}/{analyze,status}` | Status kelayakan TikTok Shop, kurasi produk lintas 15 kategori, ekspor ide |
| **Content Studio** | `GET /content`, `POST /content/generate`, `POST /content/{id}/{approval,metadata,regenerate,rewrite,script-update}`, `GET/POST /content/{id}/editor` | Content Library & Approval drawer, editor naskah, penyusunan scene & template Remotion |
| **Research & Assets** | `GET /content/research`, `POST /research/{generate,idea-save,idea-delete}`, `GET /content/scripts`, `GET /content/assets`, `POST /content/assets/{upload,update,delete}` | Riset AI 15 poin, TTS/script studio, manajemen & pratinjau aset media |
| **Video Pipeline** | `GET /video`, `POST /video/{project_id}/render-start`, `GET /video/{project_id}/{render-status,stream,export,thumbnail}`, `POST /video/{render-retry,render-cancel,regenerate-subtitles}` | Eksekusi render Remotion 9:16 asinkron, progres polling, pemutaran & unduhan MP4 |
| **Settings** | `GET /settings/ai-providers`, `POST /settings/ai/{routing,delete-key,test,select-model}`, `GET /settings/ai/models`, `GET /settings/tts`, `POST /settings/tts/{provider,gemini,google-cloud,preview}`, `GET/POST /settings/general` | Pengaturan provider OpenRouter/Gemini (Default & Fallback), TTS Indonesia, scheduler & health check |
| **Operasional & API** | `GET/POST /ideas`, `/campaigns`, `/agents`, `/strategy`, `GET /publishing`, `POST /schedules`, `/api/ai/*`, `/api/tts/synthesize`, `/api/scripts/generate`, `/api/video/render*`, `/api/dashboard/overview`, `/api/analytics/summary` | Modul operasional harian & endpoint JSON untuk automasi internal |

---

## Tangkapan Layar Seluruh Halaman & Fitur (24 Views)

### Autentikasi, Dashboard & TikTok
| Halaman | Preview | Halaman | Preview |
|---|---|---|---|
| **Login Studio** (`/login`) | ![Login](docs/screenshots/01-login.png) | **Dashboard Utama** (`/dashboard`) | ![Dashboard](docs/screenshots/02-dashboard.png) |
| **Akun TikTok OAuth** (`/tiktok`) | ![Akun TikTok](docs/screenshots/03-tiktok-account.png) | **Analytics TikTok** (`/tiktok/analytics`) | ![Analytics TikTok](docs/screenshots/04-tiktok-analytics.png) |

### Affiliate Catalog & Campaigns
| Halaman | Preview | Halaman | Preview |
|---|---|---|---|
| **Kesiapan Affiliate** (`/affiliate/readiness`) | ![Kesiapan Affiliate](docs/screenshots/05-affiliate-readiness.png) | **Riset Produk & Entri Manual** (`/affiliate`) | ![Riset Produk](docs/screenshots/06-affiliate-products.png) |
| **Produk Disetujui** (`/affiliate/approved`) | ![Produk Disetujui](docs/screenshots/07-affiliate-approved.png) | **Campaign Produksi** (`/campaigns`) | ![Campaign](docs/screenshots/20-campaigns.png) |

### Content & Video Studio (Remotion 9:16)
| Halaman | Preview | Halaman | Preview |
|---|---|---|---|
| **Content Library** (`/content`) | ![Content Library](docs/screenshots/08-content-library.png) | **Review & Approval Drawer** (`/content?inspect=...`) | ![Review & Approval](docs/screenshots/09-content-review-approval.png) |
| **AI Content Research 15-Point** (`/content/research`) | ![AI Research](docs/screenshots/10-ai-research.png) | **AI Script & Voiceover Studio** (`/content/scripts`) | ![AI Script & Voiceover](docs/screenshots/11-ai-script-voiceover.png) |
| **Visual Asset Manager** (`/content/assets`) | ![Visual Assets](docs/screenshots/12-visual-assets.png) | **Video Editor & Remotion 9:16** (`/content/:id/editor`) | ![Video Editor](docs/screenshots/13-video-editor-remotion.png) |
| **Video Render Pipeline** (`/video`) | ![Video Pipeline](docs/screenshots/14-video-pipeline.png) | **Jadwal Publikasi** (`/publishing`) | ![Publishing](docs/screenshots/22-publishing.png) |

### Operasional, AI Providers & Audit
| Halaman | Preview | Halaman | Preview |
|---|---|---|---|
| **Bank Ide Konten** (`/ideas`) | ![Bank Ide](docs/screenshots/21-ideas.png) | **Strategi & Pilar Konten** (`/strategy`) | ![Strategy](docs/screenshots/18-strategy.png) |
| **Registri AI Agent** (`/agents`) | ![Agents](docs/screenshots/19-agents.png) | **Analitik Sistem** (`/analytics`) | ![Analytics](docs/screenshots/23-analytics.png) |
| **AI Providers (OpenRouter & Gemini)** (`/settings/ai-providers`) | ![AI Providers](docs/screenshots/15-settings-ai-providers.png) | **Text-to-Speech Studio** (`/settings/tts`) | ![TTS](docs/screenshots/16-settings-tts.png) |
| **Pengaturan Umum & Queue** (`/settings/general`) | ![General](docs/screenshots/17-settings-general.png) | **Log Aktivitas & Audit** (`/activity-logs`) | ![Activity Logs](docs/screenshots/24-activity-logs.png) |

---

## Cara Menjalankan Lokal

### Prasyarat
- **Rust** (`cargo`, `rustc` — di Windows dengan target `x86_64-pc-windows-gnu`, pastikan `C:\msys64\mingw64\bin` berada di `PATH` untuk `dlltool.exe`)
- **PostgreSQL 17/18**
- **Node.js 20+** & **FFmpeg / FFprobe**

### Langkah Setup
1. Salin konfigurasi environment dari [`.env.example`](.env.example):
   ```bash
   cp .env.example rust-backend/.env
   ```
   Isi `DATABASE_URL` (PostgreSQL), `APP_KEY` (`base64:` sepanjang 32-byte untuk enkripsi AES-256-GCM), serta `SEED_OWNER_EMAIL` / `SEED_OWNER_PASSWORD`.
2. Jalankan migrasi skema 22 tabel & seeder awal (akun owner, provider default, 15 kategori & subkategori):
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin seed
   ```
3. Pasang dependensi Remotion (hanya wajib untuk merender video MP4 secara lokal):
   ```bash
   cd remotion && npm install && npx tsc --noEmit && cd ..
   ```
4. Jalankan server AVIA:
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin avia-rs
   ```
   Buka `http://127.0.0.1:8000/login` di browser.

---

## Verifikasi Build & Pengujian Otomatis

```bash
# Unit test backend Rust (19 test: crypto AES-256-GCM, CSRF & rate-limit, PKCE, TTS whitelist, prompt honesty, idempotency)
cargo test --manifest-path rust-backend/Cargo.toml

# Typecheck komposisi Remotion v4 (1080x1920 @ 30fps)
npx tsc -p remotion/tsconfig.json --noEmit
```

---

## Dokumentasi Lanjutan

- [`DATABASE_SCHEMA.md`](DATABASE_SCHEMA.md) — Spesifikasi lengkap 22 tabel PostgreSQL + JSONB
- [`docs/port-rust.md`](docs/port-rust.md) — Catatan teknis migrasi arsitektur ke Rust + Remotion v4
- [`TIKTOK_OAUTH_SETUP.md`](TIKTOK_OAUTH_SETUP.md) & [`TIKTOK_DEVELOPER_SETUP.md`](TIKTOK_DEVELOPER_SETUP.md) — Panduan registrasi TikTok Login Kit OAuth v2 & PKCE
- [`AFFILIATE_API_ACCESS_REQUIREMENTS.md`](AFFILIATE_API_ACCESS_REQUIREMENTS.md) — Pemisahan Display API dan TikTok Shop Affiliate Partner API
