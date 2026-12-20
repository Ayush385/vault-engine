use thiserror::Error;

#[derive(Error, Debug)]
pub enum LedgerError {
    #[error("Account '{0}' already exists")]
    AccountAlreadyExists(String),

    #[error("Account '{0}' not found")]
    AccountNotFound(String),

    #[error("Insufficient funds in account '{account_id}': balance is {balance}, requested {requested}")]
    InsufficientFunds {
        account_id: String,
        balance: i64,
        requested: i64,
    },

    #[error("Invalid transaction amount: {0} (must be greater than 0)")]
    InvalidAmount(i64),

    #[error("Duplicate transaction detected (Idempotency Key: {0})")]
    DuplicateTransaction(String),

    #[error("Transaction flagged as potential fraud: {0}")]
    FraudDetected(String),

    #[error("Storage I/O error: {0}")]
    StorageError(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}