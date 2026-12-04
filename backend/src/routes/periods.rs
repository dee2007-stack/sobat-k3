use crate::auth::{AuthUser, MasterGuard};
use crate::db::log_audit;
use chrono::{DateTime, Utc};
use rocket::http::Status;
use rocket::serde::json::Json;
use rocket::{get, post, put, State};
use serde_json::json;
use shared::models::{
    ApiError, CreatePeriodRequest, DocumentPeriodDto, SignPeriodRequest, UpdatePeriodRequest,
    UserRole,
};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(FromRow)]
pub struct PeriodRow {
    pub id: Uuid,
    pub year: i32,
    pub title: String,
    pub subtitle: String,
    pub doc_number: String,
    pub revision: String,
    pub sk_basis: String,
    pub legal_basis: String,
    pub approval_date_text: String,
    pub chair_name: String,
    pub chair_nip: String,
    pub chair_signed_at: Option<DateTime<Utc>>,
    pub secretary_name: String,
    pub secretary_nip: String,
    pub secretary_verified_at: Option<DateTime<Utc>>,
    pub head_name: String,
    pub head_nip: String,
    pub head_approved_at: Option<DateTime<Utc>>,
    pub status: String,
}

impl PeriodRow {
    pub fn into_dto(self) -> DocumentPeriodDto {
        DocumentPeriodDto {
            id: self.id,
            year: self.year,
            title: self.title,
            subtitle: self.subtitle,
            doc_number: self.doc_number,
            revision: self.revision,
            sk_basis: self.sk_basis,
            legal_basis: self.legal_basis,
            approval_date_text: self.approval_date_text,
            chair_name: self.chair_name,
            chair_nip: self.chair_nip,
            chair_signed_at: self.chair_signed_at,
            secretary_name: self.secretary_name,
            secretary_nip: self.secretary_nip,
            secretary_verified_at: self.secretary_verified_at,
            head_name: self.head_name,
            head_nip: self.head_nip,
            head_approved_at: self.head_approved_at,
            status: self.status,
        }
    }
}

