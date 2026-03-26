
use crate::crypto::redact;
use sqlx::PgPool;
use serde_json::Value;

pub async fn log(
    pool: &PgPool,
    user_id: Option<i64>,
    module: &str,
    action: &str,
    description: &str,
    level: &str,
    context: Option<Value>,
) {
    let clean = context.map(sanitize);
    let result = sqlx::query(
        "INSERT INTO activity_logs (user_id, module, action, level, description, context, created_at)
         VALUES ($1,$2,$3,$4,$5,$6,now())",
    )
    .bind(user_id)
    .bind(module)
    .bind(action)
    .bind(level)
    .bind(redact(description))
    .bind(clean)
    .execute(pool)
    .await;
    if let Err(e) = result {
        tracing::warn!("gagal menulis activity_log: {e}");
    }
}

fn sanitize(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if ["key", "secret", "token", "password", "credential"]
                    .iter()
                    .any(|s| k.to_lowercase().contains(s))
                {
                    out.insert(k, Value::String("[REDACTED]".into()));
                } else {
                    out.insert(k, sanitize(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(sanitize).collect()),
        Value::String(s) => Value::String(redact(&s)),
        other => other,
    }
}
