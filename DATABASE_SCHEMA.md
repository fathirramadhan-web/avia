# DATABASE SCHEMA — PostgreSQL 17/18 (`avia_studio`)

Seluruh tabel menggunakan encoding `UTF8`, tipe timestamp dengan timezone (`timestamptz`), foreign key eksplisit, index pada kolom pencarian/status, serta tipe **`JSONB`** PostgreSQL untuk metadata fleksibel.

## Daftar 22 Tabel Inti

| # | Tabel | Deskripsi & Catatan Keamanan |
|---|---|---|
| 1 | `users` | Akun pengguna studio (`role`, `timezone`, `is_active`, password ter-hash bcrypt). |
| 2 | `ai_providers` | Konfigurasi AI provider (`api_key_encrypted` terenkripsi AES-256-GCM, `connection_status`, `settings` JSONB). |
| 3 | `ai_model_configurations` | Daftar model terpilih per provider (`is_free`, `is_default`, `is_fallback`, `pricing_meta` JSONB). |
| 4 | `agent_configurations` | Konfigurasi peran AI agent (`slug`, `module`, `system_prompt`, `config` JSONB). |
| 5 | `product_categories` | Taksonomi 15 kategori universal TikTok Shop + subkategori, preset tema visual, dan warna aksen. |
| 6 | `affiliate_products` | Database produk lintas kategori (`category_id`, `approval_status`, `quality_score`, `experience_mode`, `source_url`, `metadata` JSONB). |
| 7 | `product_research_logs` | Riwayat eksekusi riset produk (`source`, `status`, `candidates_found`, `metadata` JSONB). |
| 8 | `content_pillars` | Pilar konten AVIA (`target_ratio_percent`, `goal`, `is_active`, `softDeletesTz`). |
| 9 | `content_ideas` | Bank ide konten terkait pilar & produk (`format_type`, `angle`, `experience_mode`, `status`, `research_summary`, `metadata` JSONB). |
| 10 | `campaigns` | Manajemen campaign harian (`target_videos_per_day`, `status`, `settings` JSONB). |
| 11 | `content_scripts` | Naskah terstruktur (`title`, `hook`, `format_type`, `angle`, `tone`, `experience_mode`, `disclosure_text`, `status`). |
| 12 | `script_sections` | Segmen modular naskah per `script_id` (`section_type`, `order_index`, `content`, `estimated_duration_seconds`). |
| 13 | `generated_contents` | Katalog konten siap review (`hook`, `script`, `caption`, `hashtags` JSONB, `approval_status`, `qc_report` JSONB). |
| 14 | `media_assets` | Aset rekaman asli, foto seller berizin, dan voiceover (`category_id`, `product_id`, `campaign_id`, `license_status`, `source_type`). |
| 15 | `voice_profiles` | Profil suara TTS (`provider_slug`, `language_code`, `speaking_rate`, `pitch`, `volume_gain_db`, `credentials_encrypted`). |
| 16 | `video_projects` | Proyek video Remotion 9:16 (`1080×1920`, `30 fps`, `template_slug`, `composition_props` JSONB, `qc_status`). |
| 17 | `video_scenes` | Adegan modular per `video_project_id` (`scene_order`, `media_asset_id`, `transition_type`, `subtitle_text`, `timing_source`). |
| 18 | `video_render_jobs` | Antrean render dengan `idempotency_key` unik, `progress_percent`, `attempts`, `error_message`. |
| 19 | `publishing_schedules` | Jadwal publikasi (`scheduled_for`, `timezone`, `idempotency_key` unik, `product_tag_status`, `external_publish_id`). |
| 20 | `social_accounts` | Akun sosial terhubung (`access_token_encrypted`, `refresh_token_encrypted`, `affiliate_status`, `scopes` JSONB). |
| 21 | `activity_logs` | Jejak audit ter-redaksi (`module`, `action`, `level`, `context` JSONB, `created_at`). |
| 22 | `application_settings` | Pengaturan global & heartbeat scheduler (`key` unik, `value_text`, `value_json` JSONB, `is_encrypted`). |

## File Migration
1. `rust-backend/migrations/20261124000001_full_schema.sql`
2. `database/migrations_sqlx/20261124000001_full_schema.sql`
