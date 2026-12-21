use std::io::Write;

use crate::error::{Error, Result};
use crate::invoice::{Invoice, TaxDirection, TaxType};

/// 支援的會計系統
#[derive(Debug, Clone, Copy)]
pub enum System {
    WenZhong,
    Digiwin,
    Generic,
}

/// 匯出發票清單為會計軟體可匯入的 CSV
///
/// 自動生成借貸分錄：
/// - 進項：借 進貨/費用 + 借 進項稅額 / 貸 應付帳款
/// - 銷項：借 應收帳款 / 貸 銷貨收入 + 貸 銷項稅額
pub fn export_accounting_csv<W: Write>(
    writer: W,
    invoices: &[Invoice],
    system: System,
) -> Result<()> {
    let mut csv = csv::WriterBuilder::new().from_writer(writer);

    let headers = match system {
        System::WenZhong => vec![
            "傳票日期", "傳票號碼", "科目代號", "科目名稱",
            "摘要", "借方金額", "貸方金額", "發票號碼", "統一編號",
        ],
        System::Digiwin => vec![
            "VoucherDate", "VoucherNo", "AccountCode", "AccountName",
            "Description", "Debit", "Credit", "InvoiceNo", "TaxId",
        ],
        System::Generic => vec![
            "date", "voucher", "code", "name",
            "desc", "debit", "credit", "invoice", "tax_id",
        ],
    };

    csv.write_record(&headers)
        .map_err(|e| Error::Csv(format!("寫入標頭失敗: {e}")))?;

    for (seq, inv) in invoices.iter().enumerate() {
        let vno = format!("V{:04}", seq + 1);
        let date = inv.date.format("%Y/%m/%d").to_string();
        let desc = format!(
            "{} {}",
            inv.number,
            inv.items.first().map(|i| i.name.as_str()).unwrap_or("")
        );
        let counter_id = match inv.direction {
            TaxDirection::Input => &inv.seller_tax_id,
            TaxDirection::Output => inv.buyer_tax_id.as_deref().unwrap_or(""),
        };

        match inv.direction {
            TaxDirection::Input => {
                // 借：進貨
                write_row(&mut csv, &date, &vno, "5101", "進貨", &desc,
                    inv.sales_amount, 0, &inv.number, counter_id)?;
                // 借：進項稅額
                if inv.tax_type == TaxType::Taxable && inv.tax_amount > 0 {
                    write_row(&mut csv, &date, &vno, "1181", "進項稅額", &desc,
                        inv.tax_amount, 0, &inv.number, counter_id)?;
                }
                // 貸：應付帳款
                write_row(&mut csv, &date, &vno, "2101", "應付帳款", &desc,
                    0, inv.total_amount, &inv.number, counter_id)?;
            }
            TaxDirection::Output => {
                // 借：應收帳款
                write_row(&mut csv, &date, &vno, "1131", "應收帳款", &desc,
                    inv.total_amount, 0, &inv.number, counter_id)?;
                // 貸：銷貨收入
                write_row(&mut csv, &date, &vno, "4101", "銷貨收入", &desc,
                    0, inv.sales_amount, &inv.number, counter_id)?;
                // 貸：銷項稅額
                if inv.tax_type == TaxType::Taxable && inv.tax_amount > 0 {
                    write_row(&mut csv, &date, &vno, "2182", "銷項稅額", &desc,
                        0, inv.tax_amount, &inv.number, counter_id)?;
                }
            }
        }
    }

    csv.flush().map_err(|e| Error::Csv(format!("Flush 失敗: {e}")))?;
    Ok(())
}

/// 匯出營業稅進銷項明細（for 401 表）
pub fn export_vat_csv<W: Write>(writer: W, invoices: &[Invoice]) -> Result<()> {
    let mut csv = csv::WriterBuilder::new().from_writer(writer);

    csv.write_record(["進銷項", "發票號碼", "日期", "對方統編", "銷售額", "稅額", "課稅別"])
        .map_err(|e| Error::Csv(format!("{e}")))?;

    for inv in invoices {
        let dir = match inv.direction {
            TaxDirection::Input => "進項",
            TaxDirection::Output => "銷項",
        };
        let counter = match inv.direction {
            TaxDirection::Input => &inv.seller_tax_id,
            TaxDirection::Output => inv.buyer_tax_id.as_deref().unwrap_or(""),
        };
        let tax_label = match inv.tax_type {
            TaxType::Taxable => "應稅",
            TaxType::ZeroRated => "零稅率",
            TaxType::Exempt => "免稅",
        };

        csv.write_record([
            dir,
            &inv.number,
            &inv.date.format("%Y/%m/%d").to_string(),
            counter,
            &inv.sales_amount.to_string(),
            &inv.tax_amount.to_string(),
            tax_label,
        ])
        .map_err(|e| Error::Csv(format!("{e}")))?;
    }

    csv.flush().map_err(|e| Error::Csv(format!("{e}")))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_row<W: Write>(
    csv: &mut csv::Writer<W>,
    date: &str, voucher: &str, code: &str, name: &str,
    desc: &str, debit: i64, credit: i64, invoice: &str, tax_id: &str,
) -> Result<()> {
    csv.write_record([
        date, voucher, code, name, desc,
        &debit.to_string(), &credit.to_string(), invoice, tax_id,
    ])
    .map_err(|e| Error::Csv(format!("{e}")))
}
