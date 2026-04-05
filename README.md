<p align="center">
  <img src="docs/brand/avia-icon.png" alt="AVIA Studio Icon" width="112" height="112" />
</p>

# AVIA — Affiliate Video Intelligence & Automation Studio

**AVIA** is an internal **Rust (Axum 0.8 + SQLx + PostgreSQL)** and **Remotion v4** studio platform for automating end-to-end **TikTok Affiliate** content production — covering official TikTok account connection, cross-category product curation across **15 universal categories**, **15-point AI content research**, script generation across **14 content formats and 10 marketing angles**, Indonesian Text-to-Speech synthesis, modular vertical **9:16 (1080×1920, 30 fps)** video editing, human-in-the-loop approval, and idempotent publishing schedules.

---

## Core Principles & System Philosophy

1. **Universal Cross-Category (15 TikTok Shop Categories):** Not locked to a single niche — covers *Electronics & Gadgets*, *Fashion & Apparel*, *Beauty & Skincare*, *Health & Personal Care*, *Home & Living*, *Kitchen & Household*, *Automotive*, *Sports & Outdoor*, *Baby & Kids*, *Pet Supplies*, *Food & Beverage*, *Books & Education*, *Toys & Hobbies*, *Plants & Gardening*, and *General / Custom*, each paired with a visual Remotion theme preset.
2. **Honesty & Anti-Hallucination Guardrails:** Explicitly distinguishes **`hands_on`** (*first-hand testing*) from **`research_based`** (*spec & review analysis*), prohibits fabricated medical/exaggerated claims (*overclaim*), and attaches affiliate disclosure text.
3. **Zero Fake Metrics:** TikTok **Display API** OAuth scopes (`user.info.basic`, `profile`, `stats`) are never conflated with **TikTok Shop Partner Center** catalog or commission access. Whenever external credentials or metrics are absent, the UI reports their true integration state without placeholder numbers.
4. **Human-in-the-Loop Approval:** AI accelerates research and drafting, but every content item must pass manual review (`pending_approval` → `approved` / `rejected`) before it can be scheduled for publishing.

---

## System Architecture

AVIA runs as a **single Rust backend binary (`avia-rs`)** serving Server-Side Rendered (SSR) HTML in a **Studio Modern Dark/Obsidian + Indigo–Emerald** theme, JSON API endpoints, asynchronous `tokio::spawn` background tasks, and CLI workers for **Remotion v4** and **FFmpeg**.

```
┌───────────────────────────────────────────────────────────────────────────┐
│                         Browser (AVIA Studio UI)                          │
│  4-Section Sidebar · Modular SSR HTML/JS · Studio Dark · Remotion Preview │
└──────────────────────────────┬──────────────────────────────┬─────────────┘
                               │ HTTP Forms / Session Cookie  │ JSON Polling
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
│  │ • dashboard.rs          (KPI metrics, readiness, categories)        │  │
│  │ • tiktok.rs             (OAuth v2 PKCE, CSRF state, profile sync)   │  │
│  │ • product_catalog.rs    (curation, 15 categories, theme presets)    │  │
│  │ • ai_core.rs            (OpenRouter & Gemini multi-provider routing)│  │
│  │ • integrations.rs       (15-pt research, ideas, strategy, schedules)│  │
│  │ • content_generation.rs (14 formats, 10 angles, 6 styles, rewrites) │  │
│  │ • tts.rs                (Gemini TTS & Google Cloud TTS + FFmpeg)    │  │
│  │ • content_studio.rs     (asset manager, library, approval, scenes)  │  │
│  │ • video.rs              (SRT subtitles, Remotion CLI render runner) │  │
│  │ • activity_logs.rs      (secret-redacted audit trail)               │  │
│  └────────────┬───────────────────────────────────────┬────────────────┘  │
└───────────────┼───────────────────────────────────────┼───────────────────┘
                │ SQLx PgPool                           │ Process Spawn / HTTP
                ▼                                       ▼
┌─────────────────────────────────┐     ┌───────────────────────────────────┐
│   PostgreSQL 17/18 (22 Tables)  │     │ External Services & Media Workers │
│ • JSONB metadata & props        │     │ • OpenRouter API & Google Gemini  │
│ • AES-256-GCM encrypted secrets │     │ • Gemini TTS & Google Cloud TTS   │
│ • Idempotency keys (render/pub) │     │ • TikTok OAuth v2 & Shop Partner  │
└─────────────────────────────────┘     │ • Remotion v4 (1080×1920 @ 30fps) │
                                        │ • FFmpeg / FFprobe (audio/thumbs) │
                                        └───────────────────────────────────┘
```

