use chrono::Datelike;
use axum::extract::{Multipart, Query};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Json};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::bank::{self, BankTransaction};
use crate::export;
use crate::invoice::{self, Invoice, TaxDirection, TaxType};
use crate::reconcile;

pub struct AppState {}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(index_page))
        .route("/manifest.json", get(manifest_json))
        .route("/sw.js", get(service_worker))
        .route("/icon.svg", get(icon_svg))
        .route("/icon-maskable.svg", get(icon_maskable_svg))
        .route("/v1/scan", post(scan_invoice))
        .route("/v1/parse", post(parse_qr_string))
        .route("/v1/bank", post(parse_bank_csv))
        .route("/v1/export/accounting", post(export_accounting))
        .route("/v1/export/vat", post(export_vat))
        .route("/v1/export/accounting/xlsx", post(export_accounting_xlsx))
        .route("/v1/reconcile", post(reconcile_handler))
        .route("/v1/export/reconcile/xlsx", post(export_reconcile_xlsx))
        .route("/health", get(|| async { "ok" }))
}

async fn index_page() -> Html<&'static str> {
    Html(include_str!("../../static/index.html"))
}

async fn manifest_json() -> impl IntoResponse {
    (
        [("content-type", "application/manifest+json")],
        include_str!("../../static/manifest.json"),
    )
}

async fn service_worker() -> impl IntoResponse {
    (
        [("content-type", "application/javascript")],
        include_str!("../../static/sw.js"),
    )
}

async fn icon_svg() -> impl IntoResponse {
    (
        [("content-type", "image/svg+xml")],
        include_str!("../../static/icon.svg"),
    )
}

async fn icon_maskable_svg() -> impl IntoResponse {
    (
        [("content-type", "image/svg+xml")],
        include_str!("../../static/icon-maskable.svg"),
    )
}

#[derive(Deserialize)]
struct ScanParams {
    direction: Option<String>,
}

#[derive(Serialize)]
struct ScanResponse {
    invoices: Vec<Invoice>,
    count: usize,
    elapsed_ms: u128,
    warnings: Vec<String>,
}

async fn scan_invoice(
    Query(params): Query<ScanParams>,
    mut multipart: Multipart,
) -> std::result::Result<Json<ScanResponse>, (StatusCode, String)> {
    let start = std::time::Instant::now();
    let mut invoices = Vec::new();
    let mut warnings = Vec::new();

    let direction = match params.direction.as_deref() {
        Some("output") | Some("銷項") => TaxDirection::Output,
        _ => TaxDirection::Input,
    };

    while let Ok(Some(field)) = multipart.next_field().await {
        let data = match field.bytes().await {
            Ok(d) => d,
            Err(e) => {
                warnings.push(format!("讀取檔案失敗: {e}"));
                continue;
            }
        };

        let img = match image::load_from_memory(&data) {
            Ok(i) => i,
            Err(e) => {
                warnings.push(format!("無法解析圖片: {e}"));
                continue;
            }
        };

        let qr_strings = match invoice::decode_qr_from_image(&img) {
            Ok(s) => s,
            Err(e) => {
                warnings.push(format!("QR 偵測失敗: {e}"));
                continue;
            }
        };

        let left = qr_strings.iter().find(|s| {
            s.len() >= 77
                && s.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)
        });
        let right = qr_strings.iter().find(|s| s.starts_with("**"));

        if let Some(left_str) = left {
            match invoice::parse_invoice_qr(left_str, right.map(|s| s.as_str())) {
                Ok(qr) => {
                    let inv = qr_to_invoice(qr, direction);
                    invoices.push(inv);
                }
                Err(e) => warnings.push(format!("QR 解析失敗: {e}")),
            }
        } else {
            warnings.push("未找到發票左側 QR Code".into());
        }
    }

    let count = invoices.len();
    Ok(Json(ScanResponse {
        invoices,
        count,
        elapsed_ms: start.elapsed().as_millis(),
        warnings,
    }))
}

#[derive(Deserialize)]
struct ParseRequest {
    left: String,
    right: Option<String>,
    direction: Option<String>,
}

async fn parse_qr_string(
    Json(req): Json<ParseRequest>,
) -> std::result::Result<Json<ScanResponse>, (StatusCode, String)> {
    let start = std::time::Instant::now();
    let direction = match req.direction.as_deref() {
        Some("output") | Some("銷項") => TaxDirection::Output,
        _ => TaxDirection::Input,
    };

    match invoice::parse_invoice_qr(&req.left, req.right.as_deref()) {
        Ok(qr) => {
            let inv = qr_to_invoice(qr, direction);
            Ok(Json(ScanResponse {
                count: 1,
                invoices: vec![inv],
                elapsed_ms: start.elapsed().as_millis(),
                warnings: vec![],
            }))
        }
        Err(e) => Err((StatusCode::BAD_REQUEST, format!("解析失敗: {e}"))),
    }
}

