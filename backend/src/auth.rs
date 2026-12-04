use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rocket::http::Status;
use rocket::request::{FromRequest, Outcome, Request};
use serde::{Deserialize, Deserializer, Serialize};
use shared::models::UserRole;
use std::env;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub username: String,
    pub role: String,
    pub exp: usize,
}

fn deserialize_opt_i64_flexible<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    match val {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => n
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("invalid i64 number"))
            .map(Some),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                trimmed
                    .parse::<i64>()
                    .map(Some)
                    .map_err(serde::de::Error::custom)
            }
        }
        _ => Err(serde::de::Error::custom("expected integer or numeric string")),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeulisSsoData {
    #[serde(default, deserialize_with = "deserialize_opt_i64_flexible")]
    pub id_internal_users: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_opt_i64_flexible")]
    pub id_pegawai: Option<i64>,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub nip: String,
    #[serde(default)]
    pub nama_lengkap: String,
    #[serde(default)]
    pub foto: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeulisSsoClaims {
    pub iss: String,
    pub aud: String,
    pub iat: usize,
    pub exp: usize,
    pub data: GeulisSsoData,
}

pub const GEULIS_SSO_ISSUER: &str = "https://bpombandung.services/geulis";
pub const GEULIS_SSO_AUDIENCE: &str = "https://bpombandung.services/sobat-k3";

pub fn decode_geulis_sso_jwt_with_secret(
    token: &str,
    secret: &str,
) -> Result<GeulisSsoClaims, String> {
    if secret.trim().is_empty() {
        return Err("Konfigurasi GEULIS_JWT_SECRET belum diatur".to_string());
    }
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[GEULIS_SSO_ISSUER]);
    validation.set_audience(&[GEULIS_SSO_AUDIENCE]);
    validation.validate_exp = true;
    validation.leeway = 15;

    decode::<GeulisSsoClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|d| d.claims)
    .map_err(|e| format!("Token SSO Geulis tidak valid: {}", e))
}

pub fn decode_geulis_sso_jwt(token: &str) -> Result<GeulisSsoClaims, String> {
    let secret = env::var("GEULIS_JWT_SECRET").unwrap_or_default();
    decode_geulis_sso_jwt_with_secret(token, &secret)
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Hash error: {}", e))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok()
}

fn jwt_secret() -> String {
    env::var("JWT_SECRET").unwrap_or_else(|_| {
        "sobat_k3_bbpom_bandung_super_secret_key_minimal_32_karakter_2027".to_string()
    })
}

pub fn create_jwt(user_id: Uuid, username: &str, role: UserRole) -> Result<String, String> {
    let expiration = (Utc::now() + Duration::hours(24)).timestamp() as usize;
    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        role: role.as_str().to_string(),
        exp: expiration,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(jwt_secret().as_bytes()),
    )
    .map_err(|e| format!("JWT encode error: {}", e))
}

pub fn decode_jwt(token: &str) -> Result<Claims, String> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(jwt_secret().as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| format!("JWT decode error: {}", e))
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
    pub role: UserRole,
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthUser {
    type Error = &'static str;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let auth_header = req.headers().get_one("Authorization");
        let token = match auth_header {
            Some(h) if h.starts_with("Bearer ") => &h[7..],
            _ => return Outcome::Error((Status::Unauthorized, "Token tidak ditemukan")),
        };

        let Ok(claims) = decode_jwt(token) else {
            return Outcome::Error((Status::Unauthorized, "Token tidak valid atau kedaluwarsa"));
        };

        let Ok(id) = Uuid::parse_str(&claims.sub) else {
            return Outcome::Error((Status::Unauthorized, "User ID tidak valid"));
        };

        let Some(role) = UserRole::from_str(&claims.role) else {
            return Outcome::Error((Status::Unauthorized, "Role tidak valid"));
        };

        Outcome::Success(AuthUser {
            id,
            username: claims.username,
            role,
        })
    }
}

