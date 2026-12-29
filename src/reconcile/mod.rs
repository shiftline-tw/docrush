use std::collections::HashSet;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::bank::BankTransaction;
use crate::invoice::{Invoice, TaxDirection};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileResult {
    pub matched: Vec<MatchedEntry>,
    pub ambiguous: Vec<AmbiguousEntry>,
    pub unmatched_transactions: Vec<IndexedTransaction>,
    pub unmatched_invoices: Vec<IndexedInvoice>,
    pub summary: ReconcileSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchedEntry {
    pub transaction_row: usize,
    pub transaction_date: NaiveDate,
    pub transaction_desc: String,
    pub transaction_amount: i64,
    pub invoices: Vec<InvoiceRef>,
    pub match_type: MatchType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MatchType {
    #[serde(rename = "單筆")]
    Exact,
    #[serde(rename = "合併付款")]
    Merged,
}

impl std::fmt::Display for MatchType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MatchType::Exact => write!(f, "單筆"),
            MatchType::Merged => write!(f, "合併付款"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceRef {
    pub number: String,
    pub date: NaiveDate,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbiguousEntry {
    pub transaction_row: usize,
    pub transaction_date: NaiveDate,
    pub transaction_desc: String,
    pub transaction_amount: i64,
    pub candidates: Vec<Vec<InvoiceRef>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedTransaction {
    pub row: usize,
    pub transaction: BankTransaction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedInvoice {
    pub number: String,
    pub date: NaiveDate,
    pub amount: i64,
    pub direction: TaxDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileSummary {
    pub total_transactions: usize,
    pub total_invoices: usize,
    pub matched_count: usize,
    pub ambiguous_count: usize,
    pub unmatched_transaction_count: usize,
    pub unmatched_invoice_count: usize,
}

/// 銀行交易與發票核對
///
/// 配對邏輯：
/// - 銀行存入（credit）↔ 銷項發票（應收）
/// - 銀行支出（debit）↔ 進項發票（應付）
/// - 自動偵測合併付款（多張發票加總 = 單筆入帳）
/// - 多種合法配對 → 標記待確認，列出所有候選組合
pub fn reconcile(
    transactions: &[BankTransaction],
    invoices: &[Invoice],
) -> ReconcileResult {
    let output_invoices: Vec<&Invoice> = invoices
        .iter()
        .filter(|inv| inv.direction == TaxDirection::Output)
        .collect();
    let input_invoices: Vec<&Invoice> = invoices
        .iter()
        .filter(|inv| inv.direction == TaxDirection::Input)
        .collect();

    let mut matched = Vec::new();
    let mut ambiguous = Vec::new();
    let mut matched_tx_indices = HashSet::new();
    let mut matched_inv_numbers: HashSet<String> = HashSet::new();

    for (tx_idx, tx) in transactions.iter().enumerate() {
        let (amount, pool) = if let Some(credit) = tx.credit {
            (credit, &output_invoices)
        } else if let Some(debit) = tx.debit {
            (debit, &input_invoices)
        } else {
            continue;
        };

        if amount <= 0 {
            continue;
        }

        let available: Vec<&Invoice> = pool
            .iter()
            .filter(|inv| !matched_inv_numbers.contains(&inv.number))
            .copied()
            .collect();

        let combinations = find_matching_combinations(&available, amount);

        match combinations.len() {
            0 => {}
            1 => {
                let combo = &combinations[0];
                let match_type = if combo.len() == 1 {
                    MatchType::Exact
                } else {
                    MatchType::Merged
                };

                for inv in combo {
                    matched_inv_numbers.insert(inv.number.clone());
                }
                matched_tx_indices.insert(tx_idx);

                matched.push(MatchedEntry {
                    transaction_row: tx_idx + 1,
                    transaction_date: tx.date,
                    transaction_desc: tx.description.clone(),
                    transaction_amount: amount,
                    invoices: combo
                        .iter()
                        .map(|inv| InvoiceRef {
                            number: inv.number.clone(),
                            date: inv.date,
                            amount: inv.total_amount,
                        })
                        .collect(),
                    match_type,
                });
            }
            _ => {
                matched_tx_indices.insert(tx_idx);
                ambiguous.push(AmbiguousEntry {
                    transaction_row: tx_idx + 1,
                    transaction_date: tx.date,
                    transaction_desc: tx.description.clone(),
                    transaction_amount: amount,
                    candidates: combinations
                        .iter()
                        .map(|combo| {
                            combo
                                .iter()
                                .map(|inv| InvoiceRef {
                                    number: inv.number.clone(),
                                    date: inv.date,
                                    amount: inv.total_amount,
                                })
                                .collect()
                        })
                        .collect(),
                });
            }
        }
    }

    let unmatched_transactions: Vec<_> = transactions
        .iter()
        .enumerate()
        .filter(|(i, _)| !matched_tx_indices.contains(i))
        .map(|(i, tx)| IndexedTransaction {
            row: i + 1,
            transaction: tx.clone(),
        })
        .collect();

    let unmatched_invoices: Vec<_> = invoices
        .iter()
        .filter(|inv| !matched_inv_numbers.contains(&inv.number))
        .map(|inv| IndexedInvoice {
            number: inv.number.clone(),
            date: inv.date,
            amount: inv.total_amount,
            direction: inv.direction,
        })
        .collect();

    let summary = ReconcileSummary {
        total_transactions: transactions.len(),
        total_invoices: invoices.len(),
        matched_count: matched.len(),
        ambiguous_count: ambiguous.len(),
        unmatched_transaction_count: unmatched_transactions.len(),
        unmatched_invoice_count: unmatched_invoices.len(),
    };

    ReconcileResult {
        matched,
        ambiguous,
        unmatched_transactions,
        unmatched_invoices,
        summary,
    }
}

const MAX_CANDIDATES: usize = 10;
const MAX_SUBSET_SIZE: usize = 20;

fn find_matching_combinations<'a>(
    invoices: &[&'a Invoice],
    target: i64,
) -> Vec<Vec<&'a Invoice>> {
    let mut results = Vec::new();

    if invoices.len() > MAX_SUBSET_SIZE {
        for inv in invoices {
            if inv.total_amount == target {
                results.push(vec![*inv]);
            }
        }
        return results;
    }

    let mut current = Vec::new();
    subset_sum(invoices, target, 0, &mut current, &mut results);
    results
}

fn subset_sum<'a>(
    invoices: &[&'a Invoice],
    remaining: i64,
    start: usize,
    current: &mut Vec<&'a Invoice>,
    results: &mut Vec<Vec<&'a Invoice>>,
) {
    if remaining == 0 && !current.is_empty() {
        results.push(current.clone());
        return;
    }
    if remaining < 0 || start >= invoices.len() || results.len() >= MAX_CANDIDATES {
        return;
    }

    for i in start..invoices.len() {
        if results.len() >= MAX_CANDIDATES {
            return;
        }
        current.push(invoices[i]);
        subset_sum(
            invoices,
            remaining - invoices[i].total_amount,
            i + 1,
            current,
            results,
        );
        current.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invoice::*;

    fn make_invoice(number: &str, amount: i64, direction: TaxDirection) -> Invoice {
        Invoice {
            number: number.to_string(),
            date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            seller_tax_id: "12345678".to_string(),
            buyer_tax_id: Some("87654321".to_string()),
            sales_amount: amount,
            total_amount: amount,
            tax_amount: 0,
            items: vec![],
            random_code: "1234".to_string(),
            period: InvoicePeriod {
                roc_year: 115,
                start_month: 11,
                end_month: 12,
            },
            direction,
            tax_type: TaxType::Exempt,
            validation: vec![],
        }
    }

    fn make_tx(desc: &str, credit: Option<i64>, debit: Option<i64>) -> BankTransaction {
        BankTransaction {
            date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
            description: desc.to_string(),
            debit,
            credit,
            balance: None,
            memo: None,
        }
    }

    #[test]
    fn test_exact_match() {
        let invoices = vec![make_invoice("AB12345678", 1000, TaxDirection::Output)];
        let transactions = vec![make_tx("客戶匯款", Some(1000), None)];
        let result = reconcile(&transactions, &invoices);
        assert_eq!(result.matched.len(), 1);
        assert_eq!(result.ambiguous.len(), 0);
        assert_eq!(result.unmatched_transactions.len(), 0);
        assert_eq!(result.unmatched_invoices.len(), 0);
    }

    #[test]
    fn test_merged_payment() {
        let invoices = vec![
            make_invoice("AB00000001", 600, TaxDirection::Output),
            make_invoice("AB00000002", 400, TaxDirection::Output),
        ];
        let transactions = vec![make_tx("客戶匯款", Some(1000), None)];
        let result = reconcile(&transactions, &invoices);
        assert_eq!(result.matched.len(), 1);
        assert_eq!(result.matched[0].invoices.len(), 2);
    }

    #[test]
    fn test_ambiguous_match() {
        let invoices = vec![
            make_invoice("AB00000001", 1000, TaxDirection::Output),
            make_invoice("AB00000002", 600, TaxDirection::Output),
            make_invoice("AB00000003", 400, TaxDirection::Output),
        ];
        let transactions = vec![make_tx("客戶匯款", Some(1000), None)];
        let result = reconcile(&transactions, &invoices);
        assert_eq!(result.ambiguous.len(), 1);
        assert_eq!(result.ambiguous[0].candidates.len(), 2);
    }

    #[test]
    fn test_unmatched() {
        let invoices = vec![make_invoice("AB12345678", 500, TaxDirection::Output)];
        let transactions = vec![make_tx("不明匯款", Some(999), None)];
        let result = reconcile(&transactions, &invoices);
        assert_eq!(result.matched.len(), 0);
        assert_eq!(result.unmatched_transactions.len(), 1);
        assert_eq!(result.unmatched_invoices.len(), 1);
    }

    #[test]
    fn test_input_direction_matches_debit() {
        let invoices = vec![make_invoice("CD00000001", 2000, TaxDirection::Input)];
        let transactions = vec![make_tx("付款給供應商", None, Some(2000))];
        let result = reconcile(&transactions, &invoices);
        assert_eq!(result.matched.len(), 1);
    }
}
