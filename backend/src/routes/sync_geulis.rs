use crate::auth::{hash_password, AdminGuard, AuthUser};
use crate::db::log_audit;
use chrono::{DateTime, Utc};
use rocket::http::Status;
use rocket::serde::json::Json;
use rocket::{get, post, State};
use serde_json::json;
use shared::models::{
    ApiError, ProvisionEmployeeRequest, SyncSummaryDto, SyncedEmployeeDto, UserDto, UserRole,
};
use sqlx::{FromRow, MySqlPool, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct GeulisEmployeeRow {
    pub id_pegawai: i64,
    pub id_internal_users: Option<i64>,
    pub nip: String,
    pub email: String,
    pub gelar_depan: String,
    pub nama_lengkap: String,
    pub gelar_belakang: String,
    pub jabatan: String,
    pub unit_kerja: String,
    pub pangkat_golongan: String,
    pub jenis_pegawai: String,
    pub kedudukan: String,
    pub is_active_flag: i8,
}

impl GeulisEmployeeRow {
    pub fn formatted_full_name(&self) -> String {
        let gd = self.gelar_depan.trim();
        let nama = self.nama_lengkap.trim();
        let gb = self.gelar_belakang.trim();
        let base = if gd.is_empty() {
            nama.to_string()
        } else {
            format!("{} {}", gd, nama)
        };
        if gb.is_empty() {
            base
        } else {
            format!("{}, {}", base, gb)
        }
    }

    pub fn is_active(&self) -> bool {
        self.is_active_flag == 1
    }
}

const BASE_GEULIS_SELECT: &str = "
    SELECT
        CAST(p.id_pegawai AS SIGNED) AS id_pegawai,
        CAST(p.id_internal_users AS SIGNED) AS id_internal_users,
        COALESCE(p.nip, '') AS nip,
        COALESCE(iu.email, '') AS email,
        COALESCE(p.gelar_depan, '') AS gelar_depan,
        COALESCE(p.nama_lengkap, '') AS nama_lengkap,
        COALESCE(p.gelar_belakang, '') AS gelar_belakang,
        COALESCE(j.nama_jabatan, '') AS jabatan,
        COALESCE(uk.nama_unit_kerja, '') AS unit_kerja,
        TRIM(CONCAT(COALESCE(pg.pangkat, ''), ' ', COALESCE(pg.golongan, ''))) AS pangkat_golongan,
        COALESCE(jp.nama_jenis_pegawai, '') AS jenis_pegawai,
        COALESCE(k.nama_kedudukan, '') AS kedudukan,
        CAST(CASE WHEN COALESCE(CAST(p.hapus AS CHAR), '0') IN ('0', 'Tidak', '') THEN 1 ELSE 0 END AS SIGNED) AS is_active_flag
    FROM pegawai p
    LEFT JOIN internal_users iu ON iu.id_internal_users = p.id_internal_users
    LEFT JOIN detail_pegawai dp ON dp.id_pegawai = p.id_pegawai
    LEFT JOIN jabatan j ON j.id_jabatan = dp.id_jabatan
    LEFT JOIN unit_kerja uk ON uk.id_unit_kerja = dp.id_unit_kerja
    LEFT JOIN pangkat_golongan pg ON pg.id_pangkat_golongan = dp.id_pangkat_golongan
    LEFT JOIN jenis_pegawai jp ON jp.id_jenis_pegawai = dp.id_jenis_pegawai
    LEFT JOIN kedudukan k ON k.id_kedudukan = dp.id_kedudukan
";

pub async fn fetch_single_geulis_employee(
    mysql: &MySqlPool,
    id_internal_users: Option<i64>,
    id_pegawai: Option<i64>,
    email: &str,
) -> Result<Option<GeulisEmployeeRow>, String> {
    if let Some(pid) = id_pegawai {
        let sql = format!("{} WHERE p.id_pegawai = ? LIMIT 1", BASE_GEULIS_SELECT);
        let row = sqlx::query_as::<_, GeulisEmployeeRow>(&sql)
            .bind(pid)
            .fetch_optional(mysql)
            .await
            .map_err(|e| format!("Gagal membaca data pegawai MySQL: {}", e))?;
        if row.is_some() {
            return Ok(row);
        }
    }

    if let Some(uid) = id_internal_users {
        let sql = format!("{} WHERE p.id_internal_users = ? LIMIT 1", BASE_GEULIS_SELECT);
        let row = sqlx::query_as::<_, GeulisEmployeeRow>(&sql)
            .bind(uid)
            .fetch_optional(mysql)
            .await
            .map_err(|e| format!("Gagal membaca data pegawai MySQL: {}", e))?;
        if row.is_some() {
            return Ok(row);
        }
    }

    if !email.trim().is_empty() {
        let sql = format!("{} WHERE LOWER(iu.email) = LOWER(?) LIMIT 1", BASE_GEULIS_SELECT);
        let row = sqlx::query_as::<_, GeulisEmployeeRow>(&sql)
            .bind(email.trim())
            .fetch_optional(mysql)
            .await
            .map_err(|e| format!("Gagal membaca data pegawai MySQL: {}", e))?;
        return Ok(row);
    }

    Ok(None)
}

pub async fn fetch_all_geulis_employees(mysql: &MySqlPool) -> Result<Vec<GeulisEmployeeRow>, String> {
    let sql = format!(
        "{} WHERE COALESCE(CAST(p.hapus AS CHAR), '0') IN ('0', 'Tidak', '') ORDER BY p.nama_lengkap ASC",
        BASE_GEULIS_SELECT
    );
    sqlx::query_as::<_, GeulisEmployeeRow>(&sql)
        .fetch_all(mysql)
        .await
        .map_err(|e| format!("Gagal membaca daftar pegawai bpomBandung: {}", e))
}

pub async fn upsert_synced_employee(
    pg: &PgPool,
    emp: &GeulisEmployeeRow,
) -> Result<(), sqlx::Error> {
    let full_name = emp.formatted_full_name();
    sqlx::query(
        "INSERT INTO synced_employees (
            geulis_pegawai_id, geulis_user_id, nip, email, full_name,
            jabatan, unit_kerja, pangkat_golongan, jenis_pegawai, kedudukan,
            is_active, synced_at
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
         ON CONFLICT (geulis_pegawai_id) DO UPDATE SET
            geulis_user_id = COALESCE(EXCLUDED.geulis_user_id, synced_employees.geulis_user_id),
            nip = EXCLUDED.nip,
            email = EXCLUDED.email,
            full_name = EXCLUDED.full_name,
            jabatan = EXCLUDED.jabatan,
            unit_kerja = EXCLUDED.unit_kerja,
            pangkat_golongan = EXCLUDED.pangkat_golongan,
            jenis_pegawai = EXCLUDED.jenis_pegawai,
            kedudukan = EXCLUDED.kedudukan,
            is_active = EXCLUDED.is_active,
            synced_at = NOW()",
    )
    .bind(emp.id_pegawai)
    .bind(emp.id_internal_users)
    .bind(emp.nip.trim())
    .bind(emp.email.trim())
    .bind(full_name)
    .bind(emp.jabatan.trim())
    .bind(emp.unit_kerja.trim())
    .bind(emp.pangkat_golongan.trim())
    .bind(emp.jenis_pegawai.trim())
    .bind(emp.kedudukan.trim())
    .bind(emp.is_active())
    .execute(pg)
    .await?;
    Ok(())
}

#[post("/api/employees/sync")]
pub async fn sync_employees(
    pg_pool: &State<PgPool>,
    mysql_pool: &State<Option<MySqlPool>>,
    admin: AdminGuard,
) -> Result<Json<SyncSummaryDto>, (Status, Json<ApiError>)> {
    let Some(mysql) = mysql_pool.inner().as_ref() else {
        return Err((
            Status::ServiceUnavailable,
            Json(ApiError {
                message: "Koneksi database MySQL bpomBandung belum dikonfigurasi atau tidak tersedia (BPOM_MYSQL_URL)".to_string(),
            }),
        ));
    };

    let employees = fetch_all_geulis_employees(mysql).await.map_err(|e| {
        (
            Status::BadGateway,
            Json(ApiError { message: e }),
        )
    })?;

    let total_fetched = employees.len();
    let mut synced_employees = 0usize;
    let mut updated_users = 0usize;

    for emp in &employees {
        if upsert_synced_employee(pg_pool.inner(), emp).await.is_ok() {
            synced_employees += 1;
        }

        let full_name = emp.formatted_full_name();
        let res = sqlx::query(
            "UPDATE users
             SET full_name = $1,
                 nip = CASE WHEN $2 <> '' THEN $2 ELSE nip END,
                 position_title = CASE WHEN $3 <> '' THEN $3 ELSE position_title END,
                 unit_kerja = CASE WHEN $4 <> '' THEN $4 ELSE unit_kerja END,
                 geulis_pegawai_id = COALESCE(geulis_pegawai_id, $5),
                 geulis_user_id = COALESCE(geulis_user_id, $6),
                 last_synced_at = NOW(),
                 updated_at = NOW()
             WHERE geulis_pegawai_id = $5
                OR ($6 IS NOT NULL AND geulis_user_id = $6)
                OR ($7 <> '' AND LOWER(email) = LOWER($7))",
        )
        .bind(&full_name)
        .bind(emp.nip.trim())
        .bind(emp.jabatan.trim())
        .bind(emp.unit_kerja.trim())
        .bind(emp.id_pegawai)
        .bind(emp.id_internal_users)
        .bind(emp.email.trim())
        .execute(pg_pool.inner())
        .await;

        if let Ok(done) = res {
            updated_users += done.rows_affected() as usize;
        }
    }

    log_audit(
        pg_pool.inner(),
        Some(admin.0.id),
        &admin.0.username,
        "SYNC_EMPLOYEES_GEULIS",
        "synced_employees",
        None,
        json!({
            "total_fetched": total_fetched,
            "synced_employees": synced_employees,
            "updated_users": updated_users,
        }),
    )
    .await;

    Ok(Json(SyncSummaryDto {
        total_fetched,
        synced_employees,
        updated_users,
    }))
}

#[derive(FromRow)]
struct SyncedEmployeeJoinRow {
    pub id: Uuid,
    pub geulis_pegawai_id: i64,
    pub geulis_user_id: Option<i64>,
    pub nip: String,
    pub email: String,
    pub full_name: String,
    pub jabatan: String,
    pub unit_kerja: String,
    pub pangkat_golongan: String,
    pub jenis_pegawai: String,
    pub kedudukan: String,
    pub is_active: bool,
    pub synced_at: DateTime<Utc>,
    pub linked_user_id: Option<Uuid>,
    pub linked_role: Option<String>,
}

#[get("/api/employees")]
pub async fn list_employees(
    pg_pool: &State<PgPool>,
    _auth: AuthUser,
) -> Result<Json<Vec<SyncedEmployeeDto>>, (Status, Json<ApiError>)> {
    let rows = sqlx::query_as::<_, SyncedEmployeeJoinRow>(
        "SELECT
            se.id, se.geulis_pegawai_id, se.geulis_user_id, se.nip, se.email,
            se.full_name, se.jabatan, se.unit_kerja, se.pangkat_golongan,
            se.jenis_pegawai, se.kedudukan, se.is_active, se.synced_at,
            u.id AS linked_user_id,
            u.role AS linked_role
         FROM synced_employees se
         LEFT JOIN LATERAL (
            SELECT id, role FROM users u
            WHERE u.geulis_pegawai_id = se.geulis_pegawai_id
               OR (se.geulis_user_id IS NOT NULL AND u.geulis_user_id = se.geulis_user_id)
               OR (se.email <> '' AND LOWER(u.email) = LOWER(se.email))
            LIMIT 1
         ) u ON TRUE
         ORDER BY se.full_name ASC",
    )
    .fetch_all(pg_pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let list = rows
        .into_iter()
        .map(|r| SyncedEmployeeDto {
            id: r.id,
            geulis_pegawai_id: r.geulis_pegawai_id,
            geulis_user_id: r.geulis_user_id,
            nip: r.nip,
            email: r.email,
            full_name: r.full_name,
            jabatan: r.jabatan,
            unit_kerja: r.unit_kerja,
            pangkat_golongan: r.pangkat_golongan,
            jenis_pegawai: r.jenis_pegawai,
            kedudukan: r.kedudukan,
            is_active: r.is_active,
            synced_at: r.synced_at,
            linked_user_id: r.linked_user_id,
            linked_role: r.linked_role.as_deref().and_then(UserRole::from_str),
        })
        .collect();

    Ok(Json(list))
}

#[derive(FromRow)]
struct SyncedEmployeeRecord {
    pub id: Uuid,
    pub geulis_pegawai_id: i64,
    pub geulis_user_id: Option<i64>,
    pub nip: String,
    pub email: String,
    pub full_name: String,
    pub jabatan: String,
    pub unit_kerja: String,
}

#[post("/api/employees/<id>/provision", data = "<req>")]
pub async fn provision_employee(
    pg_pool: &State<PgPool>,
    admin: AdminGuard,
    id: &str,
    req: Json<ProvisionEmployeeRequest>,
) -> Result<Json<UserDto>, (Status, Json<ApiError>)> {
    let emp_id = Uuid::parse_str(id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID pegawai tidak valid".to_string(),
            }),
        )
    })?;

    let emp = sqlx::query_as::<_, SyncedEmployeeRecord>(
        "SELECT id, geulis_pegawai_id, geulis_user_id, nip, email, full_name, jabatan, unit_kerja
         FROM synced_employees WHERE id = $1",
    )
    .bind(emp_id)
    .fetch_optional(pg_pool.inner())
    .await
    .map_err(crate::db::internal_error)?
    .ok_or_else(|| {
        (
            Status::NotFound,
            Json(ApiError {
                message: "Data pegawai tidak ditemukan".to_string(),
            }),
        )
    })?;

    if emp.email.trim().is_empty() && emp.nip.trim().is_empty() {
        return Err((
            Status::BadRequest,
            Json(ApiError {
                message: "Pegawai tidak memiliki email maupun NIP untuk provisioning akun".to_string(),
            }),
        ));
    }

    let existing = sqlx::query_as::<_, crate::routes::auth::UserRow>(
        "SELECT id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at
         FROM users
         WHERE geulis_pegawai_id = $1
            OR ($2 IS NOT NULL AND geulis_user_id = $2)
            OR ($3 <> '' AND LOWER(email) = LOWER($3))
         LIMIT 1",
    )
    .bind(emp.geulis_pegawai_id)
    .bind(emp.geulis_user_id)
    .bind(emp.email.trim())
    .fetch_optional(pg_pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let user_row = if let Some(u) = existing {
        sqlx::query_as::<_, crate::routes::auth::UserRow>(
            "UPDATE users
             SET full_name = $1,
                 nip = CASE WHEN $2 <> '' THEN $2 ELSE nip END,
                 position_title = CASE WHEN $3 <> '' THEN $3 ELSE position_title END,
                 unit_kerja = CASE WHEN $4 <> '' THEN $4 ELSE unit_kerja END,
                 geulis_pegawai_id = COALESCE(geulis_pegawai_id, $5),
                 geulis_user_id = COALESCE(geulis_user_id, $6),
                 role = $7,
                 is_active = TRUE,
                 last_synced_at = NOW(),
                 updated_at = NOW()
             WHERE id = $8
             RETURNING id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at",
        )
        .bind(&emp.full_name)
        .bind(emp.nip.trim())
        .bind(emp.jabatan.trim())
        .bind(emp.unit_kerja.trim())
        .bind(emp.geulis_pegawai_id)
        .bind(emp.geulis_user_id)
        .bind(req.role.as_str())
        .bind(u.id)
        .fetch_one(pg_pool.inner())
        .await
        .map_err(crate::db::internal_error)?
    } else {
        let base_username = if !emp.email.trim().is_empty() {
            emp.email
                .split('@')
                .next()
                .unwrap_or("pegawai")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
                .take(48)
                .collect::<String>()
        } else {
            emp.nip.trim().to_string()
        };
        let username = format!("{}_{}", base_username, emp.geulis_pegawai_id);
        let email = if emp.email.trim().is_empty() {
            format!("{}@bbpombandung.local", emp.geulis_pegawai_id)
        } else {
            emp.email.trim().to_string()
        };
        let random_pw = Uuid::new_v4().to_string();
        let pw_hash = hash_password(&random_pw).map_err(|e| {
            (
                Status::InternalServerError,
                Json(ApiError { message: e }),
            )
        })?;

        sqlx::query_as::<_, crate::routes::auth::UserRow>(
            "INSERT INTO users (
                username, email, full_name, nip, position_title, unit_kerja,
                role, password_hash, auth_source, geulis_user_id, geulis_pegawai_id, last_synced_at
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'sso', $9, $10, NOW())
             RETURNING id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at",
        )
        .bind(username)
        .bind(email)
        .bind(&emp.full_name)
        .bind(emp.nip.trim())
        .bind(emp.jabatan.trim())
        .bind(emp.unit_kerja.trim())
        .bind(req.role.as_str())
        .bind(pw_hash)
        .bind(emp.geulis_user_id)
        .bind(emp.geulis_pegawai_id)
        .fetch_one(pg_pool.inner())
        .await
        .map_err(crate::db::internal_error)?
    };

    let dto = user_row.into_dto();
    log_audit(
        pg_pool.inner(),
        Some(admin.0.id),
        &admin.0.username,
        "PROVISION_EMPLOYEE_SSO",
        "user",
        Some(&dto.id.to_string()),
        json!({ "employee_id": emp.id, "role": dto.role.as_str() }),
    )
    .await;

    Ok(Json(dto))
}