pub struct AdminGuard(pub AuthUser);

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AdminGuard {
    type Error = &'static str;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match AuthUser::from_request(req).await {
            Outcome::Success(user) if user.role.can_manage_users() => {
                Outcome::Success(AdminGuard(user))
            }
            Outcome::Success(_) => Outcome::Error((Status::Forbidden, "Khusus Admin")),
            Outcome::Error(e) => Outcome::Error(e),
            Outcome::Forward(f) => Outcome::Forward(f),
        }
    }
}

pub struct MasterGuard(pub AuthUser);

#[rocket::async_trait]
impl<'r> FromRequest<'r> for MasterGuard {
    type Error = &'static str;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match AuthUser::from_request(req).await {
            Outcome::Success(user) if user.role.can_manage_master() => {
                Outcome::Success(MasterGuard(user))
            }
            Outcome::Success(_) => {
                Outcome::Error((Status::Forbidden, "Memerlukan peran Admin/Ketua/Sekretaris K3"))
            }
            Outcome::Error(e) => Outcome::Error(e),
            Outcome::Forward(f) => Outcome::Forward(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sso_token(iss: &str, aud: &str, exp_offset_secs: i64, secret: &str) -> String {
        let now = Utc::now().timestamp();
        let claims = GeulisSsoClaims {
            iss: iss.to_string(),
            aud: aud.to_string(),
            iat: now as usize,
            exp: (now + exp_offset_secs) as usize,
            data: GeulisSsoData {
                id_internal_users: Some(42),
                id_pegawai: Some(108),
                email: "pegawai@pom.go.id".to_string(),
                nip: "199001012020121001".to_string(),
                nama_lengkap: "Budi Santoso".to_string(),
                foto: "".to_string(),
            },
        };
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap()
    }

    #[test]
    fn test_geulis_sso_valid_token() {
        let secret = "test_secret_minimal_32_karakter_123456";
        let tok = make_sso_token(GEULIS_SSO_ISSUER, GEULIS_SSO_AUDIENCE, 300, secret);
        let decoded = decode_geulis_sso_jwt_with_secret(&tok, secret).expect("harus valid");
        assert_eq!(decoded.data.email, "pegawai@pom.go.id");
        assert_eq!(decoded.data.id_pegawai, Some(108));
    }

    #[test]
    fn test_geulis_sso_rejects_wrong_audience_and_expired() {
        let secret = "test_secret_minimal_32_karakter_123456";
        let wrong_aud = make_sso_token(GEULIS_SSO_ISSUER, "https://bpombandung.services/other", 300, secret);
        assert!(decode_geulis_sso_jwt_with_secret(&wrong_aud, secret).is_err());

        let expired = make_sso_token(GEULIS_SSO_ISSUER, GEULIS_SSO_AUDIENCE, -120, secret);
        assert!(decode_geulis_sso_jwt_with_secret(&expired, secret).is_err());
    }

    #[test]
    fn test_geulis_sso_accepts_string_ids_from_php() {
        let secret = "test_secret_minimal_32_karakter_123456";
        let now = Utc::now().timestamp();
        let payload = serde_json::json!({
            "iss": GEULIS_SSO_ISSUER,
            "aud": GEULIS_SSO_AUDIENCE,
            "iat": now,
            "exp": now + 300,
            "data": {
                "id_internal_users": "2",
                "id_pegawai": "108",
                "email": "yadi.cahyadi@pom.go.id",
                "nip": "199001012020121001",
                "nama_lengkap": "Yadi Cahyadi",
                "foto": ""
            }
        });
        let tok = encode(
            &Header::new(Algorithm::HS256),
            &payload,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap();
        let decoded = decode_geulis_sso_jwt_with_secret(&tok, secret).expect("harus valid");
        assert_eq!(decoded.data.id_internal_users, Some(2));
        assert_eq!(decoded.data.id_pegawai, Some(108));
    }
}