#[get("/api/periods")]
pub async fn list_periods(
    pool: &State<PgPool>,
    _auth: AuthUser,
) -> Result<Json<Vec<DocumentPeriodDto>>, (Status, Json<ApiError>)> {
    let rows = sqlx::query_as::<_, PeriodRow>(
        "SELECT id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                approval_date_text, chair_name, chair_nip, chair_signed_at,
                secretary_name, secretary_nip, secretary_verified_at,
                head_name, head_nip, head_approved_at, status
         FROM document_periods ORDER BY year DESC",
    )
    .fetch_all(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    Ok(Json(rows.into_iter().map(|r| r.into_dto()).collect()))
}

#[post("/api/periods", data = "<req>")]
pub async fn create_period(
    pool: &State<PgPool>,
    master: MasterGuard,
    req: Json<CreatePeriodRequest>,
) -> Result<Json<DocumentPeriodDto>, (Status, Json<ApiError>)> {
    if !(2020..=2100).contains(&req.year) {
        return Err((
            Status::BadRequest,
            Json(ApiError {
                message: "Tahun anggaran harus antara 2020 dan 2100".to_string(),
            }),
        ));
    }

    let exists: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM document_periods WHERE year = $1")
            .bind(req.year)
            .fetch_optional(pool.inner())
            .await
            .map_err(crate::db::internal_error)?;

    if exists.is_some() {
        return Err((
            Status::Conflict,
            Json(ApiError {
                message: format!("Tahun anggaran {} sudah ada", req.year),
            }),
        ));
    }

    let new_period_id = if let Some(source_id) = req.copy_from_period_id {
        let mut tx = pool
            .begin()
            .await
            .map_err(crate::db::internal_error)?;

        let source = sqlx::query_as::<_, PeriodRow>(
            "SELECT id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                    approval_date_text, chair_name, chair_nip, chair_signed_at,
                    secretary_name, secretary_nip, secretary_verified_at,
                    head_name, head_nip, head_approved_at, status
             FROM document_periods WHERE id = $1",
        )
        .bind(source_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        let Some(src) = source else {
            return Err((
                Status::NotFound,
                Json(ApiError {
                    message: "Periode sumber tidak ditemukan".to_string(),
                }),
            ));
        };

        let new_id = Uuid::new_v4();
        let new_title = format!(
            "RENCANA & PROGRAM KERJA K3L / P2K3 TAHUN {}",
            req.year
        );
        let new_doc_number = format!("TSP-P2K3-BBPOM-BDG-{}", req.year);
        let new_approval_date = format!("Bandung, .................... {}", req.year);

        sqlx::query(
            "INSERT INTO document_periods (
                id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                approval_date_text, chair_name, chair_nip, secretary_name, secretary_nip, head_name, head_nip, status
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,'draft')",
        )
        .bind(new_id)
        .bind(req.year)
        .bind(&new_title)
        .bind(&src.subtitle)
        .bind(&new_doc_number)
        .bind("01 (Final)")
        .bind(&src.sk_basis)
        .bind(&src.legal_basis)
        .bind(&new_approval_date)
        .bind(&src.chair_name)
        .bind(&src.chair_nip)
        .bind(&src.secretary_name)
        .bind(&src.secretary_nip)
        .bind(&src.head_name)
        .bind(&src.head_nip)
        .execute(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        // Copy work hours template (reset avg_employees_present to 0)
        sqlx::query(
            "INSERT INTO work_hours_monthly (period_id, month, effective_days, standard_hours_per_day, avg_employees_present)
             SELECT $1, month, effective_days, standard_hours_per_day, 0.0
             FROM work_hours_monthly WHERE period_id = $2",
        )
        .bind(new_id)
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        // Copy work programs and monthly plans (reset actual_value to 0)
        let src_programs: Vec<(Uuid, String, String, String, String, String, String, String, String, String, String, String, String, f64, bool, i32)> = sqlx::query_as(
            "SELECT id, pillar, pillar_title, subcategory, item_number, objective, measurable_target,
                    code, description, frequency, reference_law, pic, output_evidence,
                    annual_target, is_target_auto_sum, sort_order
             FROM work_programs WHERE period_id = $1 ORDER BY sort_order ASC",
        )
        .bind(source_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        for (old_prog_id, pillar, pillar_title, subcategory, item_number, objective, measurable_target, code, description, frequency, reference_law, pic, output_evidence, annual_target, is_target_auto_sum, sort_order) in src_programs {
            let new_prog_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO work_programs (
                    id, period_id, pillar, pillar_title, subcategory, item_number, objective,
                    measurable_target, code, description, frequency, reference_law, pic,
                    output_evidence, annual_target, is_target_auto_sum, sort_order
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)",
            )
            .bind(new_prog_id)
            .bind(new_id)
            .bind(pillar)
            .bind(pillar_title)
            .bind(subcategory)
            .bind(item_number)
            .bind(objective)
            .bind(measurable_target)
            .bind(code)
            .bind(description)
            .bind(frequency)
            .bind(reference_law)
            .bind(pic)
            .bind(output_evidence)
            .bind(annual_target)
            .bind(is_target_auto_sum)
            .bind(sort_order)
            .execute(&mut *tx)
            .await
            .map_err(crate::db::internal_error)?;

            sqlx::query(
                "INSERT INTO work_program_monthly (program_id, month, plan_label, plan_value, actual_value, notes)
                 SELECT $1, month, plan_label, plan_value, 0.0, ''
                 FROM work_program_monthly WHERE program_id = $2",
            )
            .bind(new_prog_id)
            .bind(old_prog_id)
            .execute(&mut *tx)
            .await
            .map_err(crate::db::internal_error)?;
        }

        // Copy lagging indicators template (reset monthly values to 0)
        let src_lagging: Vec<(i32, String, String, String, String, String, String, f64, bool)> = sqlx::query_as(
            "SELECT item_number, parameter_name, indicator_key, frequency, reference_formula,
                    pic, notes, max_target, is_auto_calculated
             FROM lagging_indicators WHERE period_id = $1 ORDER BY item_number ASC",
        )
        .bind(source_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        for (item_number, parameter_name, indicator_key, frequency, reference_formula, pic, notes, max_target, is_auto_calculated) in src_lagging {
            let new_ind_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO lagging_indicators (
                    id, period_id, item_number, parameter_name, indicator_key, frequency,
                    reference_formula, pic, notes, max_target, is_auto_calculated
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(new_ind_id)
            .bind(new_id)
            .bind(item_number)
            .bind(parameter_name)
            .bind(indicator_key)
            .bind(frequency)
            .bind(reference_formula)
            .bind(pic)
            .bind(notes)
            .bind(max_target)
            .bind(is_auto_calculated)
            .execute(&mut *tx)
            .await
            .map_err(crate::db::internal_error)?;

            for m in 1..=12 {
                sqlx::query(
                    "INSERT INTO lagging_monthly (indicator_id, month, value, lost_days) VALUES ($1, $2, 0.0, 0)",
                )
                .bind(new_ind_id)
                .bind(m)
                .execute(&mut *tx)
                .await
                .map_err(crate::db::internal_error)?;
            }
        }

        // Copy HIRADC items
        sqlx::query(
            "INSERT INTO hiradc_items (
                period_id, fungsi, bag, item_no, akt, frek, sub, bhy, fak, sbr,
                kk3, klain, dar, pk3, plain, p, s, elim, subs, rek, adm, apd,
                ref, biaya, due, eff, pic, tamb, tsp, p2, s2, ket, usulan, sort_order
             )
             SELECT $1, fungsi, bag, item_no, akt, frek, sub, bhy, fak, sbr,
                    kk3, klain, dar, pk3, plain, p, s, elim, subs, rek, adm, apd,
                    ref, biaya, due, eff, pic, tamb, tsp, p2, s2, ket, usulan, sort_order
             FROM hiradc_items WHERE period_id = $2",
        )
        .bind(new_id)
        .bind(source_id)
        .execute(&mut *tx)
        .await
        .map_err(crate::db::internal_error)?;

        tx.commit()
            .await
            .map_err(crate::db::internal_error)?;
        new_id
    } else {
        crate::seed::seed_period_for_year(pool.inner(), req.year)
            .await
            .map_err(crate::db::internal_error)?
    };

    let created = sqlx::query_as::<_, PeriodRow>(
        "SELECT id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                approval_date_text, chair_name, chair_nip, chair_signed_at,
                secretary_name, secretary_nip, secretary_verified_at,
                head_name, head_nip, head_approved_at, status
         FROM document_periods WHERE id = $1",
    )
    .bind(new_period_id)
    .fetch_one(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    log_audit(
        pool.inner(),
        Some(master.0.id),
        &master.0.username,
        "CREATE_PERIOD",
        "document_period",
        Some(&new_period_id.to_string()),
        json!({ "year": req.year, "copied_from": req.copy_from_period_id }),
    )
    .await;

    Ok(Json(created.into_dto()))
}

#[put("/api/periods/<id>", data = "<req>")]
pub async fn update_period(
    pool: &State<PgPool>,
    master: MasterGuard,
    id: &str,
    req: Json<UpdatePeriodRequest>,
) -> Result<Json<DocumentPeriodDto>, (Status, Json<ApiError>)> {
    let period_id = Uuid::parse_str(id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID periode tidak valid".to_string(),
            }),
        )
    })?;

    crate::db::ensure_period_unlocked(pool.inner(), period_id).await?;

    let row = sqlx::query_as::<_, PeriodRow>(
        "UPDATE document_periods
         SET title = $1, subtitle = $2, doc_number = $3, revision = $4, sk_basis = $5,
             legal_basis = $6, approval_date_text = $7, chair_name = $8, chair_nip = $9,
             secretary_name = $10, secretary_nip = $11, head_name = $12, head_nip = $13,
             updated_at = NOW()
         WHERE id = $14
         RETURNING id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                   approval_date_text, chair_name, chair_nip, chair_signed_at,
                   secretary_name, secretary_nip, secretary_verified_at,
                   head_name, head_nip, head_approved_at, status",
    )
    .bind(&req.title)
    .bind(&req.subtitle)
    .bind(&req.doc_number)
    .bind(&req.revision)
    .bind(&req.sk_basis)
    .bind(&req.legal_basis)
    .bind(&req.approval_date_text)
    .bind(&req.chair_name)
    .bind(&req.chair_nip)
    .bind(&req.secretary_name)
    .bind(&req.secretary_nip)
    .bind(&req.head_name)
    .bind(&req.head_nip)
    .bind(period_id)
    .fetch_optional(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let Some(period) = row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Periode tidak ditemukan".to_string(),
            }),
        ));
    };

    log_audit(
        pool.inner(),
        Some(master.0.id),
        &master.0.username,
        "UPDATE_PERIOD",
        "document_period",
        Some(id),
        json!({ "doc_number": period.doc_number }),
    )
    .await;

    Ok(Json(period.into_dto()))
}

