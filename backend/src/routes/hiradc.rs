use crate::auth::AuthUser;
use crate::db::{ensure_period_unlocked, internal_error, log_audit};
use rocket::http::{ContentType, Header, Status};
use rocket::response::Responder;
use rocket::serde::json::Json;
use rocket::{delete, get, post, put, Request, Response, State};
use rust_xlsxwriter::{Format, Workbook};
use serde_json::json;
use shared::formulas::{calculate_hiradc_level, calculate_hiradc_tr};
use shared::models::{
    hiradc_fungsi_label, ApiError, HiradcItemDto, UpsertHiradcItemRequest,
};
use sqlx::{FromRow, PgPool};
use std::io::Cursor;
use uuid::Uuid;

#[derive(FromRow)]
struct HiradcRow {
    id: Uuid,
    period_id: Uuid,
    fungsi: String,
    bag: String,
    item_no: String,
    akt: String,
    frek: String,
    sub: String,
    bhy: String,
    fak: String,
    sbr: String,
    kk3: String,
    klain: String,
    dar: String,
    pk3: String,
    plain: String,
    p: Option<i32>,
    s: Option<i32>,
    elim: String,
    subs: String,
    rek: String,
    adm: String,
    apd: String,
    #[sqlx(rename = "ref")]
    ref_law: String,
    biaya: String,
    due: String,
    eff: String,
    pic: String,
    tamb: String,
    tsp: String,
    p2: Option<i32>,
    s2: Option<i32>,
    ket: String,
    usulan: bool,
    sort_order: i32,
}

impl HiradcRow {
    fn into_dto(self) -> HiradcItemDto {
        let tr = calculate_hiradc_tr(self.p, self.s);
        let lv = calculate_hiradc_level(tr).to_string();
        let tr2 = calculate_hiradc_tr(self.p2, self.s2);
        let lv2 = calculate_hiradc_level(tr2).to_string();
        HiradcItemDto {
            id: self.id,
            period_id: self.period_id,
            fungsi: self.fungsi,
            bag: self.bag,
            item_no: self.item_no,
            akt: self.akt,
            frek: self.frek,
            sub: self.sub,
            bhy: self.bhy,
            fak: self.fak,
            sbr: self.sbr,
            kk3: self.kk3,
            klain: self.klain,
            dar: self.dar,
            pk3: self.pk3,
            plain: self.plain,
            p: self.p,
            s: self.s,
            tr,
            lv,
            elim: self.elim,
            subs: self.subs,
            rek: self.rek,
            adm: self.adm,
            apd: self.apd,
            r#ref: self.ref_law,
            biaya: self.biaya,
            due: self.due,
            eff: self.eff,
            pic: self.pic,
            tamb: self.tamb,
            tsp: self.tsp,
            p2: self.p2,
            s2: self.s2,
            tr2,
            lv2,
            ket: self.ket,
            usulan: self.usulan,
            sort_order: self.sort_order,
        }
    }
}

fn validate_fungsi(fungsi: &str) -> Result<&'static str, (Status, Json<ApiError>)> {
    hiradc_fungsi_label(fungsi).ok_or_else(|| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "Fungsi/Bagian HIRADC tidak valid".to_string(),
            }),
        )
    })
}

fn validate_score(val: Option<i32>, field: &str) -> Result<Option<i32>, (Status, Json<ApiError>)> {
    match val {
        None => Ok(None),
        Some(v) if (1..=5).contains(&v) => Ok(Some(v)),
        Some(_) => Err((
            Status::BadRequest,
            Json(ApiError {
                message: format!("Nilai {} harus antara 1 sampai 5", field),
            }),
        )),
    }
}

fn validate_request(req: &UpsertHiradcItemRequest) -> Result<(), (Status, Json<ApiError>)> {
    validate_score(req.p, "P (Kemungkinan awal)")?;
    validate_score(req.s, "S (Keparahan awal)")?;
    validate_score(req.p2, "P sisa")?;
    validate_score(req.s2, "S sisa")?;
    Ok(())
}

const SELECT_COLS: &str = "id, period_id, fungsi, bag, item_no, akt, frek, sub, bhy, fak, sbr,
    kk3, klain, dar, pk3, plain, p, s, elim, subs, rek, adm, apd,
    ref, biaya, due, eff, pic, tamb, tsp, p2, s2, ket, usulan, sort_order";