### Core Directory Structure

| Path | Responsibility |
|---|---|
| [`rust-backend/src/main.rs`](rust-backend/src/main.rs) | Axum HTTP server entrypoint (`127.0.0.1:8000`), stale render recovery (`recover_stale_render_jobs`), and 60-second schedule worker (`spawn_scheduler`). |
| [`rust-backend/src/routes.rs`](rust-backend/src/routes.rs) | Full router for SSR Studio pages, form actions, TikTok OAuth callbacks, media streaming/export, and JSON `/api/*` endpoints. |
| [`rust-backend/src/frontend.rs`](rust-backend/src/frontend.rs) | **Studio Dark** UI shell, `/app.css` stylesheet, AVIA icon routes (`/favicon.svg`, `/icon.png`), and Dashboard, TikTok, Affiliate, Settings, Strategy, Agents, Campaigns, Ideas, Publishing, Analytics, and Activity Logs pages. |
| [`rust-backend/src/frontend_studio.rs`](rust-backend/src/frontend_studio.rs) | UI for Content Library & Approval drawer, 15-point AI Content Research, AI Script & Voiceover Studio, Visual Asset Manager, Modular Video Editor (`S1/S2/S3`), and Video Pipeline monitor. |
| [`rust-backend/src/crypto.rs`](rust-backend/src/crypto.rs) | **AES-256-GCM** encryption for API keys/OAuth tokens and secret redaction helpers prior to logging. |
| [`rust-backend/migrations/`](rust-backend/migrations/20261124000001_full_schema.sql) | Complete **22-table PostgreSQL** schema with indexes and `JSONB` columns. |
| [`rust-backend/src/bin/seed.rs`](rust-backend/src/bin/seed.rs) | Initial database seeder for the owner account, default AI providers, and 15 parent categories + subcategories. |
| [`remotion/src/Root.tsx`](remotion/src/Root.tsx) | Registers **10 vertical 9:16 video compositions (`1080×1920`, `30 fps`)** with `calculateDynamicMetadata`. |

---

## End-to-End Workflow (7 Production Stages)

```
[1] Setup & OAuth ──▶ [2] Product Curation ──▶ [3] 15-Pt AI Research ──▶ [4] Script & TTS
                                                                                │
[7] Schedule & Audit ◀── [6] Human Approval ◀── [5] Remotion Editor & Render ◀──┘
```

### Stage 1 — Authentication, AI Providers & TikTok Connection
- Sign in at `/login` using **bcrypt**-hashed credentials and an `HttpOnly` session cookie.
- Configure **OpenRouter** or **Google Gemini** API keys under `/settings/ai-providers` (encrypted at rest via AES-256-GCM) and assign **Default** and **Fallback** models.
- Configure **Gemini TTS** / **Google Cloud TTS** under `/settings/tts` and preview Indonesian (`id-ID`) speech synthesis.
- Connect a TikTok creator account via `/tiktok` using official **OAuth 2.0 + PKCE (`S256`)**, and verify separate **TikTok Shop Affiliate** readiness under `/affiliate/readiness`.

### Stage 2 — Affiliate Product Research & Curation (`/affiliate` → `/affiliate/approved`)
- Add products manually across the **15 universal categories** (or sync via TikTok Shop Partner API once credentials are configured).
- Score product quality (`quality_score`), record curation notes, and promote eligible items to **`approved`**.