#[post("/api/periods/<id>/sign", data = "<req>")]
pub async fn sign_period(
    pool: &State<PgPool>,
    auth: AuthUser,
    id: &str,
    req: Json<SignPeriodRequest>,
) -> Result<Json<DocumentPeriodDto>, (Status, Json<ApiError>)> {
    let period_id = Uuid::parse_str(id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID periode tidak valid".to_string(),
            }),
        )
    })?;

    crate::db::ensure_period_unlocked(pool.inner(), period_id).await?;

    let current_row: Option<(String,)> =
        sqlx::query_as("SELECT status FROM document_periods WHERE id = $1")
            .bind(period_id)
            .fetch_optional(pool.inner())
            .await
            .map_err(crate::db::internal_error)?;

    let Some((current_status,)) = current_row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Periode tidak ditemukan".to_string(),
            }),
        ));
    };

    let sql = match req.stage.as_str() {
        "secretary" => {
            if !matches!(auth.role, UserRole::SekretarisTimK3 | UserRole::Admin) {
                return Err((
                    Status::Forbidden,
                    Json(ApiError {
                        message: "Hanya Sekretaris Tim K3 atau Admin yang dapat memverifikasi"
                            .to_string(),
                    }),
                ));
            }
            if current_status != "draft" {
                return Err((
                    Status::Conflict,
                    Json(ApiError {
                        message: "Verifikasi Sekretaris hanya dapat dilakukan pada status draft"
                            .to_string(),
                    }),
                ));
            }
            "UPDATE document_periods SET secretary_verified_at = NOW(), status = 'verified', updated_at = NOW() WHERE id = $1"
        }
        "chair" => {
            if !matches!(auth.role, UserRole::KetuaTimK3 | UserRole::Admin) {
                return Err((
                    Status::Forbidden,
                    Json(ApiError {
                        message: "Hanya Ketua Tim K3 atau Admin yang dapat menandatangani"
                            .to_string(),
                    }),
                ));
            }
            if current_status != "verified" {
                return Err((
                    Status::Conflict,
                    Json(ApiError {
                        message: "Dokumen harus diverifikasi Sekretaris terlebih dahulu sebelum ditandatangani Ketua".to_string(),
                    }),
                ));
            }
            "UPDATE document_periods SET chair_signed_at = NOW(), status = 'signed', updated_at = NOW() WHERE id = $1"
        }
        "head" => {
            if !matches!(auth.role, UserRole::KetuaTimK3 | UserRole::Admin) {
                return Err((
                    Status::Forbidden,
                    Json(ApiError {
                        message: "Hanya Admin atau Ketua Tim K3 yang dapat mencatat persetujuan Kepala Balai"
                            .to_string(),
                    }),
                ));
            }
            if current_status != "signed" {
                return Err((
                    Status::Conflict,
                    Json(ApiError {
                        message: "Dokumen harus ditandatangani Ketua Tim K3 terlebih dahulu sebelum disetujui Kepala Balai".to_string(),
                    }),
                ));
            }
            "UPDATE document_periods SET head_approved_at = NOW(), status = 'approved', updated_at = NOW() WHERE id = $1"
        }
        _ => {
            return Err((
                Status::BadRequest,
                Json(ApiError {
                    message: "Tahap pengesahan tidak valid".to_string(),
                }),
            ))
        }
    };

    sqlx::query(sql)
        .bind(period_id)
        .execute(pool.inner())
        .await
        .map_err(crate::db::internal_error)?;

    let row = sqlx::query_as::<_, PeriodRow>(
        "SELECT id, year, title, subtitle, doc_number, revision, sk_basis, legal_basis,
                approval_date_text, chair_name, chair_nip, chair_signed_at,
                secretary_name, secretary_nip, secretary_verified_at,
                head_name, head_nip, head_approved_at, status
         FROM document_periods WHERE id = $1",
    )
    .bind(period_id)
    .fetch_one(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    log_audit(
        pool.inner(),
        Some(auth.id),
        &auth.username,
        "SIGN_PERIOD",
        "document_period",
        Some(id),
        json!({ "stage": req.stage }),
    )
    .await;

    Ok(Json(row.into_dto()))
}
