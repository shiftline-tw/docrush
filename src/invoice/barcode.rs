use crate::error::{Error, Result};
use super::types::*;

/// 解析 Code 39 一維條碼（19 碼）
///
/// 格式：
///   [0..5]   期別：民國年3碼 + 偶數月2碼（例 11508 = 115年 7-8月）
///   [5..15]  發票字軌號碼
///   [15..19] 隨機碼
pub fn parse_barcode(raw: &str) -> Result<BarcodeData> {
    let raw = raw.trim();
    if raw.len() != 19 {
        return Err(Error::InvoiceFormat(format!(
            "條碼長度應為 19，實際 {}", raw.len()
        )));
    }

    let period_str = &raw[0..5];
    let roc_year: u32 = period_str[0..3]
        .parse()
        .map_err(|_| Error::InvoiceFormat("期別年份解析失敗".into()))?;
    let end_month: u32 = period_str[3..5]
        .parse()
        .map_err(|_| Error::InvoiceFormat("期別月份解析失敗".into()))?;

    if !end_month.is_multiple_of(2) || end_month == 0 || end_month > 12 {
        return Err(Error::InvoiceFormat(format!(
            "期別月份應為偶數 (02-12)，實際 {end_month:02}"
        )));
    }
    let start_month = end_month - 1;

    let invoice_number = &raw[5..15];
    if !invoice_number[..2].chars().all(|c| c.is_ascii_uppercase())
        || !invoice_number[2..].chars().all(|c| c.is_ascii_digit())
    {
        return Err(Error::InvoiceFormat(format!(
            "發票號碼格式錯誤: {invoice_number}"
        )));
    }

    let random_code = &raw[15..19];
    if !random_code.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::InvoiceFormat("隨機碼應為 4 碼數字".into()));
    }

    Ok(BarcodeData {
        period: InvoicePeriod {
            roc_year,
            start_month,
            end_month,
        },
        invoice_number: format!("{}-{}", &invoice_number[..2], &invoice_number[2..]),
        random_code: random_code.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_barcode() {
        let data = parse_barcode("11508AB123456789999").unwrap();
        assert_eq!(data.period.roc_year, 115);
        assert_eq!(data.period.start_month, 7);
        assert_eq!(data.period.end_month, 8);
        assert_eq!(data.invoice_number, "AB-12345678");
        assert_eq!(data.random_code, "9999");
    }

    #[test]
    fn test_odd_month_rejected() {
        assert!(parse_barcode("11507AB123456789999").is_err());
    }

    #[test]
    fn test_wrong_length() {
        assert!(parse_barcode("1150811508").is_err());
    }
}
