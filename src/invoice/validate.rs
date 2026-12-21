use super::types::*;

/// 台灣統一編號驗證（加權乘積法）
///
/// 規則：8 碼數字，各碼乘以權重 [1,2,1,2,1,2,4,1]，
/// 每個乘積的十位數和個位數相加，全部加總後被 5 整除即合法。
/// 第 7 碼（權重 4）的乘積若為兩位數，十位+個位也要拆開加。
pub fn validate_tax_id(id: &str) -> bool {
    if id.len() != 8 || !id.chars().all(|c| c.is_ascii_digit()) || id == "00000000" {
        return false;
    }

    let weights = [1u32, 2, 1, 2, 1, 2, 4, 1];
    let digits: Vec<u32> = id.chars().map(|c| c.to_digit(10).unwrap()).collect();

    let sum: u32 = digits
        .iter()
        .zip(weights.iter())
        .map(|(&d, &w)| {
            let product = d * w;
            (product / 10) + (product % 10)
        })
        .sum();

    if sum % 5 == 0 {
        return true;
    }

    // 第 7 碼乘以 4 後若為偶數十位，有 ±1 的容許
    let d7_product = digits[6] * 4;
    if d7_product >= 10 {
        let alt_sum = sum + 1;
        if alt_sum % 5 == 0 {
            return true;
        }
    }

    false
}

/// 驗證完整發票的內部一致性
pub fn validate_invoice(invoice: &mut Invoice) {
    let mut issues = Vec::new();

    // 統編格式
    if !validate_tax_id(&invoice.seller_tax_id) {
        issues.push(ValidationIssue {
            code: "INVALID_SELLER_TAX_ID".into(),
            message: format!("賣方統編驗證失敗: {}", invoice.seller_tax_id),
        });
    }
    if let Some(ref buyer) = invoice.buyer_tax_id {
        if !validate_tax_id(buyer) {
            issues.push(ValidationIssue {
                code: "INVALID_BUYER_TAX_ID".into(),
                message: format!("買方統編驗證失敗: {buyer}"),
            });
        }
    }

    // 稅額驗算
    if invoice.tax_type == TaxType::Taxable && invoice.sales_amount > 0 {
        let expected_tax = ((invoice.sales_amount as f64) * 0.05).round() as i64;
        let actual_tax = invoice.total_amount - invoice.sales_amount;
        if (actual_tax - expected_tax).abs() > 1 {
            issues.push(ValidationIssue {
                code: "TAX_MISMATCH".into(),
                message: format!(
                    "稅額不符: 銷售額 {} × 5% ≈ {}, 實際差額 {}",
                    invoice.sales_amount, expected_tax, actual_tax
                ),
            });
        }
        invoice.tax_amount = actual_tax;
    }

    // 日期合理性
    let today = chrono::Local::now().date_naive();
    if invoice.date > today {
        issues.push(ValidationIssue {
            code: "FUTURE_DATE".into(),
            message: "發票日期為未來日期".into(),
        });
    }

    invoice.validation = issues;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_tax_ids() {
        // 財政部範例統編
        assert!(validate_tax_id("04595252"));
        assert!(validate_tax_id("10458575"));
    }

    #[test]
    fn test_invalid_tax_ids() {
        assert!(!validate_tax_id("00000000"));
        assert!(!validate_tax_id("1234567"));  // 太短
        assert!(!validate_tax_id("123456789")); // 太長
        assert!(!validate_tax_id("abcdefgh"));  // 非數字
    }
}
