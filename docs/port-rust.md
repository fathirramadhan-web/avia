# AVIA — Rust Full Stack

## Nama proyek: AVIA
**A**ffiliate **V**ideo **I**ntelligence **A**utomation
Filosofi: ringan, cepat, kreatif — dibangun untuk otomasi konten affiliate TikTok Shop.

Backend + frontend web = Rust (Axum). Remotion (TypeScript) digunakan sebagai mesin render video, dipanggil dari Rust via CLI.

## Struktur

```
rust-backend/
  migrations/20261124000001_full_schema.sql   # 22 tabel PostgreSQL, idempoten
  src/
    main.rs                 # entry server, jalankan migrasi saat start
    migrate.rs              # runner SQL
    routes.rs               # semua endpoint HTTP + handler form
    frontend.rs             # halaman HTML server-rendered
    auth.rs                 # bcrypt + cookie session
    config.rs, crypto.rs, error.rs, models.rs, services.rs
    modules/
      ai_core.rs            # OpenRouter + Gemini, fallback 1 hop
      content_generation.rs # 14 format, 10 angle, honesty mode, parse JSON AI
      tts.rs                # whitelist model/voice Gemini TTS
      video.rs              # pipeline render 4 tahap + lock + ffprobe + thumbnail
      tiktok.rs             # OAuth v2 (state + PKCE + token terenkripsi)
      activity_logs.rs      # audit log + redaksi secret
      dashboard.rs, product_catalog.rs
    bin/seed.rs             # user owner + 15 kategori + 59 subkategori + 2 provider AI
remotion/                   # mesin render video (tidak diubah)
database/                   # schema SQL turunan
docs/                       # dokumentasi + screenshots
```

## Jalankan (terverifikasi)

```
docker run -d --name avia-pg -e POSTGRES_USER=avia -e POSTGRES_PASSWORD=avia \
  -e POSTGRES_DB=avia -p 5432:5432 postgres:16-alpine
cd rust-backend
# isi .env: DATABASE_URL, APP_KEY, SEED_OWNER_*, dll (lihat .env.example sumber di root)
cargo run --bin seed    # migrasi + seed (idempoten)
cargo run --bin avia-rs
```

Buka `http://127.0.0.1:8000/login` — default `owner@avia.local` / `avia-test-123` (ganti via `SEED_OWNER_*`).

## Halaman & API

| Path | Keterangan |
|---|---|
| `/login`, `/logout` | session cookie |
| `/dashboard` | metrik DB nyata |
| `/content` | generator skrip AI + library konten |
| `/video` | status pipeline render |
| `/affiliate` | katalog produk (input manual) |
| `/tiktok` | koneksi OAuth TikTok |
| `/settings` | AI provider + TTS, key terenkripsi |
| `/health` | health check |
| `/api/ai/chat`, `/api/tts/synthesize`, `/api/scripts/generate`, `/api/video/render{,/{id}}`, `/api/dashboard/overview` | JSON API |

## Verifikasi nyata

- `cargo build` — 0 error
- `cargo test` — 10/10 passed
- Seed: 15 root + 59 subkategori, 1 user owner, 2 provider AI
- Server hidup; `/health`, `/login`, `/dashboard`, `/content`, `/video`, `/affiliate`, `/tiktok`, `/settings` → 200 (guest belum login → 401)
- Login → 303; produk manual baru muncul di halaman affiliate (query numeric→text diperbaiki)
- Error kontrol: AI/TTS tanpa API key → 422, bukan panic

## Catatan

- Kredensial dienkripsi AES-256-GCM.
- Remotion dipanggil dari `video.rs` lewat `npx remotion render`; butuh Node + Chrome headless saat render.
- Belum ada: approval UI penuh, editor scene drag-order, scheduler/queue worker terpisah. Fondasi modul sudah ada.
