# Changelog

所有重要的版本變更都會記錄在這個檔案中。

## [0.3.0] - 2027-01-01

### 新增
- 銀行-發票核對功能（自動配對交易與發票）
- 合併付款偵測（subset-sum 演算法，多張發票加總 = 單筆入帳）
- 多重配對候選列表（金額相同多種組合時標記待確認）
- Excel 匯出：會計分錄 `.xlsx`
- Excel 匯出：核對報表 `.xlsx`（5 個工作表：已核對、待確認、未核對交易、未核對發票、摘要）
- REST API：`POST /v1/reconcile`（核對 JSON）
- REST API：`POST /v1/export/reconcile/xlsx`（核對報表下載）
- REST API：`POST /v1/export/accounting/xlsx`（分錄 Excel 下載）

### 改善
- 會計分錄匯出支援 CSV 和 Excel 雙格式
- 相容性表格更新（文中/鼎新/通用均支援 CSV + Excel）

## [0.2.0] - 2026-12-22

### 新增
- 手機版支援：拍照掃描發票按鈕（直接開相機）
- PWA 支援：加到主畫面像 App 一樣使用
- Service Worker 離線快取
- 手機版卡片式發票結果（取代表格）
- 解析成功自動跳轉結果頁
- 推廣網站改版：新增下載專區、手機版教學、平台圖示

### 改善
- 全面觸控優化（44px 最小點擊區域）
- iPhone 安全區域適配（瀏海 / Home Indicator）
- 匯出按鈕手機版全寬顯示
- 深色模式完整修正

## [0.1.3] - 2026-12-22

### 新增
- Web UI 深色模式 (Dark Mode)
- 「試用範例資料」按鈕
- Linux x86_64 建置支援
- OG 圖片（社群分享預覽）
- 導覽列 (Navigation bar)
- 使用情境區塊
- Homebrew 自動更新 workflow

### 改善
- macOS 建置改用 macos-14 runner
- 回饋連結從 email 改為 GitHub Discussions
- 新增 Homebrew 安裝方式到 README

## [0.1.2] - 2026-12-22

### 新增
- 線上試用版（部署於 Render.com）
- GitHub Pages 官方網站
- FAQ 常見問題頁面
- SEO 結構化資料（JSON-LD）
- Issue 模板（Bug Report / Feature Request）
- CONTRIBUTING 貢獻指南
- FUNDING.yml GitHub Sponsors

### 修正
- 修正 clippy 警告（is_multiple_of、collapsible if）
- 修正 Dockerfile glibc 版本不匹配問題
- 修正 GitHub Actions macOS runner 問題（改用 macos-13）

### 改善
- 完整改寫 README.md
- 新增 crates.io 發布用 metadata
- 新增 MIT LICENSE 檔案
- 新增 sitemap.xml 和 robots.txt

## [0.1.1] - 2026-12-21

### 新增
- GitHub Actions CI/CD 流程
- 自動化 Release 建置（macOS / Windows）
- Web UI 介面

## [0.1.0] - 2026-12-21

### 新增
- 統一發票 QR Code 解析（財政部 v1.9 規格）
- 銀行對帳單 CSV 匯入
- 會計分錄匯出（文中資訊、鼎新、通用 CSV）
- CLI 命令列工具
- Web 介面（axum 伺服器）
- REST API
