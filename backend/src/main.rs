mod auth;
mod db;
mod routes;
mod seed;

use dotenvy::dotenv;
use rocket::fairing::{Fairing, Info, Kind};
use rocket::http::{Header, Method, Status};
use rocket::{options, routes, Request, Response};
use sqlx::mysql::MySqlPoolOptions;
use sqlx::postgres::PgPoolOptions;
use std::env;

pub struct Cors;

#[rocket::async_trait]
impl Fairing for Cors {
    fn info(&self) -> Info {
        Info {
            name: "CORS Fairing",
            kind: Kind::Response,
        }
    }

    async fn on_response<'r>(&self, request: &'r Request<'_>, response: &mut Response<'r>) {
        let origin = request.headers().get_one("Origin").unwrap_or("");
        let allow_origin = match origin {
            "https://www.bpombandung.services" | "https://bpombandung.services" => origin.to_string(),
            _ => env::var("CORS_ORIGIN")
                .unwrap_or_else(|_| "https://www.bpombandung.services".to_string()),
        };
        response.set_header(Header::new("Access-Control-Allow-Origin", allow_origin));
        response.set_header(Header::new(
            "Access-Control-Allow-Methods",
            "GET, POST, PUT, PATCH, DELETE, OPTIONS",
        ));
        response.set_header(Header::new(
            "Access-Control-Allow-Headers",
            "Content-Type, Authorization",
        ));
        response.set_header(Header::new("X-Content-Type-Options", "nosniff"));
        response.set_header(Header::new("X-Frame-Options", "SAMEORIGIN"));
        if request.method() == Method::Options {
            response.set_status(Status::NoContent);
        }
    }
}

#[options("/<_..>")]
fn all_options() -> Status {
    Status::NoContent
}

#[rocket::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dee@localhost:5432/sobat_k3".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("Gagal terhubung ke PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Gagal menjalankan migrasi PostgreSQL");

    seed::run_seed(&pool)
        .await
        .expect("Gagal menjalankan seed awal");

    let mysql_pool = match env::var("BPOM_MYSQL_URL") {
        Ok(url) if !url.trim().is_empty() => {
            match MySqlPoolOptions::new().max_connections(5).connect(&url).await {
                Ok(mp) => {
                    println!("Terhubung ke MySQL bpomBandung (read-only sync aktif).");
                    Some(mp)
                }
                Err(e) => {
                    eprintln!("Peringatan: Gagal terhubung ke MySQL bpomBandung: {}", e);
                    None
                }
            }
        }
        _ => {
            eprintln!("Info: BPOM_MYSQL_URL belum diatur; sinkronisasi pegawai Geulis nonaktif.");
            None
        }
    };

    let port: u16 = env::var("ROCKET_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8000);

    let address = env::var("ROCKET_ADDRESS").unwrap_or_else(|_| "127.0.0.1".to_string());

    use rocket::data::ToByteUnit;
    let figment = rocket::Config::figment()
        .merge(("port", port))
        .merge(("address", address))
        .merge(("limits", rocket::data::Limits::default().limit("file", 10.mebibytes())));

    let _rocket = rocket::custom(figment)
        .attach(Cors)
        .manage(pool)
        .manage(mysql_pool)
        .mount(
            "/",
            routes![
                all_options,
                routes::auth::login,
                routes::auth::sso_login,
                routes::auth::me,
                routes::sync_geulis::sync_employees,
                routes::sync_geulis::list_employees,
                routes::sync_geulis::provision_employee,
                routes::users::list_users,
                routes::users::create_user,
                routes::users::update_user,
                routes::users::reset_password,
                routes::users::delete_user,
                routes::users::list_audit_logs,
                routes::periods::list_periods,
                routes::periods::create_period,
                routes::periods::update_period,
                routes::periods::sign_period,
                routes::work_hours::get_work_hours,
                routes::work_hours::update_work_hours_month,
                routes::programs::list_programs,
                routes::programs::create_program,
                routes::programs::update_program,
                routes::programs::update_program_month,
                routes::programs::delete_program,
                routes::programs::upload_evidence,
                routes::programs::download_evidence,
                routes::lagging::list_lagging,
                routes::lagging::update_lagging_meta,
                routes::lagging::update_lagging_month,
                routes::export::get_dashboard,
                routes::export::export_xlsx,
                routes::hiradc::list_hiradc,
                routes::hiradc::create_hiradc,
                routes::hiradc::update_hiradc,
                routes::hiradc::verify_hiradc,
                routes::hiradc::delete_hiradc,
                routes::hiradc::export_hiradc_xlsx,
            ],
        )
        .launch()
        .await?;

    Ok(())
}
