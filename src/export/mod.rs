use std::io::Write;

use rust_xlsxwriter::{Format, Workbook};

use crate::error::{Error, Result};
use crate::invoice::{Invoice, TaxDirection, TaxType};
use crate::reconcile::ReconcileResult;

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

/// 匯出會計分錄為 Excel (.xlsx)
pub fn export_accounting_xlsx(invoices: &[Invoice], system: System) -> Result<Vec<u8>> {
    let mut workbook = Workbook::new();

    let header_fmt = Format::new().set_bold();
    let money_fmt = Format::new().set_num_format("#,##0");

    let sheet = workbook.add_worksheet();
    sheet.set_name("會計分錄").map_err(xlsx_err)?;

    let headers: &[&str] = match system {
        System::WenZhong => &[
            "傳票日期", "傳票號碼", "科目代號", "科目名稱",
            "摘要", "借方金額", "貸方金額", "發票號碼", "統一編號",
        ],
        System::Digiwin => &[
            "VoucherDate", "VoucherNo", "AccountCode", "AccountName",
            "Description", "Debit", "Credit", "InvoiceNo", "TaxId",
        ],
        System::Generic => &[
            "date", "voucher", "code", "name",
            "desc", "debit", "credit", "invoice", "tax_id",
        ],
    };

    for (col, h) in headers.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *h, &header_fmt).map_err(xlsx_err)?;
    }

    let mut row: u32 = 1;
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

        let entries: Vec<(&str, &str, i64, i64)> = match inv.direction {
            TaxDirection::Input => {
                let mut e = vec![("5101", "進貨", inv.sales_amount, 0)];
                if inv.tax_type == TaxType::Taxable && inv.tax_amount > 0 {
                    e.push(("1181", "進項稅額", inv.tax_amount, 0));
                }
                e.push(("2101", "應付帳款", 0, inv.total_amount));
                e
            }
            TaxDirection::Output => {
                let mut e = vec![("1131", "應收帳款", inv.total_amount, 0)];
                e.push(("4101", "銷貨收入", 0, inv.sales_amount));
                if inv.tax_type == TaxType::Taxable && inv.tax_amount > 0 {
                    e.push(("2182", "銷項稅額", 0, inv.tax_amount));
                }
                e
            }
        };

        for (code, name, debit, credit) in entries {
            sheet.write_string(row, 0, &date).map_err(xlsx_err)?;
            sheet.write_string(row, 1, &vno).map_err(xlsx_err)?;
            sheet.write_string(row, 2, code).map_err(xlsx_err)?;
            sheet.write_string(row, 3, name).map_err(xlsx_err)?;
            sheet.write_string(row, 4, &desc).map_err(xlsx_err)?;
            sheet.write_number_with_format(row, 5, debit as f64, &money_fmt).map_err(xlsx_err)?;
            sheet.write_number_with_format(row, 6, credit as f64, &money_fmt).map_err(xlsx_err)?;
            sheet.write_string(row, 7, &inv.number).map_err(xlsx_err)?;
            sheet.write_string(row, 8, counter_id).map_err(xlsx_err)?;
            row += 1;
        }
    }

    for col in 0..9u16 {
        sheet.set_column_width(col, 14).map_err(xlsx_err)?;
    }

    workbook.save_to_buffer().map_err(xlsx_err)
}

