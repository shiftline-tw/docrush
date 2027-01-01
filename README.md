<p align="center">
  <h1 align="center">DocRush</h1>
  <p align="center">
    免費開源的台灣發票解析工具，專為記帳士打造<br>
    <em>Free & open-source Taiwan invoice parser for bookkeepers</em>
  </p>
</p>

<p align="center">
  <a href="https://github.com/shiftline-tw/docrush/actions/workflows/ci.yml"><img src="https://github.com/shiftline-tw/docrush/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/shiftline-tw/docrush/releases/latest"><img src="https://img.shields.io/github/v/release/shiftline-tw/docrush?color=blue" alt="Release"></a>
  <a href="https://github.com/shiftline-tw/docrush/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="License"></a>
  <a href="https://docrush-xcf6.onrender.com"><img src="https://img.shields.io/badge/demo-線上試用-orange" alt="Demo"></a>
  <a href="https://crates.io/crates/docrush"><img src="https://img.shields.io/crates/v/docrush?color=e6522c" alt="crates.io"></a>
  <a href="https://docs.rs/docrush"><img src="https://img.shields.io/docsrs/docrush" alt="docs.rs"></a>
</p>

<p align="center">
  <a href="https://shiftline-tw.github.io/docrush/">官網</a> ·
  <a href="https://docrush-xcf6.onrender.com">線上試用</a> ·
  <a href="https://github.com/shiftline-tw/docrush/releases/latest">下載</a> ·
  <a href="https://crates.io/crates/docrush">crates.io</a>
</p>

---

## 為什麼需要 DocRush？

台灣記帳士每月處理數百張發票，手動 key-in 統編、金額、品項耗時又容易出錯。
DocRush 讓你用**拍照**或**掃描器**把發票資料秒轉成會計分錄，直接匯入你的會計系統。

- **< 1ms** 解析速度，不需等待
- **100% 離線**，資料不上傳，客戶隱私有保障
- **永久免費**，MIT 開源
- 支援**文中資訊**、**鼎新 (Digiwin)**、**通用 CSV**三大會計系統
- **銀行核對**：自動偵測合併付款，多重配對列出候選方案
- **Excel 匯出**：核對報表、會計分錄直接輸出 `.xlsx`

## 功能一覽

| 功能 | 輸入 | 輸出 |
|------|------|------|
| 電子發票 QR Code 解碼 | 發票照片 (JPG/PNG) | 結構化 JSON（號碼、日期、統編、金額、品項） |
| QR 字串直接解析 | 掃描器讀到的 QR 字串 | 同上 |
| 銀行對帳單解析 | 銀行匯出的 CSV | 交易紀錄 JSON |
| 銀行-發票核對 | 銀行 CSV + 發票清單 | 核對報表 JSON / Excel（含合併付款偵測） |
| 會計分錄匯出 | 發票 JSON | 文中資訊 / 鼎新 / 通用 CSV 或 Excel |
| 營業稅明細匯出 | 發票 JSON | 401 表附件 CSV |

## 快速開始

### 方法一：Homebrew 安裝（macOS 推薦）

```bash
brew tap shiftline-tw/tap
brew install docrush
docrush serve    # 開啟瀏覽器介面
```

### 方法二：直接下載