### Stage 3 — 15-Point AI Content Research & Idea Bank (`/content/research`, `/ideas`)
- Provide an approved product, product URL, commission details, manual notes, and experience mode (`research_based` vs `hands_on`).
- Generates a **15-dimension research breakdown** (target audience, pain points, top hooks, differentiators, objection handling, honest proof points, overclaim/policy risks, visual scenarios, CTA, and structured content ideas) ready to save into the Idea Bank (`/ideas`).

### Stage 4 — AI Script Generator & Indonesian Voiceover (`/content/scripts`)
- Generate scripts across **14 content formats**:
  `product_review`, `product_introduction`, `unboxing`, `problem_solution`, `product_comparison`, `top_recommendations`, `educational_content`, `product_showcase`, `features_benefits`, `deal_highlights`, `buying_guide`, `storytelling`, `faq`, `tutorial`
- Combine with **10 marketing angles** (`problem_solving`, `feature_focused`, `price_value`, `comparison`, `convenience`, `educational`, `curiosity`, `gift_recommendation`, `lifestyle`, `practical_demonstration`), **6 narration styles** (`edukatif`, `santai`, `storytelling`, `review_produk`, `persuasif`, `fun_facts`), and target durations **15s / 30s / 45s / 60s / 90s**.
- Regenerate individual sections (`hook`, `opening`, `main_narration`, `supporting_explanation`, `closing`, `cta`) or rewrite passages inline, then synthesize Indonesian voiceovers with *speaking rate*, *pitch*, and *volume gain (dB)* controls.

### Stage 5 — Visual Asset Manager & 9:16 Video Editor (`/content/assets`, `/content/:id/editor`, `/video`)
- Upload and organize licensed media assets (`media_assets`) with 4-way filtering (`type`, `category_id`, `product_id`, `campaign_id`) and product/campaign relinking.
- Assemble modular **`video_scenes`** (`S1 / S2 / S3`), transition styles, subtitle segments with **`timing_source`** badges, and choose from the **10 Remotion v4 compositions** registered in `remotion/src/Root.tsx`:
  - `ProductShowcase` · `ProductFeatures` · `ProductComparison` · `TopRecommendations` · `ProblemSolution` · `ProductReview` · `EducationalExplainer` · `UnboxingStyle` · `DealHighlights` · `Storytelling`
- Trigger asynchronous renders in `/video` (`video_render_jobs` keyed by `idempotency_key`) to output `1080×1920` `.mp4` videos, `.jpg` thumbnails, and `.srt` subtitles.

### Stage 6 — Human-in-the-Loop Content Library & Approval (`/content`)
- Inspect rendered MP4 videos, captions, hashtags, and disclosure text in the **Review & Approval** drawer, then approve (`approved`) or reject (`rejected`) with audit notes.

### Stage 7 — Publishing Schedules, Strategy & Audit Logs (`/publishing`, `/strategy`, `/activity-logs`)
- Manage content pillars (`/strategy`), daily production campaigns (`/campaigns`), and AI Agent prompts (`/agents`).
- Schedule approved videos in `/publishing` using **WIB (`Asia/Jakarta`)** timestamps and idempotency keys; `main.rs` processes due schedules every 60 seconds.
- Track all system events (auth, research, AI calls, TTS, renders, approvals) in `/activity-logs` in WIB time with secrets redacted.

---

## Application Route & API Map

