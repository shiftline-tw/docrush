use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// 完整發票資料——合併 QR + barcode + 使用者標註
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub number: String,
    pub date: NaiveDate,
    pub seller_tax_id: String,
    pub buyer_tax_id: Option<String>,
    pub sales_amount: i64,
    pub total_amount: i64,
    pub tax_amount: i64,
    pub items: Vec<InvoiceItem>,
    pub random_code: String,
    pub period: InvoicePeriod,
    pub direction: TaxDirection,
    pub tax_type: TaxType,
    pub validation: Vec<ValidationIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceItem {
    pub name: String,
    pub quantity: f64,
    pub unit_price: f64,
}

/// 發票期別（奇數月申報）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoicePeriod {
    pub roc_year: u32,
    pub start_month: u32,
    pub end_month: u32,
}

/// 進銷項
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaxDirection {
    Input,
    Output,
}

/// 課稅別
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaxType {
    Taxable,
    ZeroRated,
    Exempt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub code: String,
    pub message: String,
}

/// 左側 QR Code 解碼出的 77 碼固定前綴
#[derive(Debug, Clone)]
pub struct QrPrefix {
    pub invoice_number: String,
    pub roc_date: String,
    pub date: NaiveDate,
    pub random_code: String,
    pub sales_amount: i64,
    pub total_amount: i64,
    pub buyer_tax_id: Option<String>,
    pub seller_tax_id: String,
    pub encryption: String,
}

/// QR Code 完整解碼結果（前綴 + 品項）
#[derive(Debug, Clone)]
pub struct QrInvoice {
    pub prefix: QrPrefix,
    pub items: Vec<InvoiceItem>,
    pub item_count: u32,
    pub total_item_count: u32,
    pub encoding: u8,
}

/// Code 39 一維條碼
#[derive(Debug, Clone)]
pub struct BarcodeData {
    pub period: InvoicePeriod,
    pub invoice_number: String,
    pub random_code: String,
}
