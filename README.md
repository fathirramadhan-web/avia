<p align="center">
  <img src="docs/brand/avia-icon.png" alt="AVIA Studio Icon" width="112" height="112" />
</p>

# AVIA — Affiliate Video Intelligence & Automation Studio

**AVIA** adalah aplikasi web internal ber-arsitektur **Rust (Axum 0.8 + SQLx + PostgreSQL)** dan **Remotion v4** untuk meriset produk affiliate lintas **15 kategori universal TikTok Shop Indonesia**, menghasilkan ide & naskah **14 format / 10 marketing angle** menggunakan **OpenRouter / Google Gemini** dengan guardrail anti-halusinasi, memproduksi voiceover Bahasa Indonesia (**Gemini TTS / Google Cloud TTS** + FFmpeg), mengelola aset visual berizin, serta merender video pendek vertikal **9:16 (1080×1920, 30 fps)** lengkap dengan approval workflow manusia, jadwal publikasi idempoten, dan audit log ter-redaksi.

---

## Sorotan Desain & Fitur

- **Identitas & UI Studio Modern Dark (Obsidian + Indigo–Emerald):** Antarmuka gelap kontras tinggi (`#0B0F17` / `#111827`), aksen Indigo–Emerald (`#6366F1` / `#10B981`), ikon merek AVIA khusus (`docs/brand/avia-icon.svg` & `avia-icon.png`), navigasi 4 seksi terstruktur, serta format waktu konsisten **WIB (`Asia/Jakarta`)**.
- **TikTok Login Kit OAuth v2 + PKCE:** Koneksi akun resmi berbasis OAuth v2 (`AES-256-GCM` token terenkripsi, proteksi CSRF `state`, status `connected` / `token_expired` / `revoked`) dan pemisahan jujur antara **TikTok Display API** vs **TikTok Shop Affiliate Partner API** tanpa angka metrik palsu.
- **15 Kategori Universal & Kurasi Ketat:** Taksonomi lengkap (*Electronics & Gadgets*, *Fashion & Apparel*, *Beauty & Skincare*, hingga *General / Custom*) lengkap dengan preset tema visual Remotion, skor kelayakan (`quality_score`), serta catatan kurasi manual.
- **AI Content Research Engine (15-Point Analysis):** Analisis 15 dimensi (target audiens, pain points, hook terbaik, objection handling, bukti klaim jujur, risiko overclaim) lengkap dengan input link produk, informasi komisi, dan pengalaman pemakaian (*Research-based* vs *Hands-on*).
- **AI Script Generator & Voiceover Studio:** Mendukung 14 format konten (*Product Review, Problem-Solution, Before-After, Unboxing, Comparison, Tutorial, Myth-Busting, Daily Vlog, Educational Explainer, Objection Handling, Pain-Point Story, Product Demo, Routine Showcase, Checklist*) dan *section-by-section rewrite* serta kontrol slider suara (`Speaking Rate`, `Pitch`, `Volume Gain dB`) + 30 pilihan suara Gemini TTS.
- **Visual Asset Manager & Modular 9:16 Video Editor:** Filter 4 dimensi (`type`, `category_id`, `product_id`, `campaign_id`), relink aset, 10 template universal Remotion (`UniversalAffiliate9x16`, `GadgetSpecReview`, `ApparelLookbook`, `BeautyIngredientGuide`, `UnboxingSplitScreen`, `PriceValueComparison`, `EducationalExplainer`, `ProblemSolutionStoryboard`, `BeforeAfterShowcase`, `LifestyleDailyVlog`), serta switcher pratinjau adegan `S1/S2/S3` dan indikator `timing_source` subtitle.
- **Operational Guardrails & Asynchronous Queue:** Human-in-the-loop Content Library & Approval gate sebelum publikasi, Campaign planner, Strategy pillars, Agent registry, Publishing schedules berbasis idempotency key, dan Activity logs ter-redaksi.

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

## Arsitektur Sistem

```
rust-backend/ (Axum 0.8 + SQLx + PostgreSQL)
  ├── src/main.rs             # Server HTTP (127.0.0.1:8000), recover stale jobs, scheduler 60s
  ├── src/routes.rs           # Router halaman Studio SSR, API JSON, OAuth callbacks & asset serving
  ├── src/frontend.rs         # Shell Studio Dark, aset ikon SVG/PNG, dashboard, affiliate, settings, modul
  ├── src/frontend_studio.rs  # UI Content Library, AI Research, Script & TTS, Visual Assets, Editor, Video
  ├── src/modules/            # dashboard, tiktok, product_catalog, ai_core, tts, content_research/studio/video
  └── migrations/             # Skema penuh 22 tabel PostgreSQL (+ JSONB & AES-256-GCM secrets)

remotion/ (Remotion v4 · 1080×1920 @ 30fps)
  ├── src/Root.tsx            # Registrasi 10 komposisi universal TikTok Affiliate 9:16
  └── src/templates/          # Template modular (Universal, Gadget, Apparel, Beauty, Unboxing, dll.)
```

---

## Cara Menjalankan Lokal

### Prasyarat
- **Rust** (`cargo`, `rustc` — di Windows dengan target `x86_64-pc-windows-gnu` pastikan MSYS2/MinGW-w64 `bin` tersedia di `PATH`)
- **PostgreSQL 17/18**
- **Node.js 20+** & **FFmpeg / FFprobe**

### Langkah Setup
1. Salin konfigurasi environment:
   ```bash
   cp .env.example rust-backend/.env
   ```
   Isi `DATABASE_URL` (PostgreSQL), `APP_KEY` (`base64:` 32-byte key untuk AES-256-GCM), serta `SEED_OWNER_EMAIL` / `SEED_OWNER_PASSWORD` (atau `AVIA_DEMO_ADMIN=1` khusus lokal).
2. Jalankan migrasi & seeder kategori/provider awal:
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin seed
   ```
3. Pasang dependensi Remotion (hanya untuk render MP4):
   ```bash
   cd remotion && npm install && npx tsc --noEmit && cd ..
   ```
4. Jalankan server AVIA:
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin avia-rs
   ```
   Akses `http://127.0.0.1:8000/login`.

---

## Verifikasi Build & Pengujian

```bash
cargo test --manifest-path rust-backend/Cargo.toml
npx --prefix remotion tsc --noEmit
```

Dokumentasi detail tambahan:
- [docs/port-rust.md](docs/port-rust.md) — Catatan arsitektur & hasil verifikasi Rust + Remotion
- [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) — Rincian 22 tabel PostgreSQL
- [TIKTOK_OAUTH_SETUP.md](TIKTOK_OAUTH_SETUP.md) & [TIKTOK_DEVELOPER_SETUP.md](TIKTOK_DEVELOPER_SETUP.md) — Panduan OAuth v2 & PKCE resmi
- [AFFILIATE_API_ACCESS_REQUIREMENTS.md](AFFILIATE_API_ACCESS_REQUIREMENTS.md) — Persyaratan TikTok Shop Partner Center