| Group | Key Routes | Purpose |
|---|---|---|
| **Auth & Core** | `GET /health`, `GET/POST /login`, `POST /logout`, `GET /dashboard` | Service health, owner auth, KPI summary & readiness checks |
| **TikTok** | `GET /tiktok`, `GET /tiktok/analytics`, `POST /dashboard/tiktok/connect`, `GET /dashboard/tiktok/callback`, `POST /tiktok/{id}/{refresh,sync,disconnect}` | OAuth v2 PKCE login, Display API profile sync, encrypted token lifecycle |
| **Affiliate** | `GET /affiliate/readiness`, `GET /affiliate`, `GET /affiliate/approved`, `POST /affiliate/products`, `POST /affiliate/search`, `POST /affiliate/{id}/{analyze,status}` | TikTok Shop readiness, 15-category product curation, idea export |
| **Content Studio** | `GET /content`, `POST /content/generate`, `POST /content/{id}/{approval,metadata,regenerate,rewrite,script-update}`, `GET/POST /content/{id}/editor` | Content Library & Approval drawer, script editing, scene & Remotion template editor |
| **Research & Assets** | `GET /content/research`, `POST /research/{generate,idea-save,idea-delete}`, `GET /content/scripts`, `GET /content/assets`, `POST /content/assets/{upload,update,delete}` | 15-point AI research, TTS/script studio, licensed media asset management & preview |
| **Video Pipeline** | `GET /video`, `POST /video/{project_id}/render-start`, `GET /video/{project_id}/{render-status,stream,export,thumbnail}`, `POST /video/{render-retry,render-cancel,regenerate-subtitles}` | Async Remotion 9:16 rendering, progress polling, streaming & MP4 export |
| **Settings** | `GET /settings/ai-providers`, `POST /settings/ai/{routing,delete-key,test,select-model}`, `GET /settings/ai/models`, `GET /settings/tts`, `POST /settings/tts/{provider,gemini,google-cloud,preview}`, `GET/POST /settings/general` | OpenRouter/Gemini keys & Default/Fallback models, Indonesian TTS settings, queue & health check |
| **Operations & API** | `GET/POST /ideas`, `/campaigns`, `/agents`, `/strategy`, `GET /publishing`, `POST /schedules`, `/api/ai/*`, `/api/tts/synthesize`, `/api/scripts/generate`, `/api/video/render*`, `/api/dashboard/overview`, `/api/analytics/summary` | Operational workspaces & JSON automation endpoints |

---

## Screenshots Across Every Page & Feature (24 Views)

### Authentication, Dashboard & TikTok
| Page | Preview | Page | Preview |
|---|---|---|---|
| **Studio Login** (`/login`) | ![Login](docs/screenshots/01-login.png) | **Main Dashboard** (`/dashboard`) | ![Dashboard](docs/screenshots/02-dashboard.png) |
| **TikTok OAuth Account** (`/tiktok`) | ![TikTok Account](docs/screenshots/03-tiktok-account.png) | **TikTok Analytics** (`/tiktok/analytics`) | ![TikTok Analytics](docs/screenshots/04-tiktok-analytics.png) |

### Affiliate Catalog & Campaigns
| Page | Preview | Page | Preview |
|---|---|---|---|
| **Affiliate Readiness** (`/affiliate/readiness`) | ![Affiliate Readiness](docs/screenshots/05-affiliate-readiness.png) | **Product Research & Manual Entry** (`/affiliate`) | ![Product Research](docs/screenshots/06-affiliate-products.png) |
| **Approved Products** (`/affiliate/approved`) | ![Approved Products](docs/screenshots/07-affiliate-approved.png) | **Production Campaigns** (`/campaigns`) | ![Campaigns](docs/screenshots/20-campaigns.png) |

### Content & Video Studio (Remotion 9:16)
| Page | Preview | Page | Preview |
|---|---|---|---|
| **Content Library** (`/content`) | ![Content Library](docs/screenshots/08-content-library.png) | **Review & Approval Drawer** (`/content?inspect=...`) | ![Review & Approval](docs/screenshots/09-content-review-approval.png) |
| **15-Point AI Research** (`/content/research`) | ![AI Research](docs/screenshots/10-ai-research.png) | **AI Script & Voiceover Studio** (`/content/scripts`) | ![AI Script & Voiceover](docs/screenshots/11-ai-script-voiceover.png) |
| **Visual Asset Manager** (`/content/assets`) | ![Visual Assets](docs/screenshots/12-visual-assets.png) | **Video Editor & Remotion 9:16** (`/content/:id/editor`) | ![Video Editor](docs/screenshots/13-video-editor-remotion.png) |
| **Video Render Pipeline** (`/video`) | ![Video Pipeline](docs/screenshots/14-video-pipeline.png) | **Publishing Schedule** (`/publishing`) | ![Publishing](docs/screenshots/22-publishing.png) |