fn qr_to_invoice(qr: invoice::QrInvoice, direction: TaxDirection) -> Invoice {
    let tax_type = if qr.prefix.total_amount > qr.prefix.sales_amount {
        TaxType::Taxable
    } else {
        TaxType::Exempt
    };
    let tax_amount = qr.prefix.total_amount - qr.prefix.sales_amount;
    let period_month = qr.prefix.date.month();
    let end_month = if period_month.is_multiple_of(2) { period_month } else { period_month + 1 };

    let mut inv = Invoice {
        number: qr.prefix.invoice_number,
        date: qr.prefix.date,
        seller_tax_id: qr.prefix.seller_tax_id,
        buyer_tax_id: qr.prefix.buyer_tax_id,
        sales_amount: qr.prefix.sales_amount,
        total_amount: qr.prefix.total_amount,
        tax_amount,
        items: qr.items,
        random_code: qr.prefix.random_code,
        period: invoice::InvoicePeriod {
            roc_year: (qr.prefix.date.year() - 1911) as u32,
            start_month: end_month - 1,
            end_month,
        },
        direction,
        tax_type,
        validation: vec![],
    };
    invoice::validate::validate_invoice(&mut inv);
    inv
}

#[derive(Serialize)]
struct BankResponse {
    transactions: Vec<bank::BankTransaction>,
    count: usize,
}

async fn parse_bank_csv(
    mut multipart: Multipart,
) -> std::result::Result<Json<BankResponse>, (StatusCode, String)> {
    let field = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("讀取失敗: {e}")))?
        .ok_or((StatusCode::BAD_REQUEST, "未收到檔案".into()))?;

    let data = field
        .bytes()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("讀取失敗: {e}")))?;

    let text = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &data[3..]
    } else {
        &data
    };

    let transactions = bank::parse_bank_csv(text)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("CSV 解析失敗: {e}")))?;

    let count = transactions.len();
    Ok(Json(BankResponse { transactions, count }))
}

#[derive(Deserialize)]
struct ExportParams {
    system: Option<String>,
}

async fn export_accounting(
    Query(params): Query<ExportParams>,
    Json(invoices): Json<Vec<Invoice>>,
) -> impl IntoResponse {
    let system = match params.system.as_deref() {
        Some("wenzhong") | Some("文中") => export::System::WenZhong,
        Some("digiwin") | Some("鼎新") => export::System::Digiwin,
        _ => export::System::Generic,
    };

    let mut buf = Vec::new();
    buf.extend_from_slice(&[0xEF, 0xBB, 0xBF]);

    match export::export_accounting_csv(&mut buf, &invoices, system) {
        Ok(()) => (
            StatusCode::OK,
            [
                ("content-type", "text/csv; charset=utf-8"),
                ("content-disposition", "attachment; filename=\"entries.csv\""),
            ],
            buf,
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "text/plain; charset=utf-8"), ("content-disposition", "")],
            format!("匯出失敗: {e}").into_bytes(),
        ),
    }
}

async fn export_vat(
    Json(invoices): Json<Vec<Invoice>>,
) -> impl IntoResponse {
    let mut buf = Vec::new();
    buf.extend_from_slice(&[0xEF, 0xBB, 0xBF]);

    match export::export_vat_csv(&mut buf, &invoices) {
        Ok(()) => (
            StatusCode::OK,
            [
                ("content-type", "text/csv; charset=utf-8"),
                ("content-disposition", "attachment; filename=\"vat_details.csv\""),
            ],
            buf,
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "text/plain; charset=utf-8"), ("content-disposition", "")],
            format!("匯出失敗: {e}").into_bytes(),
        ),
    }
}

async fn export_accounting_xlsx(
    Query(params): Query<ExportParams>,
    Json(invoices): Json<Vec<Invoice>>,
) -> impl IntoResponse {
    let system = match params.system.as_deref() {
        Some("wenzhong") | Some("文中") => export::System::WenZhong,
        Some("digiwin") | Some("鼎新") => export::System::Digiwin,
        _ => export::System::Generic,
    };

    match export::export_accounting_xlsx(&invoices, system) {
        Ok(buf) => (
            StatusCode::OK,
            [
                ("content-type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
                ("content-disposition", "attachment; filename=\"entries.xlsx\""),
            ],
            buf,
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "text/plain; charset=utf-8"), ("content-disposition", "")],
            format!("匯出失敗: {e}").into_bytes(),
        ),
    }
}

#[derive(Deserialize)]
struct ReconcileRequest {
    transactions: Vec<BankTransaction>,
    invoices: Vec<Invoice>,
}

async fn reconcile_handler(
    Json(req): Json<ReconcileRequest>,
) -> Json<reconcile::ReconcileResult> {
    Json(reconcile::reconcile(&req.transactions, &req.invoices))
}

async fn export_reconcile_xlsx(
    Json(req): Json<ReconcileRequest>,
) -> impl IntoResponse {
    let result = reconcile::reconcile(&req.transactions, &req.invoices);

    match export::export_reconciliation_xlsx(&result) {
        Ok(buf) => (
            StatusCode::OK,
            [
                ("content-type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
                ("content-disposition", "attachment; filename=\"reconciliation.xlsx\""),
            ],
            buf,
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "text/plain; charset=utf-8"), ("content-disposition", "")],
            format!("匯出失敗: {e}").into_bytes(),
        ),
    }
}
