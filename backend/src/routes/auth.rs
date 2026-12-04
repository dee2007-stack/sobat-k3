use crate::auth::{create_jwt, decode_geulis_sso_jwt, hash_password, verify_password, AuthUser};
use crate::db::log_audit;
use crate::routes::sync_geulis::{fetch_single_geulis_employee, upsert_synced_employee};
use chrono::{DateTime, Utc};
use rocket::http::Status;
use rocket::serde::json::Json;
use rocket::{get, post, State};
use serde_json::json;
use shared::models::{ApiError, LoginRequest, LoginResponse, SsoLoginRequest, UserDto, UserRole};
use sqlx::{FromRow, MySqlPool, PgPool};
use uuid::Uuid;

#[derive(FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub full_name: String,
    pub nip: String,
    pub position_title: String,
    pub unit_kerja: String,
    pub auth_source: String,
    pub geulis_pegawai_id: Option<i64>,
    pub role: String,
    pub password_hash: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl UserRow {
    pub fn into_dto(self) -> UserDto {
        UserDto {
            id: self.id,
            username: self.username,
            email: self.email,
            full_name: self.full_name,
            nip: self.nip,
            position_title: self.position_title,
            unit_kerja: self.unit_kerja,
            auth_source: self.auth_source,
            geulis_pegawai_id: self.geulis_pegawai_id,
            role: UserRole::from_str(&self.role).unwrap_or(UserRole::AnggotaTimK3),
            is_active: self.is_active,
            created_at: self.created_at,
        }
    }
}

#[post("/api/auth/login", data = "<req>")]
pub async fn login(
    pool: &State<PgPool>,
    req: Json<LoginRequest>,
) -> Result<Json<LoginResponse>, (Status, Json<ApiError>)> {
    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at
         FROM users WHERE username = $1 OR email = $1",
    )
    .bind(req.username.trim())
    .fetch_optional(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let Some(user) = row else {
        return Err((
            Status::Unauthorized,
            Json(ApiError {
                message: "Username atau password salah".to_string(),
            }),
        ));
    };

    if !user.is_active {
        return Err((
            Status::Forbidden,
            Json(ApiError {
                message: "Akun dinonaktifkan oleh Admin".to_string(),
            }),
        ));
    }

    if !verify_password(&req.password, &user.password_hash) {
        return Err((
            Status::Unauthorized,
            Json(ApiError {
                message: "Username atau password salah".to_string(),
            }),
        ));
    }

    let role = UserRole::from_str(&user.role).unwrap_or(UserRole::AnggotaTimK3);
    let token = create_jwt(user.id, &user.username, role).map_err(|e| {
        (
            Status::InternalServerError,
            Json(ApiError { message: e }),
        )
    })?;

    log_audit(
        pool.inner(),
        Some(user.id),
        &user.username,
        "LOGIN",
        "user",
        Some(&user.id.to_string()),
        json!({ "role": role.as_str() }),
    )
    .await;

    Ok(Json(LoginResponse {
        token,
        user: user.into_dto(),
    }))
}

