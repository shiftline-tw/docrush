# 貢獻指南

感謝你有興趣為 DocRush 做出貢獻！

## 開始之前

1. Fork 這個專案
2. Clone 你的 fork：`git clone https://github.com/你的帳號/docrush.git`
3. 建立新分支：`git checkout -b feature/你的功能名稱`

## 開發環境

- Rust 1.85+（需要 edition 2024 支援）
- 安裝 Rust：https://rustup.rs

```bash
# 編譯
cargo build

# 執行測試
cargo test

# 程式碼檢查
cargo clippy -- -D warnings

# 啟動 Web 介面
cargo run -- serve
```

## 提交規範

- 請用中文或英文撰寫 commit message，清楚描述變更內容
- 一個 PR 只做一件事，方便 review
- 確保 `cargo test` 和 `cargo clippy -- -D warnings` 通過
- 如果新增功能，請附上對應的測試

## 可以幫忙的方向

- 改善發票解析的正確率和錯誤處理
- 新增更多會計系統的匯出格式
- 銀行對帳單的格式支援（各銀行 CSV 格式不同）
- UI/UX 改善
- 文件翻譯（英文版）
- 回報 bug 或提出功能建議

## 回報問題

請使用 [Issue 模板](https://github.com/shiftline-tw/docrush/issues/new/choose) 回報 bug 或提出功能建議。

## 授權

提交的程式碼將以 MIT License 授權。
