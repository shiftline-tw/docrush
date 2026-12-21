use chrono::Datelike;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;

use docrush::api;
use docrush::bank;
use docrush::export;
use docrush::invoice;

#[derive(Parser)]
#[command(name = "docrush", about = "台灣記帳士文件解析引擎")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 掃描發票圖片的 QR Code
    Scan {
        /// 圖片檔案路徑（支援 jpg/png）
        files: Vec<PathBuf>,
        /// 進銷項方向：input（進項）或 output（銷項）
        #[arg(short, long, default_value = "input")]
        direction: String,
        /// 輸出 JSON 檔案路徑
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// 解析 QR Code 字串（直接輸入，不需圖片）
    Parse {
        /// 左側 QR Code 內容
        left: String,
        /// 右側 QR Code 內容
        right: Option<String>,
    },
    /// 解析銀行 CSV 對帳單
    Bank {
        /// CSV 檔案路徑
        file: PathBuf,
        /// 輸出 JSON 檔案路徑
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// 匯出會計分錄 CSV
    Export {
        /// 發票 JSON 檔案路徑
        file: PathBuf,
        /// 會計系統：wenzhong / digiwin / generic
        #[arg(short, long, default_value = "generic")]
        system: String,
        /// 輸出 CSV 路徑
        #[arg(short, long, default_value = "entries.csv")]
        output: PathBuf,
    },
    /// 啟動 API server
    Serve {
        #[arg(short, long, default_value = "3000")]
        port: u16,
        /// 不自動開啟瀏覽器
        #[arg(long)]
        no_open: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("docrush=info")
        .init();

    let cli = Cli::parse();

    match cli.command {
        Command::Scan { files, direction, output } => cmd_scan(files, &direction, output)?,
        Command::Parse { left, right } => cmd_parse(&left, right.as_deref())?,
        Command::Bank { file, output } => cmd_bank(&file, output)?,
        Command::Export { file, system, output } => cmd_export(&file, &system, &output)?,
        Command::Serve { port, no_open } => cmd_serve(port, !no_open).await?,
    }

    Ok(())
}

fn cmd_scan(files: Vec<PathBuf>, direction: &str, output: Option<PathBuf>) -> anyhow::Result<()> {
    let dir = match direction {
        "output" | "銷項" => invoice::TaxDirection::Output,
        _ => invoice::TaxDirection::Input,
    };

    let mut all_invoices = Vec::new();

    for path in &files {
        eprintln!("掃描: {}", path.display());
        let img = image::open(path)?;
        let qr_strings = invoice::decode_qr_from_image(&img)?;

        let left = qr_strings.iter().find(|s| {
            s.len() >= 77 && s.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)
        });
        let right = qr_strings.iter().find(|s| s.starts_with("**"));

        if let Some(left_str) = left {
            let qr = invoice::parse_invoice_qr(left_str, right.map(|s| s.as_str()))?;
            let tax_amount = qr.prefix.total_amount - qr.prefix.sales_amount;
            let tax_type = if tax_amount > 0 { invoice::TaxType::Taxable } else { invoice::TaxType::Exempt };
            let period_month = qr.prefix.date.month();
            let end_month = if period_month.is_multiple_of(2) { period_month } else { period_month + 1 };

            let mut inv = invoice::Invoice {
                number: qr.prefix.invoice_number.clone(),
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
                direction: dir,
                tax_type,
                validation: vec![],
            };
            invoice::validate::validate_invoice(&mut inv);

            eprintln!("  ✓ {} | {} | 金額 {} | 稅額 {}",
                inv.number, inv.date, inv.total_amount, inv.tax_amount);

            if !inv.validation.is_empty() {
                for issue in &inv.validation {
                    eprintln!("  ⚠ {}", issue.message);
                }
            }

            all_invoices.push(inv);
        } else {
            eprintln!("  ✗ 未找到發票 QR Code");
        }
    }

    let json = serde_json::to_string_pretty(&all_invoices)?;
    if let Some(out_path) = output {
        std::fs::write(&out_path, &json)?;
        eprintln!("\n已儲存 {} 張發票至 {}", all_invoices.len(), out_path.display());
    } else {
        println!("{json}");
    }

    Ok(())
}

fn cmd_parse(left: &str, right: Option<&str>) -> anyhow::Result<()> {
    let qr = invoice::parse_invoice_qr(left, right)?;
    eprintln!("發票號碼: {}", qr.prefix.invoice_number);
    eprintln!("日期:     {}", qr.prefix.date);
    eprintln!("賣方統編: {}", qr.prefix.seller_tax_id);
    eprintln!("買方統編: {}", qr.prefix.buyer_tax_id.as_deref().unwrap_or("(消費者)"));
    eprintln!("銷售額:   {}", qr.prefix.sales_amount);
    eprintln!("含稅總額: {}", qr.prefix.total_amount);
    if !qr.items.is_empty() {
        eprintln!("品項:");
        for item in &qr.items {
            eprintln!("  {} × {} @ {}", item.name, item.quantity, item.unit_price);
        }
    }
    Ok(())
}

fn cmd_bank(file: &PathBuf, output: Option<PathBuf>) -> anyhow::Result<()> {
    let data = std::fs::read(file)?;
    // 處理 BOM
    let text = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &data[3..]
    } else {
        &data
    };
    let transactions = bank::parse_bank_csv(text)?;
    eprintln!("解析 {} 筆交易", transactions.len());

    let json = serde_json::to_string_pretty(&transactions)?;
    if let Some(out_path) = output {
        std::fs::write(&out_path, &json)?;
        eprintln!("已儲存至 {}", out_path.display());
    } else {
        println!("{json}");
    }

    Ok(())
}

fn cmd_export(file: &PathBuf, system: &str, output: &PathBuf) -> anyhow::Result<()> {
    let content = std::fs::read_to_string(file)?;
    let invoices: Vec<invoice::Invoice> = serde_json::from_str(&content)?;

    let sys = match system {
        "wenzhong" | "文中" => export::System::WenZhong,
        "digiwin" | "鼎新" => export::System::Digiwin,
        _ => export::System::Generic,
    };

    let mut buf = Vec::new();
    buf.extend_from_slice(&[0xEF, 0xBB, 0xBF]); // BOM for Excel
    export::export_accounting_csv(&mut buf, &invoices, sys)?;
    std::fs::write(output, &buf)?;

    eprintln!("已匯出 {} 張發票分錄至 {}", invoices.len(), output.display());
    Ok(())
}

async fn cmd_serve(port: u16, open_browser: bool) -> anyhow::Result<()> {
    let state = Arc::new(api::AppState {});
    let app = api::router()
        .with_state(state)
        .layer(CorsLayer::permissive());

    let addr = format!("0.0.0.0:{port}");
    let url = format!("http://localhost:{port}");
    eprintln!("\n  DocRush 已啟動 → {url}\n");

    if open_browser {
        let _ = std::process::Command::new("open").arg(&url).spawn();
    }

    let listener = TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
