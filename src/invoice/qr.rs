use chrono::NaiveDate;
use image::DynamicImage;

use crate::error::{Error, Result};
use super::types::*;

/// 解析左側 QR Code 字串（財政部規格 v1.9）
///
/// 固定前綴 77 碼：
///   [0..10]  發票字軌號碼  2英文+8數字
///   [10..17] 開立日期      民國年3碼+月2碼+日2碼
///   [17..21] 隨機碼        4碼數字（B2B 可為4空白）
///   [21..29] 未稅銷售額    8碼十六進位
///   [29..37] 含稅總計額    8碼十六進位
///   [37..45] 買方統編      8碼（消費者=00000000）
///   [45..53] 賣方統編      8碼
///   [53..77] 加密驗證      24碼 Base64
///
/// 後綴（冒號分隔）：
///   :營業人自行使用區(10碼):完整品目筆數:交易品目總筆數:編碼參數:品項資料...
pub fn parse_qr_left(raw: &str) -> Result<QrInvoice> {
    if raw.len() < 77 {
        return Err(Error::QrDecode(format!(
            "左側 QR 長度不足: {} < 77", raw.len()
        )));
    }

    let prefix = parse_prefix(raw)?;

    // 後綴解析
    let suffix = &raw[77..];
    let (items, item_count, total_item_count, encoding) = if suffix.starts_with(':') {
        parse_suffix(suffix)?
    } else {
        (vec![], 0, 0, 1)
    };

    Ok(QrInvoice {
        prefix,
        items,
        item_count,
        total_item_count,
        encoding,
    })
}

/// 解析右側 QR Code（以 "**" 開頭，接續左側品項資料）
pub fn parse_qr_right(raw: &str) -> Result<String> {
    let data = raw.strip_prefix("**").unwrap_or(raw);
    Ok(data.to_string())
}

/// 合併左右 QR Code 完整解析
pub fn parse_invoice_qr(left: &str, right: Option<&str>) -> Result<QrInvoice> {
    let mut combined = left.to_string();

    if let Some(r) = right {
        let continuation = parse_qr_right(r)?;
        combined.push_str(&continuation);
    }

    parse_qr_left(&combined)
}

/// 從圖片偵測並解碼 QR Code
pub fn decode_qr_from_image(image: &DynamicImage) -> Result<Vec<String>> {
    let gray = image.to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(gray);
    let grids = prepared.detect_grids();

    let mut results = Vec::new();
    for grid in &grids {
        match grid.decode() {
            Ok((_, content)) => results.push(content),
            Err(e) => {
                tracing::debug!("QR 解碼失敗: {e}");
            }
        }
    }

    if results.is_empty() {
        return Err(Error::QrDecode("圖片中未偵測到 QR Code".into()));
    }

    Ok(results)
}

fn parse_prefix(raw: &str) -> Result<QrPrefix> {
    let chars: Vec<char> = raw.chars().collect();

    // 發票號碼
    let inv_num: String = chars[0..10].iter().collect();
    if !inv_num[..2].chars().all(|c| c.is_ascii_uppercase())
        || !inv_num[2..].chars().all(|c| c.is_ascii_digit())
    {
        return Err(Error::InvoiceFormat(format!(
            "發票號碼格式錯誤: {inv_num}"
        )));
    }
    let formatted = format!("{}-{}", &inv_num[..2], &inv_num[2..]);

    // 日期
    let date_str: String = chars[10..17].iter().collect();
    let roc_year: i32 = date_str[0..3]
        .parse()
        .map_err(|_| Error::InvoiceFormat(format!("日期年份解析失敗: {date_str}")))?;
    let month: u32 = date_str[3..5]
        .parse()
        .map_err(|_| Error::InvoiceFormat(format!("日期月份解析失敗: {date_str}")))?;
    let day: u32 = date_str[5..7]
        .parse()
        .map_err(|_| Error::InvoiceFormat(format!("日期日解析失敗: {date_str}")))?;
    let western_year = roc_year + 1911;
    let date = NaiveDate::from_ymd_opt(western_year, month, day)
        .ok_or_else(|| Error::InvoiceFormat(format!("無效日期: {western_year}/{month}/{day}")))?;

    // 隨機碼
    let random: String = chars[17..21].iter().collect();

    // 金額（十六進位）
    let sales_hex: String = chars[21..29].iter().collect();
    let total_hex: String = chars[29..37].iter().collect();
    let sales = i64::from_str_radix(&sales_hex, 16)
        .map_err(|_| Error::InvoiceFormat(format!("銷售額 hex 解析失敗: {sales_hex}")))?;
    let total = i64::from_str_radix(&total_hex, 16)
        .map_err(|_| Error::InvoiceFormat(format!("總額 hex 解析失敗: {total_hex}")))?;

    // 買方統編
    let buyer_raw: String = chars[37..45].iter().collect();
    let buyer = if buyer_raw == "00000000" {
        None
    } else {
        Some(buyer_raw)
    };

    // 賣方統編
    let seller: String = chars[45..53].iter().collect();

    // 加密驗證
    let encryption: String = chars[53..77].iter().collect();

    Ok(QrPrefix {
        invoice_number: formatted,
        roc_date: date_str,
        date,
        random_code: random,
        sales_amount: sales,
        total_amount: total,
        buyer_tax_id: buyer,
        seller_tax_id: seller,
        encryption,
    })
}

