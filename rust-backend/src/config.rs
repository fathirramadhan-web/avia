use std::env;

#[derive(Clone)]
pub struct AppConfig {
    pub app_url: String,
    pub brand_name: String,
    pub brand_handle: String,
    pub timezone: String,
    pub default_ai_provider: String,
    pub ai_fallback_enabled: bool,
    pub openrouter_base_url: String,
    pub gemini_base_url: String,
    pub gemini_timeout: u64,
    pub tts_default_provider: String,
    pub gemini_tts_model: String,
    pub gemini_tts_voice: String,
    pub google_tts_api_key: String,
    pub google_tts_endpoint: String,
    pub google_tts_language_code: String,
    pub google_tts_voice_name: String,
    pub remotion_project_path: String,
    pub ffmpeg_binary: String,
    pub ffprobe_binary: String,
    pub tiktok_oauth_platform: String,
    pub tiktok_environment: String,
    pub tiktok_auth_base_url: String,
    pub tiktok_api_base_url: String,
    pub tiktok_redirect_uri: String,
    pub tiktok_scopes: String,
    pub tiktok_shop_api_base_url: String,
}

fn envs(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

impl AppConfig {
    pub fn from_env() -> Self {
        let app_url = envs("APP_URL", "http://127.0.0.1:8000");
        let tiktok_redirect_uri = env::var("TIKTOK_REDIRECT_URI")
            .unwrap_or_else(|_| format!("{}/dashboard/tiktok/callback", app_url.trim_end_matches('/')));
        Self {
            app_url,
            brand_name: envs("BRAND_NAME", "AVIA Affiliate Studio"),
            brand_handle: envs("TIKTOK_BRAND_HANDLE", "@avia.studio"),
            timezone: envs("APP_TIMEZONE", "Asia/Jakarta"),
            default_ai_provider: envs("AI_DEFAULT_PROVIDER", "openrouter"),
            ai_fallback_enabled: matches!(
                envs("AI_FALLBACK_ENABLED", "false").to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            ),
            openrouter_base_url: envs("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1"),
            gemini_base_url: envs("GEMINI_BASE_URL", "https://generativelanguage.googleapis.com/v1beta"),
            gemini_timeout: envs("GEMINI_TIMEOUT", "30").parse().unwrap_or(30),
            tts_default_provider: envs("TTS_DEFAULT_PROVIDER", "google_gemini_tts"),
            gemini_tts_model: envs("GEMINI_TTS_MODEL", "gemini-2.5-flash-preview-tts"),
            gemini_tts_voice: envs("GEMINI_TTS_VOICE", "Kore"),
            google_tts_api_key: envs("GOOGLE_TTS_API_KEY", ""),
            google_tts_endpoint: envs("GOOGLE_TTS_ENDPOINT", "https://texttospeech.googleapis.com/v1"),
            google_tts_language_code: envs("GOOGLE_TTS_LANGUAGE_CODE", "id-ID"),
            google_tts_voice_name: envs("GOOGLE_TTS_VOICE_NAME", ""),
            remotion_project_path: envs("REMOTION_PROJECT_PATH", "remotion"),
            ffmpeg_binary: envs("FFMPEG_BINARY", "ffmpeg"),
            ffprobe_binary: envs("FFPROBE_BINARY", "ffprobe"),
            tiktok_oauth_platform: envs("TIKTOK_OAUTH_PLATFORM", "web"),
            tiktok_environment: envs("TIKTOK_ENVIRONMENT", "sandbox"),
            tiktok_auth_base_url: envs("TIKTOK_AUTH_BASE_URL", "https://www.tiktok.com/v2/auth/authorize/"),
            tiktok_api_base_url: envs("TIKTOK_API_BASE_URL", "https://open.tiktokapis.com/v2"),
            tiktok_redirect_uri,
            tiktok_scopes: envs("TIKTOK_OAUTH_SCOPES", "user.info.basic"),
            tiktok_shop_api_base_url: envs("TIKTOK_SHOP_API_BASE_URL", "https://open-api.tiktokglobalshop.com"),
        }
    }
}