#[get("/api/periods/<period_id>/hiradc/<fungsi>")]
pub async fn list_hiradc(
    pool: &State<PgPool>,
    _auth: AuthUser,
    period_id: String,
    fungsi: String,
) -> Result<Json<Vec<HiradcItemDto>>, (Status, Json<ApiError>)> {
    validate_fungsi(&fungsi)?;
    let pid = Uuid::parse_str(&period_id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID periode tidak valid".to_string(),
            }),
        )
    })?;

    let sql = format!(
        "SELECT {} FROM hiradc_items WHERE period_id = $1 AND fungsi = $2 ORDER BY sort_order ASC, created_at ASC",
        SELECT_COLS
    );
    let rows = sqlx::query_as::<_, HiradcRow>(&sql)
        .bind(pid)
        .bind(&fungsi)
        .fetch_all(pool.inner())
        .await
        .map_err(internal_error)?;

    Ok(Json(rows.into_iter().map(HiradcRow::into_dto).collect()))
}

#[post("/api/periods/<period_id>/hiradc/<fungsi>", data = "<req>")]
pub async fn create_hiradc(
    pool: &State<PgPool>,
    auth: AuthUser,
    period_id: String,
    fungsi: String,
    req: Json<UpsertHiradcItemRequest>,
) -> Result<Json<HiradcItemDto>, (Status, Json<ApiError>)> {
    validate_fungsi(&fungsi)?;
    validate_request(&req)?;
    let pid = Uuid::parse_str(&period_id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID periode tidak valid".to_string(),
            }),
        )
    })?;
    ensure_period_unlocked(pool.inner(), pid).await?;

    let sort_order = if req.sort_order > 0 {
        req.sort_order
    } else {
        let max_order: (Option<i32>,) = sqlx::query_as(
            "SELECT MAX(sort_order) FROM hiradc_items WHERE period_id = $1 AND fungsi = $2",
        )
        .bind(pid)
        .bind(&fungsi)
        .fetch_one(pool.inner())
        .await
        .map_err(internal_error)?;
        max_order.0.unwrap_or(0) + 1
    };

    let sql = format!(
        "INSERT INTO hiradc_items (
            period_id, fungsi, bag, item_no, akt, frek, sub, bhy, fak, sbr,
            kk3, klain, dar, pk3, plain, p, s, elim, subs, rek, adm, apd,
            ref, biaya, due, eff, pic, tamb, tsp, p2, s2, ket, usulan, sort_order
         ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
            $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22,
            $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33, $34
         ) RETURNING {}",
        SELECT_COLS
    );

    let row = sqlx::query_as::<_, HiradcRow>(&sql)
        .bind(pid)
        .bind(&fungsi)
        .bind(req.bag.trim())
        .bind(req.item_no.trim())
        .bind(&req.akt)
        .bind(&req.frek)
        .bind(&req.sub)
        .bind(&req.bhy)
        .bind(&req.fak)
        .bind(&req.sbr)
        .bind(&req.kk3)
        .bind(&req.klain)
        .bind(&req.dar)
        .bind(&req.pk3)
        .bind(&req.plain)
        .bind(req.p)
        .bind(req.s)
        .bind(&req.elim)
        .bind(&req.subs)
        .bind(&req.rek)
        .bind(&req.adm)
        .bind(&req.apd)
        .bind(&req.r#ref)
        .bind(&req.biaya)
        .bind(&req.due)
        .bind(&req.eff)
        .bind(&req.pic)
        .bind(&req.tamb)
        .bind(&req.tsp)
        .bind(req.p2)
        .bind(req.s2)
        .bind(&req.ket)
        .bind(req.usulan)
        .bind(sort_order)
        .fetch_one(pool.inner())
        .await
        .map_err(internal_error)?;

    log_audit(
        pool.inner(),
        Some(auth.id),
        &auth.username,
        "CREATE",
        "hiradc_item",
        Some(&row.id.to_string()),
        json!({ "fungsi": fungsi, "akt": row.akt, "sub": row.sub }),
    )
    .await;

    Ok(Json(row.into_dto()))
}