### Operations, AI Providers & Audit
| Page | Preview | Page | Preview |
|---|---|---|---|
| **Content Idea Bank** (`/ideas`) | ![Idea Bank](docs/screenshots/21-ideas.png) | **Strategy & Content Pillars** (`/strategy`) | ![Strategy](docs/screenshots/18-strategy.png) |
| **AI Agent Registry** (`/agents`) | ![Agents](docs/screenshots/19-agents.png) | **System Analytics** (`/analytics`) | ![Analytics](docs/screenshots/23-analytics.png) |
| **AI Providers (OpenRouter & Gemini)** (`/settings/ai-providers`) | ![AI Providers](docs/screenshots/15-settings-ai-providers.png) | **Text-to-Speech Studio** (`/settings/tts`) | ![TTS](docs/screenshots/16-settings-tts.png) |
| **General Settings & Queue** (`/settings/general`) | ![General](docs/screenshots/17-settings-general.png) | **Activity & Audit Logs** (`/activity-logs`) | ![Activity Logs](docs/screenshots/24-activity-logs.png) |

---

## Running Locally

### Prerequisites
- **Rust** (`cargo`, `rustc` — on Windows targeting `x86_64-pc-windows-gnu`, ensure `C:\msys64\mingw64\bin` is in `PATH` for `dlltool.exe`)
- **PostgreSQL 17/18**
- **Node.js 20+** & **FFmpeg / FFprobe**

### Setup Steps
1. Copy the environment template from [`.env.example`](.env.example):
   ```bash
   cp .env.example rust-backend/.env
   ```
   Configure `DATABASE_URL` (PostgreSQL), `APP_KEY` (32-byte `base64:` key for AES-256-GCM encryption), and `SEED_OWNER_EMAIL` / `SEED_OWNER_PASSWORD`.
2. Run the 22-table migration and initial seeder (creates the owner account, default providers, and 15 categories + subcategories):
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin seed
   ```
3. Install Remotion dependencies (required only for local MP4 video rendering):
   ```bash
   cd remotion && npm install && npx tsc --noEmit && cd ..
   ```
4. Start the AVIA server:
   ```bash
   cargo run --manifest-path rust-backend/Cargo.toml --bin avia-rs
   ```
   Open `http://127.0.0.1:8000/login` in your browser.

---

## Automated Verification & Tests

```bash
# Rust backend unit tests (19 tests: AES-256-GCM crypto, CSRF & rate-limit, PKCE, TTS whitelist, prompt honesty, idempotency)
cargo test --manifest-path rust-backend/Cargo.toml

# Remotion v4 TypeScript composition typecheck (1080x1920 @ 30fps)
npx tsc -p remotion/tsconfig.json --noEmit
```

---

## Further Documentation

- [`DATABASE_SCHEMA.md`](DATABASE_SCHEMA.md) — Full 22-table PostgreSQL + JSONB specification
- [`docs/port-rust.md`](docs/port-rust.md) — Technical notes on the Rust + Remotion v4 architecture
- [`TIKTOK_OAUTH_SETUP.md`](TIKTOK_OAUTH_SETUP.md) & [`TIKTOK_DEVELOPER_SETUP.md`](TIKTOK_DEVELOPER_SETUP.md) — TikTok Login Kit OAuth v2 & PKCE guide
- [`AFFILIATE_API_ACCESS_REQUIREMENTS.md`](AFFILIATE_API_ACCESS_REQUIREMENTS.md) — Separation between Display API and TikTok Shop Affiliate Partner API
