use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAX_TX_LIMIT_CENTS: i64 = 1_000_000; // $10,000.00 single-tx fraud limit

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub owner: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TransactionKind {
    Deposit { to: String },
    Withdrawal { from: String },
    Transfer { from: String, to: String },
}

#[derive(Debug, Clone, Deserialize)]
pub struct TransactionRequest {
    pub id: String,
    pub tx_type: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq: u64,
    pub tx_id: String,
    pub kind: TransactionKind,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerState {
    pub accounts: HashMap<String, Account>,
    pub processed_tx_ids: HashSet<String>,
    pub audit_log: Vec<AuditEntry>,
    pub max_tx_limit_cents: i64,
}

#[derive(Debug)]
pub enum LedgerError {
    InvalidInput(String),
    AccountAlreadyExists(String),
    AccountNotFound(String),
    InsufficientFunds {
        account_id: String,
        balance: i64,
        requested: i64,
    },
    InvalidAmount(i64),
    DuplicateTransaction(String),
    FraudDetected(String),
    Overflow,
}

impl LedgerError {
    pub fn status_code(&self) -> u16 {
        match self {
            LedgerError::InvalidInput(_)
            | LedgerError::InsufficientFunds { .. }
            | LedgerError::InvalidAmount(_)
            | LedgerError::Overflow => 400,
            LedgerError::FraudDetected(_) => 403,
            LedgerError::AccountNotFound(_) => 404,
            LedgerError::AccountAlreadyExists(_) | LedgerError::DuplicateTransaction(_) => 409,
        }
    }

    pub fn message(&self) -> String {
        match self {
            LedgerError::InvalidInput(msg) => msg.clone(),
            LedgerError::AccountAlreadyExists(id) => format!("Account '{}' already exists", id),
            LedgerError::AccountNotFound(id) => format!("Account '{}' not found", id),
            LedgerError::InsufficientFunds {
                account_id,
                balance,
                requested,
            } => format!(
                "Insufficient funds in '{}': balance is ${:.2}, requested ${:.2}",
                account_id,
                *balance as f64 / 100.0,
                *requested as f64 / 100.0
            ),
            LedgerError::InvalidAmount(amt) => {
                format!("Invalid amount {} cents (must be greater than 0)", amt)
            }
            LedgerError::DuplicateTransaction(id) => {
                format!("Duplicate transaction blocked (Idempotency Key: '{}')", id)
            }
            LedgerError::FraudDetected(reason) => format!("Fraud rule triggered: {}", reason),
            LedgerError::Overflow => "Arithmetic overflow detected".to_string(),
        }
    }
}

impl LedgerState {
    /// Creates a pre-seeded demo ledger with two accounts.
    pub fn seeded() -> Self {
        let mut state = Self {
            accounts: HashMap::new(),
            processed_tx_ids: HashSet::new(),
            audit_log: Vec::new(),
            max_tx_limit_cents: MAX_TX_LIMIT_CENTS,
        };

        let _ = state.create_account("ACC-ALICE".into(), "Alice".into());
        let _ = state.create_account("ACC-BOB".into(), "Bob".into());

        let _ = state.apply_transaction(TransactionRequest {
            id: "SEED-DEPOSIT-ALICE".into(),
            tx_type: "deposit".into(),
            from: None,
            to: Some("ACC-ALICE".into()),
            amount_cents: 100_000, // $1,000.00
        });
        let _ = state.apply_transaction(TransactionRequest {
            id: "SEED-DEPOSIT-BOB".into(),
            tx_type: "deposit".into(),
            from: None,
            to: Some("ACC-BOB".into()),
            amount_cents: 25_000, // $250.00
        });

        state
    }

    pub fn create_account(&mut self, id: String, owner: String) -> Result<Account, LedgerError> {
        let id = id.trim().to_uppercase();
        let owner = owner.trim().to_string();

        if id.is_empty() || owner.is_empty() {
            return Err(LedgerError::InvalidInput(
                "Account ID and owner name are required".into(),
            ));
        }
        if self.accounts.contains_key(&id) {
            return Err(LedgerError::AccountAlreadyExists(id));
        }

        let account = Account {
            id: id.clone(),
            owner,
            balance_cents: 0,
        };
        self.accounts.insert(id, account.clone());
        Ok(account)
    }