#[put("/api/hiradc/<id>", data = "<req>")]
pub async fn update_hiradc(
    pool: &State<PgPool>,
    auth: AuthUser,
    id: String,
    req: Json<UpsertHiradcItemRequest>,
) -> Result<Json<HiradcItemDto>, (Status, Json<ApiError>)> {
    validate_request(&req)?;
    let item_id = Uuid::parse_str(&id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID HIRADC tidak valid".to_string(),
            }),
        )
    })?;

    let existing: Option<(Uuid,)> =
        sqlx::query_as("SELECT period_id FROM hiradc_items WHERE id = $1")
            .bind(item_id)
            .fetch_optional(pool.inner())
            .await
            .map_err(internal_error)?;

    let Some((period_id,)) = existing else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Data HIRADC tidak ditemukan".to_string(),
            }),
        ));
    };

    ensure_period_unlocked(pool.inner(), period_id).await?;

    let sql = format!(
        "UPDATE hiradc_items SET
            bag = $1, item_no = $2, akt = $3, frek = $4, sub = $5, bhy = $6, fak = $7, sbr = $8,
            kk3 = $9, klain = $10, dar = $11, pk3 = $12, plain = $13, p = $14, s = $15,
            elim = $16, subs = $17, rek = $18, adm = $19, apd = $20, ref = $21,
            biaya = $22, due = $23, eff = $24, pic = $25, tamb = $26, tsp = $27,
            p2 = $28, s2 = $29, ket = $30, usulan = $31, sort_order = $32, updated_at = NOW()
         WHERE id = $33
         RETURNING {}",
        SELECT_COLS
    );

    let row = sqlx::query_as::<_, HiradcRow>(&sql)
        .bind(req.bag.trim())
        .bind(req.item_no.trim())
        .bind(&req.akt)
        .bind(&req.frek)
        .bind(&req.sub)
        .bind(&req.bhy)
        .bind(&req.fak)
        .bind(&req.sbr)
        .bind(&req.kk3)
        .bind(&req.klain)
        .bind(&req.dar)
        .bind(&req.pk3)
        .bind(&req.plain)
        .bind(req.p)
        .bind(req.s)
        .bind(&req.elim)
        .bind(&req.subs)
        .bind(&req.rek)
        .bind(&req.adm)
        .bind(&req.apd)
        .bind(&req.r#ref)
        .bind(&req.biaya)
        .bind(&req.due)
        .bind(&req.eff)
        .bind(&req.pic)
        .bind(&req.tamb)
        .bind(&req.tsp)
        .bind(req.p2)
        .bind(req.s2)
        .bind(&req.ket)
        .bind(req.usulan)
        .bind(req.sort_order)
        .bind(item_id)
        .fetch_one(pool.inner())
        .await
        .map_err(internal_error)?;

    log_audit(
        pool.inner(),
        Some(auth.id),
        &auth.username,
        "UPDATE",
        "hiradc_item",
        Some(&item_id.to_string()),
        json!({ "fungsi": row.fungsi, "sub": row.sub }),
    )
    .await;

    Ok(Json(row.into_dto()))
}

#[post("/api/hiradc/<id>/verify")]
pub async fn verify_hiradc(
    pool: &State<PgPool>,
    auth: AuthUser,
    id: String,
) -> Result<Json<HiradcItemDto>, (Status, Json<ApiError>)> {
    let item_id = Uuid::parse_str(&id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID HIRADC tidak valid".to_string(),
            }),
        )
    })?;

    let existing: Option<(Uuid,)> =
        sqlx::query_as("SELECT period_id FROM hiradc_items WHERE id = $1")
            .bind(item_id)
            .fetch_optional(pool.inner())
            .await
            .map_err(internal_error)?;

    let Some((period_id,)) = existing else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Data HIRADC tidak ditemukan".to_string(),
            }),
        ));
    };

    ensure_period_unlocked(pool.inner(), period_id).await?;

    let sql = format!(
        "UPDATE hiradc_items SET usulan = FALSE, updated_at = NOW() WHERE id = $1 RETURNING {}",
        SELECT_COLS
    );
    let row = sqlx::query_as::<_, HiradcRow>(&sql)
        .bind(item_id)
        .fetch_one(pool.inner())
        .await
        .map_err(internal_error)?;

    log_audit(
        pool.inner(),
        Some(auth.id),
        &auth.username,
        "VERIFY",
        "hiradc_item",
        Some(&item_id.to_string()),
        json!({ "fungsi": row.fungsi, "sub": row.sub }),
    )
    .await;

    Ok(Json(row.into_dto()))
}

#[delete("/api/hiradc/<id>")]
pub async fn delete_hiradc(
    pool: &State<PgPool>,
    auth: AuthUser,
    id: String,
) -> Result<Status, (Status, Json<ApiError>)> {
    let item_id = Uuid::parse_str(&id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID HIRADC tidak valid".to_string(),
            }),
        )
    })?;

    let existing: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT period_id, fungsi, sub FROM hiradc_items WHERE id = $1")
            .bind(item_id)
            .fetch_optional(pool.inner())
            .await
            .map_err(internal_error)?;

    let Some((period_id, fungsi, sub)) = existing else {
        return Err((
            Status::NotFound,
            Json(ApiError {
                message: "Data HIRADC tidak ditemukan".to_string(),
            }),
        ));
    };

    ensure_period_unlocked(pool.inner(), period_id).await?;

    sqlx::query("DELETE FROM hiradc_items WHERE id = $1")
        .bind(item_id)
        .execute(pool.inner())
        .await
        .map_err(internal_error)?;

    log_audit(
        pool.inner(),
        Some(auth.id),
        &auth.username,
        "DELETE",
        "hiradc_item",
        Some(&item_id.to_string()),
        json!({ "fungsi": fungsi, "sub": sub }),
    )
    .await;

    Ok(Status::NoContent)
}