前往 [Releases 頁面](https://github.com/shiftline-tw/docrush/releases/latest) 下載：

| 平台 | 下載 |
|------|------|
| macOS (Apple Silicon) | `docrush-macos-aarch64.tar.gz` |
| macOS (Intel) | `docrush-macos-x86_64.tar.gz` |
| Windows | `docrush-windows-x86_64.zip` |

**macOS：**
```bash
tar xzf docrush-macos-*.tar.gz
./docrush serve    # 開啟瀏覽器介面
```

**Windows：**
解壓後執行 `docrush.exe serve`，瀏覽器開啟 http://localhost:3000

### 方法三：線上試用（零安裝）

直接到 **[docrush-xcf6.onrender.com](https://docrush-xcf6.onrender.com)** 開始使用。

> 免費方案首次載入可能需要 ~50 秒（冷啟動），之後即時回應。

### 方法四：cargo install

```bash
cargo install docrush
```

### 方法五：從原始碼編譯

```bash
# 安裝 Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 編譯 & 執行
git clone https://github.com/shiftline-tw/docrush.git
cd docrush
cargo build --release
./target/release/docrush serve
```

## 使用方式

### Web 介面（推薦）

```bash
docrush serve
```

瀏覽器自動開啟，拖放發票照片即可解析。

### 命令列

```bash
# 掃描發票照片
docrush scan invoice.jpg
docrush scan *.jpg --direction input --output invoices.json

# 直接解析 QR 字串（掃描器模式）
docrush parse "AB111223341150831..."

# 解析銀行對帳單
docrush bank statement.csv --output transactions.json

# 匯出會計分錄
docrush export invoices.json --system wenzhong --output entries.csv  # 文中資訊
docrush export invoices.json --system digiwin --output entries.csv   # 鼎新
docrush export invoices.json --system generic --output entries.csv   # 通用 CSV
```

### REST API

```bash
docrush serve --port 3000 --no-open

# 解析發票照片
curl -X POST http://localhost:3000/v1/scan \
  -F "file=@invoice.jpg" \
  -G -d "direction=input"

# 解析 QR 字串
curl -X POST http://localhost:3000/v1/parse \
  -H "Content-Type: application/json" \
  -d '{"qr_data": "AB111223341150831..."}'

# 銀行-發票核對（JSON）
curl -X POST http://localhost:3000/v1/reconcile \
  -H "Content-Type: application/json" \
  -d '{"transactions": [...], "invoices": [...]}'

# 核對報表下載（Excel）
curl -X POST http://localhost:3000/v1/export/reconcile/xlsx \
  -H "Content-Type: application/json" \
  -d '{"transactions": [...], "invoices": [...]}' -o reconciliation.xlsx

# 會計分錄下載（Excel）
curl -X POST http://localhost:3000/v1/export/accounting/xlsx \
  -H "Content-Type: application/json" \
  -d '[...]' -o entries.xlsx
```

## 記帳士工作流程

```
拍照/掃描發票 → docrush scan → invoices.json → docrush export → 匯入會計系統 (CSV/Excel)
                                      ↓                      ↘ 401 表明細 CSV
銀行對帳單 CSV → docrush bank → transactions.json
                                      ↓
                              /v1/reconcile → 核對報表 (JSON/Excel)
                                              ├── 已核對（單筆 / 合併付款）
                                              ├── 待確認（多重配對候選）
                                              └── 未核對（交易 / 發票）
```

## 相容性

| 會計系統 | 格式 |
|---------|------|
| 文中資訊 | ✅ 完整支援（~80% 市佔）CSV / Excel |
| 鼎新 Digiwin | ✅ 完整支援 CSV / Excel |
| 通用格式 | ✅ 任何系統可匯入 CSV / Excel |
| 401 營業稅申報 | ✅ 附件格式 CSV |
| 銀行核對報表 | ✅ JSON / Excel（含合併付款偵測） |

| 平台 | 支援 |
|------|------|
| macOS 11+ (Intel & Apple Silicon) | ✅ |
| Windows 10/11 | ✅ |
| Linux | ✅ (從原始碼編譯) |
| 瀏覽器 (線上版) | ✅ |

## 技術規格

- **語言：** Rust
- **解析格式：** 財政部電子發票 QR Code 規格 v1.9
- **民國年轉換：** 自動處理（民國 → 西元）
- **統編驗證：** 加權乘積法自動驗證
- **稅額驗算：** 自動比對銷售額 × 5%

## 自架部署

DocRush 提供 Docker 映像，可部署到任何雲端：

```bash
docker build -t docrush .
docker run -p 3000:3000 docrush
```

支援 Render、Railway、Fly.io 等免費雲端平台。

## 貢獻

歡迎提交 Issue 和 Pull Request！

- 🐛 [回報問題](https://github.com/shiftline-tw/docrush/issues/new)
- 💡 [功能建議](https://github.com/shiftline-tw/docrush/issues/new)

## License

[MIT](LICENSE) — 免費使用，包含商業用途。
