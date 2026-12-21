use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::io::Read;

use crate::error::{Error, Result};

/// 銀行對帳單交易紀錄
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankTransaction {
    pub date: NaiveDate,
    pub description: String,
    pub debit: Option<i64>,
    pub credit: Option<i64>,
    pub balance: Option<i64>,
    pub memo: Option<String>,
}

/// 解析銀行 CSV 對帳單
///
/// 台灣各銀行的 CSV 格式不統一，這裡用欄位名稱自動偵測模式：
/// 尋找包含「日期」「摘要」「支出/提款」「存入」「餘額」等關鍵字的標頭列
pub fn parse_bank_csv<R: Read>(reader: R) -> Result<Vec<BankTransaction>> {
    let mut csv_reader = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(true)
        .from_reader(reader);

    let headers = csv_reader
        .headers()
        .map_err(|e| Error::Csv(format!("讀取 CSV 標頭失敗: {e}")))?
        .clone();

    let col = detect_columns(&headers)?;

    let mut transactions = Vec::new();

    for record in csv_reader.records() {
        let record = record.map_err(|e| Error::Csv(format!("讀取 CSV 列失敗: {e}")))?;

        let date_str = record.get(col.date).unwrap_or("").trim();
        let date = parse_tw_date(date_str);
        let date = match date {
            Some(d) => d,
            None => continue, // 跳過非資料列（小計、空白等）
        };

        let description = record.get(col.description).unwrap_or("").trim().to_string();
        let debit = col.debit.and_then(|i| parse_money(record.get(i).unwrap_or("")));
        let credit = col.credit.and_then(|i| parse_money(record.get(i).unwrap_or("")));
        let balance = col.balance.and_then(|i| parse_money(record.get(i).unwrap_or("")));
        let memo = col.memo.and_then(|i| {
            let s = record.get(i).unwrap_or("").trim();
            if s.is_empty() { None } else { Some(s.to_string()) }
        });

        if description.is_empty() && debit.is_none() && credit.is_none() {
            continue;
        }

        transactions.push(BankTransaction {
            date,
            description,
            debit,
            credit,
            balance,
            memo,
        });
    }

    Ok(transactions)
}

struct ColumnMap {
    date: usize,
    description: usize,
    debit: Option<usize>,
    credit: Option<usize>,
    balance: Option<usize>,
    memo: Option<usize>,
}

fn detect_columns(headers: &csv::StringRecord) -> Result<ColumnMap> {
    let mut date_col = None;
    let mut desc_col = None;
    let mut debit_col = None;
    let mut credit_col = None;
    let mut balance_col = None;
    let mut memo_col = None;

    for (i, h) in headers.iter().enumerate() {
        let h = h.trim();
        if date_col.is_none() && (h.contains("日期") || h.eq_ignore_ascii_case("date")) {
            date_col = Some(i);
        } else if desc_col.is_none()
            && (h.contains("摘要") || h.contains("說明") || h.contains("備註")
                || h.eq_ignore_ascii_case("description"))
        {
            desc_col = Some(i);
        } else if debit_col.is_none()
            && (h.contains("支出") || h.contains("提款") || h.contains("付款")
                || h.eq_ignore_ascii_case("debit") || h.eq_ignore_ascii_case("withdrawal"))
        {
            debit_col = Some(i);
        } else if credit_col.is_none()
            && (h.contains("存入") || h.contains("收入") || h.contains("入帳")
                || h.eq_ignore_ascii_case("credit") || h.eq_ignore_ascii_case("deposit"))
        {
            credit_col = Some(i);
        } else if balance_col.is_none()
            && (h.contains("餘額") || h.eq_ignore_ascii_case("balance"))
        {
            balance_col = Some(i);
        } else if memo_col.is_none()
            && (h.contains("附言") || h.contains("註記") || h.eq_ignore_ascii_case("memo"))
        {
            memo_col = Some(i);
        }
    }

    // 有些銀行用「金額」單欄，正數為存入、負數為支出
    if debit_col.is_none() && credit_col.is_none() {
        for (i, h) in headers.iter().enumerate() {
            if h.trim().contains("金額") || h.eq_ignore_ascii_case("amount") {
                debit_col = Some(i);
                break;
            }
        }
    }

    Ok(ColumnMap {
        date: date_col.ok_or_else(|| Error::Csv("找不到日期欄位".into()))?,
        description: desc_col.ok_or_else(|| Error::Csv("找不到摘要欄位".into()))?,
        debit: debit_col,
        credit: credit_col,
        balance: balance_col,
        memo: memo_col,
    })
}

fn parse_tw_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim().replace([' ', '\t'], "");
    if s.is_empty() {
        return None;
    }

    // 民國年：112/01/15 或 112-01-15
    if let Some(parts) = split_date(&s, &['/', '-']) {
        if parts.0 < 200 {
            // 民國年
            return NaiveDate::from_ymd_opt(parts.0 + 1911, parts.1, parts.2);
        } else {
            return NaiveDate::from_ymd_opt(parts.0, parts.1, parts.2);
        }
    }

    // YYYYMMDD 或 YYYMMDD（民國 7 碼）
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        let y: i32 = s[0..4].parse().ok()?;
        let m: u32 = s[4..6].parse().ok()?;
        let d: u32 = s[6..8].parse().ok()?;
        return NaiveDate::from_ymd_opt(y, m, d);
    }
    if s.len() == 7 && s.chars().all(|c| c.is_ascii_digit()) {
        let y: i32 = s[0..3].parse().ok()?;
        let m: u32 = s[3..5].parse().ok()?;
        let d: u32 = s[5..7].parse().ok()?;
        return NaiveDate::from_ymd_opt(y + 1911, m, d);
    }

    None
}

fn split_date(s: &str, seps: &[char]) -> Option<(i32, u32, u32)> {
    let parts: Vec<&str> = s.splitn(3, seps).collect();
    if parts.len() == 3 {
        let y: i32 = parts[0].parse().ok()?;
        let m: u32 = parts[1].parse().ok()?;
        let d: u32 = parts[2].parse().ok()?;
        Some((y, m, d))
    } else {
        None
    }
}

fn parse_money(s: &str) -> Option<i64> {
    let cleaned: String = s.trim().chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_bank_csv() {
        let csv_data = "日期,摘要,支出,存入,餘額\n\
                        115/12/01,薪資轉帳,,50000,150000\n\
                        115/12/05,房租,15000,,135000\n\
                        115/12/10,水電費,3200,,131800\n";
        let result = parse_bank_csv(csv_data.as_bytes()).unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].description, "薪資轉帳");
        assert_eq!(result[0].credit, Some(50000));
        assert_eq!(result[1].debit, Some(15000));
    }

    #[test]
    fn test_parse_roc_date() {
        let d = parse_tw_date("115/08/31").unwrap();
        assert_eq!(d, NaiveDate::from_ymd_opt(2026, 8, 31).unwrap());
    }

    #[test]
    fn test_parse_western_date() {
        let d = parse_tw_date("2026/08/31").unwrap();
        assert_eq!(d, NaiveDate::from_ymd_opt(2026, 8, 31).unwrap());
    }
}