/// 匯出核對報表為 Excel (.xlsx)
///
/// 工作表：
/// 1. 已核對 — 確認配對的交易與發票
/// 2. 待確認 — 有多種配對的交易，列出所有候選組合
/// 3. 未核對交易
/// 4. 未核對發票
/// 5. 摘要
pub fn export_reconciliation_xlsx(result: &ReconcileResult) -> Result<Vec<u8>> {
    let mut workbook = Workbook::new();

    let header_fmt = Format::new().set_bold();
    let money_fmt = Format::new().set_num_format("#,##0");
    let amber_fmt = Format::new().set_background_color(0xFFF3CD);

    // === Sheet 1: 已核對 ===
    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("已核對").map_err(xlsx_err)?;

        let headers = ["來源列號", "交易日期", "摘要", "交易金額", "配對類型", "發票號碼", "發票日期", "發票金額"];
        for (col, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, col as u16, *h, &header_fmt).map_err(xlsx_err)?;
        }

        let mut row: u32 = 1;
        for entry in &result.matched {
            let first_row = row;
            for inv_ref in &entry.invoices {
                sheet.write_number(row, 0, entry.transaction_row as f64).map_err(xlsx_err)?;
                sheet.write_string(row, 1, &entry.transaction_date.format("%Y/%m/%d").to_string()).map_err(xlsx_err)?;
                sheet.write_string(row, 2, &entry.transaction_desc).map_err(xlsx_err)?;
                sheet.write_number_with_format(row, 3, entry.transaction_amount as f64, &money_fmt).map_err(xlsx_err)?;
                sheet.write_string(row, 4, &entry.match_type.to_string()).map_err(xlsx_err)?;
                sheet.write_string(row, 5, &inv_ref.number).map_err(xlsx_err)?;
                sheet.write_string(row, 6, &inv_ref.date.format("%Y/%m/%d").to_string()).map_err(xlsx_err)?;
                sheet.write_number_with_format(row, 7, inv_ref.amount as f64, &money_fmt).map_err(xlsx_err)?;
                row += 1;
            }
            let _ = first_row; // grouped by transaction_row
        }
        for col in 0..8u16 {
            sheet.set_column_width(col, 15).map_err(xlsx_err)?;
        }
    }

    // === Sheet 2: 待確認 ===
    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("待確認").map_err(xlsx_err)?;

        let headers = ["來源列號", "交易日期", "摘要", "交易金額", "候選組", "發票號碼", "發票金額"];
        for (col, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, col as u16, *h, &header_fmt).map_err(xlsx_err)?;
        }

        let mut row: u32 = 1;
        for entry in &result.ambiguous {
            for (ci, combo) in entry.candidates.iter().enumerate() {
                for inv_ref in combo {
                    sheet.write_number(row, 0, entry.transaction_row as f64).map_err(xlsx_err)?;
                    sheet.write_string(row, 1, &entry.transaction_date.format("%Y/%m/%d").to_string()).map_err(xlsx_err)?;
                    sheet.write_string(row, 2, &entry.transaction_desc).map_err(xlsx_err)?;
                    sheet.write_number_with_format(row, 3, entry.transaction_amount as f64, &money_fmt).map_err(xlsx_err)?;
                    sheet.write_string_with_format(row, 4, &format!("方案 {}", ci + 1), &amber_fmt).map_err(xlsx_err)?;
                    sheet.write_string(row, 5, &inv_ref.number).map_err(xlsx_err)?;
                    sheet.write_number_with_format(row, 6, inv_ref.amount as f64, &money_fmt).map_err(xlsx_err)?;
                    row += 1;
                }
            }
        }
        for col in 0..7u16 {
            sheet.set_column_width(col, 15).map_err(xlsx_err)?;
        }
    }

    // === Sheet 3: 未核對交易 ===
    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("未核對交易").map_err(xlsx_err)?;

        let headers = ["來源列號", "日期", "摘要", "支出", "存入", "餘額"];
        for (col, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, col as u16, *h, &header_fmt).map_err(xlsx_err)?;
        }

        for (i, ut) in result.unmatched_transactions.iter().enumerate() {
            let row = (i + 1) as u32;
            let tx = &ut.transaction;
            sheet.write_number(row, 0, ut.row as f64).map_err(xlsx_err)?;
            sheet.write_string(row, 1, &tx.date.format("%Y/%m/%d").to_string()).map_err(xlsx_err)?;
            sheet.write_string(row, 2, &tx.description).map_err(xlsx_err)?;
            if let Some(d) = tx.debit {
                sheet.write_number_with_format(row, 3, d as f64, &money_fmt).map_err(xlsx_err)?;
            }
            if let Some(c) = tx.credit {
                sheet.write_number_with_format(row, 4, c as f64, &money_fmt).map_err(xlsx_err)?;
            }
            if let Some(b) = tx.balance {
                sheet.write_number_with_format(row, 5, b as f64, &money_fmt).map_err(xlsx_err)?;
            }
        }
        for col in 0..6u16 {
            sheet.set_column_width(col, 15).map_err(xlsx_err)?;
        }
    }

    // === Sheet 4: 未核對發票 ===
    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("未核對發票").map_err(xlsx_err)?;

        let headers = ["發票號碼", "日期", "金額", "進銷項"];
        for (col, h) in headers.iter().enumerate() {
            sheet.write_string_with_format(0, col as u16, *h, &header_fmt).map_err(xlsx_err)?;
        }

        for (i, ui) in result.unmatched_invoices.iter().enumerate() {
            let row = (i + 1) as u32;
            sheet.write_string(row, 0, &ui.number).map_err(xlsx_err)?;
            sheet.write_string(row, 1, &ui.date.format("%Y/%m/%d").to_string()).map_err(xlsx_err)?;
            sheet.write_number_with_format(row, 2, ui.amount as f64, &money_fmt).map_err(xlsx_err)?;
            let dir_label = match ui.direction {
                TaxDirection::Input => "進項",
                TaxDirection::Output => "銷項",
            };
            sheet.write_string(row, 3, dir_label).map_err(xlsx_err)?;
        }
        for col in 0..4u16 {
            sheet.set_column_width(col, 15).map_err(xlsx_err)?;
        }
    }

    // === Sheet 5: 摘要 ===
    {
        let sheet = workbook.add_worksheet();
        sheet.set_name("摘要").map_err(xlsx_err)?;

        let s = &result.summary;
        let labels = [
            ("銀行交易筆數", s.total_transactions),
            ("發票筆數", s.total_invoices),
            ("已核對", s.matched_count),
            ("待確認（多重配對）", s.ambiguous_count),
            ("未核對交易", s.unmatched_transaction_count),
            ("未核對發票", s.unmatched_invoice_count),
        ];

        for (i, (label, value)) in labels.iter().enumerate() {
            let row = i as u32;
            sheet.write_string_with_format(row, 0, *label, &header_fmt).map_err(xlsx_err)?;
            sheet.write_number(row, 1, *value as f64).map_err(xlsx_err)?;
        }
        sheet.set_column_width(0, 25).map_err(xlsx_err)?;
        sheet.set_column_width(1, 10).map_err(xlsx_err)?;
    }

    workbook.save_to_buffer().map_err(xlsx_err)
}

fn xlsx_err(e: impl std::fmt::Display) -> Error {
    Error::Csv(format!("Excel 寫入失敗: {e}"))
}