pub struct XlsxFile {
    pub data: Vec<u8>,
    pub filename: String,
}

impl<'r> Responder<'r, 'static> for XlsxFile {
    fn respond_to(self, _: &'r Request<'_>) -> rocket::response::Result<'static> {
        Response::build()
            .header(ContentType::new(
                "application",
                "vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ))
            .header(Header::new(
                "Content-Disposition",
                format!("attachment; filename=\"{}\"", self.filename),
            ))
            .sized_body(self.data.len(), Cursor::new(self.data))
            .ok()
    }
}

#[get("/api/periods/<period_id>/hiradc/<fungsi>/export/xlsx")]
pub async fn export_hiradc_xlsx(
    pool: &State<PgPool>,
    _auth: AuthUser,
    period_id: String,
    fungsi: String,
) -> Result<XlsxFile, (Status, Json<ApiError>)> {
    let label = validate_fungsi(&fungsi)?;
    let pid = Uuid::parse_str(&period_id).map_err(|_| {
        (
            Status::BadRequest,
            Json(ApiError {
                message: "ID periode tidak valid".to_string(),
            }),
        )
    })?;

    let year_row: Option<(i32,)> =
        sqlx::query_as("SELECT year FROM document_periods WHERE id = $1")
            .bind(pid)
            .fetch_optional(pool.inner())
            .await
            .map_err(internal_error)?;
    let year = year_row.map(|r| r.0).unwrap_or(2026);

    let sql = format!(
        "SELECT {} FROM hiradc_items WHERE period_id = $1 AND fungsi = $2 ORDER BY sort_order ASC, created_at ASC",
        SELECT_COLS
    );
    let rows = sqlx::query_as::<_, HiradcRow>(&sql)
        .bind(pid)
        .bind(&fungsi)
        .fetch_all(pool.inner())
        .await
        .map_err(internal_error)?;

    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("HIRADC").map_err(internal_error)?;

    let hdr_fmt = Format::new().set_bold();
    let headers = [
        "No",
        "Bagian/Tim",
        "Aktivitas Utama",
        "Frekuensi",
        "Sub-aktivitas",
        "Bahaya & Risiko",
        "Faktor Bahaya",
        "Sumber Bahaya",
        "Kategori K3",
        "Kategori Lainnya",
        "Kondisi Darurat",
        "Peluang K3",
        "Peluang Lainnya",
        "P Awal",
        "S Awal",
        "TR Awal",
        "Tingkat Awal",
        "Eliminasi",
        "Substitusi",
        "Rekayasa",
        "Administrasi",
        "APD",
        "Referensi Peraturan",
        "Estimasi Biaya",
        "Tenggat",
        "Tanggal Efektif",
        "PIC",
        "Tambahan Pengendalian",
        "Program HSE (TSP)",
        "P Sisa",
        "S Sisa",
        "TR Sisa",
        "Tingkat Sisa",
        "Keterangan Penurunan",
        "Nilai Usulan",
    ];

    for (col, h) in headers.iter().enumerate() {
        ws.write_string_with_format(0, col as u16, *h, &hdr_fmt)
            .map_err(internal_error)?;
    }

    for (idx, row) in rows.into_iter().enumerate() {
        let dto = row.into_dto();
        let r = (idx + 1) as u32;
        let vals: Vec<String> = vec![
            dto.item_no,
            dto.bag,
            dto.akt,
            dto.frek,
            dto.sub,
            dto.bhy,
            dto.fak,
            dto.sbr,
            dto.kk3,
            dto.klain,
            dto.dar,
            dto.pk3,
            dto.plain,
            dto.p.map(|v| v.to_string()).unwrap_or_default(),
            dto.s.map(|v| v.to_string()).unwrap_or_default(),
            dto.tr.map(|v| v.to_string()).unwrap_or_default(),
            dto.lv,
            dto.elim,
            dto.subs,
            dto.rek,
            dto.adm,
            dto.apd,
            dto.r#ref,
            dto.biaya,
            dto.due,
            dto.eff,
            dto.pic,
            dto.tamb,
            dto.tsp,
            dto.p2.map(|v| v.to_string()).unwrap_or_default(),
            dto.s2.map(|v| v.to_string()).unwrap_or_default(),
            dto.tr2.map(|v| v.to_string()).unwrap_or_default(),
            dto.lv2,
            dto.ket,
            if dto.usulan { "Ya".to_string() } else { String::new() },
        ];
        for (col, val) in vals.iter().enumerate() {
            ws.write_string(r, col as u16, val)
                .map_err(internal_error)?;
        }
    }

    let data = wb.save_to_buffer().map_err(internal_error)?;
    let safe_label = label.replace(' ', "_");
    Ok(XlsxFile {
        data,
        filename: format!("HIRADC_{}_{}.xlsx", safe_label, year),
    })
}
