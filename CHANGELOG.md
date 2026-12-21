# Changelog

所有重要的版本變更都會記錄在這個檔案中。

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
