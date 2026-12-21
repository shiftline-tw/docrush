use docrush::bank;
use docrush::export;
use docrush::invoice;

#[test]
fn test_full_qr_to_export_pipeline() {
    // 模擬完整流程：QR 解碼 → 驗證 → 匯出

    // 1. 解析 QR Code
    let left = "AB112233441150831999900000144000001540000000004595252ydXZt4LAN1UHN/j1juVcRA==:**********:2:2:1:乾電池:1:105:口罩:1:210";
    let qr = invoice::parse_qr_left(left).unwrap();

    assert_eq!(qr.prefix.invoice_number, "AB-11223344");
    assert_eq!(qr.prefix.sales_amount, 324);
    assert_eq!(qr.prefix.total_amount, 340);
    assert_eq!(qr.items.len(), 2);

    // 2. 轉換為 Invoice 並驗證
    let tax_amount = qr.prefix.total_amount - qr.prefix.sales_amount;
    let mut inv = invoice::Invoice {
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
            roc_year: 115,
            start_month: 7,
            end_month: 8,
        },
        direction: invoice::TaxDirection::Input,
        tax_type: invoice::TaxType::Taxable,
        validation: vec![],
    };
    invoice::validate::validate_invoice(&mut inv);

    // 統編 04595252 應該通過驗證
    assert!(
        !inv.validation.iter().any(|v| v.code == "INVALID_SELLER_TAX_ID"),
        "04595252 should be valid"
    );

    // 3. 匯出 CSV
    let invoices = vec![inv];
    let mut buf = Vec::new();
    export::export_accounting_csv(&mut buf, &invoices, export::System::Generic).unwrap();
    let csv_str = String::from_utf8(buf).unwrap();

    // 進項分錄應有：借 進貨 324, 借 進項稅額 16, 貸 應付帳款 340
    assert!(csv_str.contains("進貨"));
    assert!(csv_str.contains("進項稅額"));
    assert!(csv_str.contains("應付帳款"));
    assert!(csv_str.contains("324"));
    assert!(csv_str.contains("340"));
}

#[test]
fn test_bank_csv_parsing() {
    let csv_data = include_str!("fixtures/bank_sample.csv");
    let txns = bank::parse_bank_csv(csv_data.as_bytes()).unwrap();

    assert_eq!(txns.len(), 12);
    assert_eq!(txns[0].description, "薪資轉帳");
    assert_eq!(txns[0].credit, Some(85000));
    assert!(txns[0].debit.is_none());
    assert_eq!(txns[1].description, "辦公室租金");
    assert_eq!(txns[1].debit, Some(25000));
}

#[test]
fn test_barcode_parsing() {
    let data = invoice::parse_barcode("11508AB123456789999").unwrap();
    assert_eq!(data.period.roc_year, 115);
    assert_eq!(data.period.start_month, 7);
    assert_eq!(data.period.end_month, 8);
    assert_eq!(data.invoice_number, "AB-12345678");
}

#[test]
fn test_tax_id_validation() {
    assert!(invoice::validate_tax_id("04595252"));
    assert!(invoice::validate_tax_id("10458575"));
    assert!(!invoice::validate_tax_id("00000000"));
    assert!(!invoice::validate_tax_id("12345"));
}

#[test]
fn test_vat_export() {
    let inv = invoice::Invoice {
        number: "AB-12345678".into(),
        date: chrono::NaiveDate::from_ymd_opt(2026, 8, 15).unwrap(),
        seller_tax_id: "04595252".into(),
        buyer_tax_id: None,
        sales_amount: 1000,
        total_amount: 1050,
        tax_amount: 50,
        items: vec![],
        random_code: "1234".into(),
        period: invoice::InvoicePeriod { roc_year: 115, start_month: 7, end_month: 8 },
        direction: invoice::TaxDirection::Input,
        tax_type: invoice::TaxType::Taxable,
        validation: vec![],
    };

    let mut buf = Vec::new();
    export::export_vat_csv(&mut buf, &[inv]).unwrap();
    let csv_str = String::from_utf8(buf).unwrap();

    assert!(csv_str.contains("進項"));
    assert!(csv_str.contains("AB-12345678"));
    assert!(csv_str.contains("04595252"));
    assert!(csv_str.contains("1000"));
    assert!(csv_str.contains("50"));
    assert!(csv_str.contains("應稅"));
}
