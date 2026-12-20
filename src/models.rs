use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub owner: String,
    pub balance_cents: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionType {
    Deposit { to: String },
    Withdrawal { from: String },
    Transfer { from: String, to: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String, // Acts as the Idempotency Key
    pub tx_type: TransactionType,
    pub amount_cents: i64,
    pub timestamp: DateTime<Utc>,
}

impl Transaction {
    pub fn new(id: String, tx_type: TransactionType, amount_cents: i64) -> Self {
        Self {
            id,
            tx_type,
            amount_cents,
            timestamp: Utc::now(),
        }
    }
}