#[post("/api/auth/sso", data = "<req>")]
pub async fn sso_login(
    pg_pool: &State<PgPool>,
    mysql_pool: &State<Option<MySqlPool>>,
    req: Json<SsoLoginRequest>,
) -> Result<Json<LoginResponse>, (Status, Json<ApiError>)> {
    let token_str = req.token.trim();
    if token_str.is_empty() {
        return Err((
            Status::BadRequest,
            Json(ApiError {
                message: "Token SSO tidak boleh kosong".to_string(),
            }),
        ));
    }

    let claims = decode_geulis_sso_jwt(token_str).map_err(|e| {
        (
            Status::Unauthorized,
            Json(ApiError { message: e }),
        )
    })?;

    let sso_email = claims.data.email.trim().to_string();
    let sso_uid = claims.data.id_internal_users;
    let sso_pid = claims.data.id_pegawai;

    let mut full_name = claims.data.nama_lengkap.trim().to_string();
    let mut nip = claims.data.nip.trim().to_string();
    let mut position_title = String::new();
    let mut unit_kerja = String::new();
    let mut resolved_pid = sso_pid;
    let mut resolved_uid = sso_uid;
    let mut resolved_email = sso_email.clone();

    if let Some(mysql) = mysql_pool.inner().as_ref() {
        if let Ok(Some(emp)) = fetch_single_geulis_employee(mysql, sso_uid, sso_pid, &sso_email).await {
            let _ = upsert_synced_employee(pg_pool.inner(), &emp).await;
            full_name = emp.formatted_full_name();
            if !emp.nip.trim().is_empty() {
                nip = emp.nip.trim().to_string();
            }
            if !emp.jabatan.trim().is_empty() {
                position_title = emp.jabatan.trim().to_string();
            }
            if !emp.unit_kerja.trim().is_empty() {
                unit_kerja = emp.unit_kerja.trim().to_string();
            }
            if !emp.email.trim().is_empty() {
                resolved_email = emp.email.trim().to_string();
            }
            resolved_pid = Some(emp.id_pegawai);
            if emp.id_internal_users.is_some() {
                resolved_uid = emp.id_internal_users;
            }
        }
    }

    if resolved_email.is_empty() && resolved_uid.is_none() && resolved_pid.is_none() {
        return Err((
            Status::Unauthorized,
            Json(ApiError {
                message: "Identitas pengguna pada token SSO Geulis tidak lengkap".to_string(),
            }),
        ));
    }

    let existing = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at
         FROM users
         WHERE ($1 IS NOT NULL AND geulis_pegawai_id = $1)
            OR ($2 IS NOT NULL AND geulis_user_id = $2)
            OR ($3 <> '' AND LOWER(email) = LOWER($3))
         LIMIT 1",
    )
    .bind(resolved_pid)
    .bind(resolved_uid)
    .bind(&resolved_email)
    .fetch_optional(pg_pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let user = if let Some(u) = existing {
        if !u.is_active {
            return Err((
                Status::Forbidden,
                Json(ApiError {
                    message: "Akun Sobat K3 Anda dinonaktifkan oleh Admin".to_string(),
                }),
            ));
        }

        sqlx::query_as::<_, UserRow>(
            "UPDATE users
             SET full_name = CASE WHEN $1 <> '' THEN $1 ELSE full_name END,
                 nip = CASE WHEN $2 <> '' THEN $2 ELSE nip END,
                 position_title = CASE WHEN $3 <> '' THEN $3 ELSE position_title END,
                 unit_kerja = CASE WHEN $4 <> '' THEN $4 ELSE unit_kerja END,
                 email = CASE WHEN $5 <> '' THEN $5 ELSE email END,
                 geulis_pegawai_id = COALESCE(geulis_pegawai_id, $6),
                 geulis_user_id = COALESCE(geulis_user_id, $7),
                 auth_source = 'sso',
                 last_synced_at = NOW(),
                 updated_at = NOW()
             WHERE id = $8
             RETURNING id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at",
        )
        .bind(&full_name)
        .bind(&nip)
        .bind(&position_title)
        .bind(&unit_kerja)
        .bind(&resolved_email)
        .bind(resolved_pid)
        .bind(resolved_uid)
        .bind(u.id)
        .fetch_one(pg_pool.inner())
        .await
        .map_err(crate::db::internal_error)?
    } else {
        let base_username = if !resolved_email.is_empty() {
            resolved_email
                .split('@')
                .next()
                .unwrap_or("sso_user")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.')
                .take(44)
                .collect::<String>()
        } else {
            "sso_user".to_string()
        };
        let suffix = resolved_pid
            .or(resolved_uid)
            .map(|v| v.to_string())
            .unwrap_or_else(|| Uuid::new_v4().simple().to_string()[..8].to_string());
        let username = format!("{}_{}", base_username, suffix);
        let final_email = if resolved_email.is_empty() {
            format!("{}@bbpombandung.local", suffix)
        } else {
            resolved_email.clone()
        };
        let final_name = if full_name.is_empty() {
            username.clone()
        } else {
            full_name.clone()
        };

        let pw_hash = hash_password(&Uuid::new_v4().to_string()).map_err(|e| {
            (
                Status::InternalServerError,
                Json(ApiError { message: e }),
            )
        })?;

        sqlx::query_as::<_, UserRow>(
            "INSERT INTO users (
                username, email, full_name, nip, position_title, unit_kerja,
                role, password_hash, auth_source, geulis_user_id, geulis_pegawai_id, last_synced_at
             )
             VALUES ($1, $2, $3, $4, $5, $6, 'anggota_tim_k3', $7, 'sso', $8, $9, NOW())
             RETURNING id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at",
        )
        .bind(username)
        .bind(final_email)
        .bind(final_name)
        .bind(&nip)
        .bind(&position_title)
        .bind(&unit_kerja)
        .bind(pw_hash)
        .bind(resolved_uid)
        .bind(resolved_pid)
        .fetch_one(pg_pool.inner())
        .await
        .map_err(crate::db::internal_error)?
    };

    let role = UserRole::from_str(&user.role).unwrap_or(UserRole::AnggotaTimK3);
    let token = create_jwt(user.id, &user.username, role).map_err(|e| {
        (
            Status::InternalServerError,
            Json(ApiError { message: e }),
        )
    })?;

    log_audit(
        pg_pool.inner(),
        Some(user.id),
        &user.username,
        "SSO_LOGIN",
        "user",
        Some(&user.id.to_string()),
        json!({ "role": role.as_str(), "geulis_pegawai_id": user.geulis_pegawai_id }),
    )
    .await;

    Ok(Json(LoginResponse {
        token,
        user: user.into_dto(),
    }))
}

#[get("/api/auth/me")]
pub async fn me(
    pool: &State<PgPool>,
    auth: AuthUser,
) -> Result<Json<UserDto>, (Status, Json<ApiError>)> {
    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, email, full_name, nip, position_title, unit_kerja, auth_source, geulis_pegawai_id, role, password_hash, is_active, created_at
         FROM users WHERE id = $1",
    )
    .bind(auth.id)
    .fetch_optional(pool.inner())
    .await
    .map_err(crate::db::internal_error)?;

    let Some(user) = row else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Pengguna tidak ditemukan".to_string(),
            }),
        ));
    };

    Ok(Json(user.into_dto()))
}
