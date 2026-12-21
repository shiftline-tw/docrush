use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("QR 解碼失敗: {0}")]
    QrDecode(String),

    #[error("發票格式錯誤: {0}")]
    InvoiceFormat(String),

    #[error("欄位缺失: {0}")]
    MissingField(String),

    #[error("CSV 錯誤: {0}")]
    Csv(String),

    #[error("IO 錯誤: {0}")]
    Io(#[from] std::io::Error),

    #[error("圖片處理錯誤: {0}")]
    Image(String),
}

pub type Result<T> = std::result::Result<T, Error>;
