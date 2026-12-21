# DocRush

台灣記帳士文件解析引擎 — Rust 寫的，快。

## 能做什麼

| 功能 | 輸入 | 輸出 |
|------|------|------|
| 電子發票 QR Code 解碼 | 發票照片 (jpg/png) | 結構化 JSON（號碼、日期、統編、金額、品項） |
| QR 字串直接解析 | 掃描器讀到的 QR 字串 | 同上 |
| 銀行對帳單解析 | 銀行匯出的 CSV | 交易紀錄 JSON |
| 會計分錄匯出 | 發票 JSON | 文中資訊 / 鼎新 / 通用 CSV |
| 營業稅明細匯出 | 發票 JSON | 401 表附件 CSV |

## 安裝

```bash
# 安裝 Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 編譯
cd docrush
cargo build --release

# 執行檔在 target/release/docrush
```

## 用法

### 掃描發票照片

```bash
# 單張
docrush scan invoice.jpg

# 多張，指定為進項
docrush scan *.jpg --direction input --output invoices.json

# 銷項
docrush scan *.jpg -d output -o sales.json
```

### 直接解析 QR 字串

```bash
# 如果你有條碼掃描器，直接把掃到的字串丟進來
docrush parse "AB111223341150831999900000144000001540000000004595252ydXZt4LAN1UHN/j1juVcRA==:**********:2:2:1:乾電池:1:105:口罩:1:210"
```

### 解析銀行對帳單

```bash
docrush bank statement.csv --output transactions.json
```

### 匯出會計分錄

```bash
# 文中資訊格式
docrush export invoices.json --system wenzhong --output entries.csv

# 鼎新格式
docrush export invoices.json --system digiwin --output entries.csv
```

### 啟動 API Server

```bash
docrush serve --port 3000

# 然後用 curl 測試
curl -X POST http://localhost:3000/v1/scan \
  -F "file=@invoice.jpg" \
  -G -d "direction=input"
```

## 記帳士工作流程

```
拍照/掃描發票 → docrush scan → invoices.json → docrush export → 匯入會計系統
                                                              ↘ 401 表明細 CSV
銀行對帳單 CSV → docrush bank → transactions.json → 核對用
```

## QR Code 格式（財政部規格 v1.9）

左側 QR Code 固定前綴 77 碼：

| 位置 | 長度 | 說明 |
|------|------|------|
| 0-9 | 10 | 發票字軌號碼（2英+8數） |
| 10-16 | 7 | 民國年日期（YYYMMDD） |
| 17-20 | 4 | 隨機碼 |
| 21-28 | 8 | 未稅銷售額（hex） |
| 29-36 | 8 | 含稅總額（hex） |
| 37-44 | 8 | 買方統編（消費者=00000000） |
| 45-52 | 8 | 賣方統編 |
| 53-76 | 24 | AES 加密驗證（Base64） |

後綴（冒號分隔）：`:營業人自行使用區:品目筆數:總筆數:編碼:品項...`

## 統編驗證

內建台灣統一編號加權乘積驗證法，自動標記無效統編。

## License

MIT