    pub fn apply_transaction(&mut self, req: TransactionRequest) -> Result<AuditEntry, LedgerError> {
        let tx_id = req.id.trim().to_string();
        if tx_id.is_empty() {
            return Err(LedgerError::InvalidInput(
                "Transaction idempotency key is required".into(),
            ));
        }

        // 1. Amount validation
        if req.amount_cents <= 0 {
            return Err(LedgerError::InvalidAmount(req.amount_cents));
        }

        // 2. Idempotency check
        if self.processed_tx_ids.contains(&tx_id) {
            return Err(LedgerError::DuplicateTransaction(tx_id));
        }

        // 3. Fraud threshold check
        if req.amount_cents > self.max_tx_limit_cents {
            return Err(LedgerError::FraudDetected(format!(
                "Amount ${:.2} exceeds max single-transaction limit of ${:.2}",
                req.amount_cents as f64 / 100.0,
                self.max_tx_limit_cents as f64 / 100.0
            )));
        }

        // 4. Parse strongly typed transaction kind
        let kind = match req.tx_type.to_lowercase().as_str() {
            "deposit" => {
                let to = req
                    .to
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| LedgerError::InvalidInput("Missing 'to' account".into()))?;
                TransactionKind::Deposit { to }
            }
            "withdrawal" => {
                let from = req
                    .from
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| LedgerError::InvalidInput("Missing 'from' account".into()))?;
                TransactionKind::Withdrawal { from }
            }
            "transfer" => {
                let from = req
                    .from
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| LedgerError::InvalidInput("Missing 'from' account".into()))?;
                let to = req
                    .to
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| LedgerError::InvalidInput("Missing 'to' account".into()))?;
                if from == to {
                    return Err(LedgerError::InvalidInput(
                        "Cannot transfer to the same account".into(),
                    ));
                }
                TransactionKind::Transfer { from, to }
            }
            other => {
                return Err(LedgerError::InvalidInput(format!(
                    "Unsupported tx_type '{}' (use deposit, withdrawal, or transfer)",
                    other
                )));
            }
        };

        // 5. Atomic state transition using checked integer arithmetic
        match &kind {
            TransactionKind::Deposit { to } => {
                let acc = self
                    .accounts
                    .get_mut(to)
                    .ok_or_else(|| LedgerError::AccountNotFound(to.clone()))?;
                acc.balance_cents = acc
                    .balance_cents
                    .checked_add(req.amount_cents)
                    .ok_or(LedgerError::Overflow)?;
            }
            TransactionKind::Withdrawal { from } => {
                let acc = self
                    .accounts
                    .get_mut(from)
                    .ok_or_else(|| LedgerError::AccountNotFound(from.clone()))?;
                if acc.balance_cents < req.amount_cents {
                    return Err(LedgerError::InsufficientFunds {
                        account_id: from.clone(),
                        balance: acc.balance_cents,
                        requested: req.amount_cents,
                    });
                }
                acc.balance_cents -= req.amount_cents;
            }
            TransactionKind::Transfer { from, to } => {
                let sender_balance = self
                    .accounts
                    .get(from)
                    .ok_or_else(|| LedgerError::AccountNotFound(from.clone()))?
                    .balance_cents;

                let receiver_balance = self
                    .accounts
                    .get(to)
                    .ok_or_else(|| LedgerError::AccountNotFound(to.clone()))?
                    .balance_cents;

                if sender_balance < req.amount_cents {
                    return Err(LedgerError::InsufficientFunds {
                        account_id: from.clone(),
                        balance: sender_balance,
                        requested: req.amount_cents,
                    });
                }

                let new_receiver_balance = receiver_balance
                    .checked_add(req.amount_cents)
                    .ok_or(LedgerError::Overflow)?;

                self.accounts.get_mut(from).unwrap().balance_cents =
                    sender_balance - req.amount_cents;
                self.accounts.get_mut(to).unwrap().balance_cents = new_receiver_balance;
            }
        }

        // 6. Commit idempotency key and append to audit log
        self.processed_tx_ids.insert(tx_id.clone());
        let entry = AuditEntry {
            seq: (self.audit_log.len() as u64) + 1,
            tx_id,
            kind,
            amount_cents: req.amount_cents,
        };
        self.audit_log.push(entry.clone());
        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transfer_and_exact_cents() {
        let mut ledger = LedgerState::seeded();
        ledger
            .apply_transaction(TransactionRequest {
                id: "TX-1".into(),
                tx_type: "transfer".into(),
                from: Some("ACC-ALICE".into()),
                to: Some("ACC-BOB".into()),
                amount_cents: 12_345, // $123.45
            })
            .unwrap();

        assert_eq!(ledger.accounts["ACC-ALICE"].balance_cents, 87_655);
        assert_eq!(ledger.accounts["ACC-BOB"].balance_cents, 37_345);
    }

    #[test]
    fn test_idempotency_blocks_duplicate() {
        let mut ledger = LedgerState::seeded();
        let req = TransactionRequest {
            id: "IDEM-KEY-1".into(),
            tx_type: "deposit".into(),
            from: None,
            to: Some("ACC-BOB".into()),
            amount_cents: 5_000,
        };
        ledger.apply_transaction(req.clone()).unwrap();
        let err = ledger.apply_transaction(req).unwrap_err();
        assert_eq!(err.status_code(), 409);
    }

    #[test]
    fn test_fraud_blocks_large_tx() {
        let mut ledger = LedgerState::seeded();
        let err = ledger
            .apply_transaction(TransactionRequest {
                id: "FRAUD-1".into(),
                tx_type: "deposit".into(),
                from: None,
                to: Some("ACC-ALICE".into()),
                amount_cents: 1_500_000, // $15,000.00
            })
            .unwrap_err();
        assert_eq!(err.status_code(), 403);
    }
}