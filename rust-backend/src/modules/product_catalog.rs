
use crate::error::{AppError, AppResult};
use sqlx::PgPool;

pub async fn resolve(pool: &PgPool, category_id: Option<i64>, name_or_slug: Option<&str>) -> AppResult<Option<i64>> {
    if let Some(id) = category_id {
        return Ok(Some(id));
    }
    let Some(term) = name_or_slug.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM product_categories WHERE is_active AND (slug = $1 OR LOWER(name) = LOWER($2)) LIMIT 1",
    )
    .bind(term.to_lowercase().replace(' ', "-"))
    .bind(term)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| r.0))
}

pub fn validate_template(composition: &str) -> AppResult<()> {
    const ALLOWED: &[&str] = &[
        "ProductShowcase", "ProductFeatures", "ProductComparison", "TopRecommendations",
        "ProblemSolution", "ProductReview", "EducationalExplainer", "UnboxingStyle",
        "DealHighlights", "Storytelling",
    ];
    if ALLOWED.contains(&composition) { Ok(()) } else {
        Err(AppError::Message(format!("Template '{composition}' tidak dikenal.")))
    }
}
