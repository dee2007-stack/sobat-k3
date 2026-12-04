use rocket::http::Status;
use rocket::serde::json::Json;
use serde_json::Value;
use shared::models::ApiError;
use sqlx::PgPool;
use uuid::Uuid;

pub fn internal_error<E: std::fmt::Display>(err: E) -> (Status, Json<ApiError>) {
    eprintln!("Internal server error: {}", err);
    (
        Status::InternalServerError,
        Json(ApiError {
            message: "Terjadi kesalahan internal server".to_string(),
        }),
    )
}

pub async fn ensure_period_unlocked(
    pool: &PgPool,
    period_id: Uuid,
) -> Result<(), (Status, Json<ApiError>)> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT status FROM document_periods WHERE id = $1")
            .bind(period_id)
            .fetch_optional(pool)
            .await
            .map_err(internal_error)?;

    let Some((status,)) = row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Periode tidak ditemukan".to_string(),
            }),
        ));
    };

    if status == "approved" {
        return Err((
            Status::Conflict,
            Json(ApiError {
                message: "Dokumen tahun anggaran ini sudah disahkan (approved) dan dikunci dari perubahan".to_string(),
            }),
        ));
    }

    Ok(())
}

pub async fn ensure_program_unlocked(
    pool: &PgPool,
    program_id: Uuid,
) -> Result<(), (Status, Json<ApiError>)> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT dp.status
         FROM work_programs wp
         JOIN document_periods dp ON dp.id = wp.period_id
         WHERE wp.id = $1",
    )
    .bind(program_id)
    .fetch_optional(pool)
    .await
    .map_err(internal_error)?;

    let Some((status,)) = row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Program tidak ditemukan".to_string(),
            }),
        ));
    };

    if status == "approved" {
        return Err((
            Status::Conflict,
            Json(ApiError {
                message: "Dokumen tahun anggaran ini sudah disahkan (approved) dan dikunci dari perubahan".to_string(),
            }),
        ));
    }

    Ok(())
}

pub async fn ensure_lagging_unlocked(
    pool: &PgPool,
    indicator_id: Uuid,
) -> Result<(), (Status, Json<ApiError>)> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT dp.status
         FROM lagging_indicators li
         JOIN document_periods dp ON dp.id = li.period_id
         WHERE li.id = $1",
    )
    .bind(indicator_id)
    .fetch_optional(pool)
    .await
    .map_err(internal_error)?;

    let Some((status,)) = row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Indikator tidak ditemukan".to_string(),
            }),
        ));
    };

    if status == "approved" {
        return Err((
            Status::Conflict,
            Json(ApiError {
                message: "Dokumen tahun anggaran ini sudah disahkan (approved) dan dikunci dari perubahan".to_string(),
            }),
        ));
    }

    Ok(())
}

pub async fn log_audit(
    pool: &PgPool,
    user_id: Option<Uuid>,
    username: &str,
    action: &str,
    entity_type: &str,
    entity_id: Option<&str>,
    details: Value,
) {
    let _ = sqlx::query(
        "INSERT INTO audit_logs (user_id, username, action, entity_type, entity_id, details)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(user_id)
    .bind(username)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(details)
    .execute(pool)
    .await;
}
