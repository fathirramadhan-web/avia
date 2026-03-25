
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: String,
    pub role: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AiProvider {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub api_key_encrypted: Option<String>,
    pub is_active: Option<bool>,
    pub is_default: Option<bool>,
    pub connection_status: Option<String>,
    pub settings: Option<serde_json::Value>,
}

impl AiProvider {
    pub fn masked_key(&self) -> Option<String> {

        self.api_key_encrypted.as_ref().map(|k| {
            let head: String = k.chars().take(4).collect();
            format!("{head}****")
        })
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AiModelConfiguration {
    pub id: i64,
    pub ai_provider_id: i64,
    pub model_id: String,
    pub display_name: Option<String>,
    pub is_default: Option<bool>,
    pub is_fallback: Option<bool>,
    pub is_free: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AffiliateProduct {
    pub id: i64,
    pub owner_id: i64,
    pub name: String,
    pub category: Option<String>,
    pub description: Option<String>,
    pub price: Option<f64>,
    pub approval_status: String,
    pub data_source_type: Option<String>,
    pub features: Option<serde_json::Value>,
    pub specifications: Option<serde_json::Value>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ContentIdea {
    pub id: i64,
    pub owner_id: i64,
    pub title: String,
    pub status: String,
    pub content_format: Option<String>,
    pub marketing_angle: Option<String>,
    pub experience_mode: Option<String>,
    pub experience_notes: Option<serde_json::Value>,
    pub research_analysis: Option<serde_json::Value>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct GeneratedContent {
    pub id: i64,
    pub owner_id: i64,
    pub title: String,
    pub status: String,
    pub script_sections: Option<serde_json::Value>,
    pub hook: Option<String>,
    pub caption: Option<String>,
    pub hashtags: Option<serde_json::Value>,
    pub disclosure_text: Option<String>,
    pub experience_mode: Option<String>,
    pub qc_report: Option<serde_json::Value>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct VideoProject {
    pub id: i64,
    pub owner_id: i64,
    pub generated_content_id: i64,
    pub composition_id: Option<String>,
    pub composition_props: Option<serde_json::Value>,
    pub status: String,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct VideoRenderJob {
    pub id: i64,
    pub video_project_id: i64,
    pub status: String,
    pub stage: Option<String>,
    pub progress_percent: Option<i32>,
    pub attempts: Option<i32>,
    pub output_file_path: Option<String>,
    pub idempotency_key: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct SocialAccount {
    pub id: i64,
    pub user_id: i64,
    pub platform: String,
    pub external_account_id: Option<String>,
    pub display_name: Option<String>,
    pub handle: Option<String>,
    pub access_token_encrypted: Option<String>,
    pub refresh_token_encrypted: Option<String>,
    pub scopes: Option<serde_json::Value>,
    pub status: Option<String>,
    pub token_expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ActivityLog {
    pub id: i64,
    pub user_id: Option<i64>,
    pub module: String,
    pub action: String,
    pub level: String,
    pub description: String,
    pub context: Option<serde_json::Value>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ProductCategory {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub theme_preset: Option<String>,
    pub accent_color: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ApplicationSetting {
    pub id: i64,
    pub key: String,
    pub value_text: Option<String>,
    pub value_json: Option<serde_json::Value>,
    pub is_encrypted: Option<bool>,
}