fn parse_suffix(suffix: &str) -> Result<(Vec<InvoiceItem>, u32, u32, u8)> {
    // 格式: :營業人自行使用區:完整品目筆數:交易品目總筆數:編碼參數:品項...
    let parts: Vec<&str> = suffix[1..].splitn(5, ':').collect();
    if parts.len() < 4 {
        return Err(Error::QrDecode(format!(
            "QR 後綴格式不完整: 只有 {} 個欄位", parts.len()
        )));
    }

    let _business_use = parts[0]; // 營業人自行使用區，不需要
    let item_count: u32 = parts[1].parse().unwrap_or(0);
    let total_item_count: u32 = parts[2].parse().unwrap_or(0);
    let encoding: u8 = parts[3].parse().unwrap_or(1);

    let items = if parts.len() > 4 && !parts[4].is_empty() {
        parse_items(parts[4], encoding)?
    } else {
        vec![]
    };

    Ok((items, item_count, total_item_count, encoding))
}

fn parse_items(raw: &str, _encoding: u8) -> Result<Vec<InvoiceItem>> {
    // 品項格式：品名:數量:單價:品名:數量:單價:...
    let fields: Vec<&str> = raw.split(':').collect();
    let mut items = Vec::new();

    let mut i = 0;
    while i + 2 < fields.len() {
        let name = fields[i].to_string();
        let quantity: f64 = fields[i + 1].parse().unwrap_or(1.0);
        let unit_price: f64 = fields[i + 2].parse().unwrap_or(0.0);

        if !name.is_empty() {
            items.push(InvoiceItem {
                name,
                quantity,
                unit_price,
            });
        }
        i += 3;
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_prefix() -> String {
        // AB11223344, date 1150831, random 9999
        // sales 0x00000144 = 324, total 0x00000154 = 340
        // buyer 00000000 (consumer), seller 04595252
        // encryption 24 chars (fake)
        "AB112233441150831999900000144000001540000000004595252ydXZt4LAN1UHN/j1juVcRA==".to_string()
    }

    #[test]
    fn test_parse_prefix_basic() {
        let raw = sample_prefix();
        let prefix = parse_prefix(&raw).unwrap();
        assert_eq!(prefix.invoice_number, "AB-11223344");
        assert_eq!(prefix.date, NaiveDate::from_ymd_opt(2026, 8, 31).unwrap());
        assert_eq!(prefix.random_code, "9999");
        assert_eq!(prefix.sales_amount, 324);
        assert_eq!(prefix.total_amount, 340);
        assert!(prefix.buyer_tax_id.is_none());
        assert_eq!(prefix.seller_tax_id, "04595252");
    }

    #[test]
    fn test_parse_with_items() {
        let mut raw = sample_prefix();
        raw.push_str(":**********:2:2:1:乾電池:1:105:口罩:1:210");
        let result = parse_qr_left(&raw).unwrap();
        assert_eq!(result.items.len(), 2);
        assert_eq!(result.items[0].name, "乾電池");
        assert_eq!(result.items[0].quantity, 1.0);
        assert_eq!(result.items[0].unit_price, 105.0);
        assert_eq!(result.items[1].name, "口罩");
        assert_eq!(result.item_count, 2);
        assert_eq!(result.total_item_count, 2);
    }

    #[test]
    fn test_parse_b2b_with_buyer() {
        // Same but buyer = 12345678
        let raw = "AB112233441150831999900000144000001541234567804595252ydXZt4LAN1UHN/j1juVcRA==";
        let prefix = parse_prefix(raw).unwrap();
        assert_eq!(prefix.buyer_tax_id, Some("12345678".to_string()));
    }

    #[test]
    fn test_too_short() {
        assert!(parse_qr_left("AB123").is_err());
    }
}
