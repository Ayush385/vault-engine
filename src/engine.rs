use crate::error::LedgerError;
use crate::models::{Account, Transaction, TransactionType};
use crate::storage::WriteAheadLog;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

struct LedgerState {
    accounts: HashMap<String, Account>,
    processed_tx_ids: HashSet<String>,
    wal: Option<WriteAheadLog>,
    max_tx_limit_cents: i64,
}

#[derive(Clone)]
pub struct LedgerEngine {
    state: Arc<RwLock<LedgerState>>,
}

impl LedgerEngine {
    /// Initializes the ledger. If `wal_path` is provided, replays existing logs.
    pub fn new(wal_path: Option<&str>, max_tx_limit_cents: i64) -> Result<Self, LedgerError> {
        let wal = match wal_path {
            Some(path) => Some(WriteAheadLog::new(path)?),
            None => None,
        };

        let mut state = LedgerState {
            accounts: HashMap::new(),
            processed_tx_ids: HashSet::new(),
            wal,
            max_tx_limit_cents,
        };

        // Recover state from WAL if available
        if let Some(ref log) = state.wal {
            let past_txs = log.load_all()?;
            for tx in past_txs {
                // Auto-create accounts if replaying from a cold start
                Self::ensure_accounts_exist_for_replay(&mut state, &tx);
                let _ = Self::apply_transaction_internal(&mut state, &tx, false);
            }
        }

        Ok(Self {
            state: Arc::new(RwLock::new(state)),
        })
    }

    pub fn create_account(&self, id: String, owner: String) -> Result<Account, LedgerError> {
        let mut state = self.state.write().unwrap();
        if state.accounts.contains_key(&id) {
            return Err(LedgerError::AccountAlreadyExists(id));
        }

        let account = Account {
            id: id.clone(),
            owner,
            balance_cents: 0,
            created_at: Utc::now(),
        };

        state.accounts.insert(id, account.clone());
        Ok(account)
    }

    pub fn get_balance(&self, account_id: &str) -> Result<i64, LedgerError> {
        let state = self.state.read().unwrap();
        state
            .accounts
            .get(account_id)
            .map(|acc| acc.balance_cents)
            .ok_or_else(|| LedgerError::AccountNotFound(account_id.to_string()))
    }

    pub fn process_transaction(&self, tx: Transaction) -> Result<(), LedgerError> {
        let mut state = self.state.write().unwrap();
        Self::apply_transaction_internal(&mut state, &tx, true)
    }

    fn apply_transaction_internal(
        state: &mut LedgerState,
        tx: &Transaction,
        persist: bool,
    ) -> Result<(), LedgerError> {
        // 1. Validate amount
        if tx.amount_cents <= 0 {
            return Err(LedgerError::InvalidAmount(tx.amount_cents));
        }

        // 2. Idempotency check
        if state.processed_tx_ids.contains(&tx.id) {
            return Err(LedgerError::DuplicateTransaction(tx.id.clone()));
        }

        // 3. Fraud Rule check
        if tx.amount_cents > state.max_tx_limit_cents {
            return Err(LedgerError::FraudDetected(format!(
                "Amount {} cents exceeds max single-transaction limit of {} cents",
                tx.amount_cents, state.max_tx_limit_cents
            )));
        }

        // 4. Execute state transition
        match &tx.tx_type {
            TransactionType::Deposit { to } => {
                let acc = state
                    .accounts
                    .get_mut(to)
                    .ok_or_else(|| LedgerError::AccountNotFound(to.clone()))?;
                acc.balance_cents += tx.amount_cents;
            }
            TransactionType::Withdrawal { from } => {
                let acc = state
                    .accounts
                    .get_mut(from)
                    .ok_or_else(|| LedgerError::AccountNotFound(from.clone()))?;
                if acc.balance_cents < tx.amount_cents {
                    return Err(LedgerError::InsufficientFunds {
                        account_id: from.clone(),
                        balance: acc.balance_cents,
                        requested: tx.amount_cents,
                    });
                }
                acc.balance_cents -= tx.amount_cents;
            }
            TransactionType::Transfer { from, to } => {
                // Verify both accounts exist and sender has funds before mutating
                let sender_balance = state
                    .accounts
                    .get(from)
                    .ok_or_else(|| LedgerError::AccountNotFound(from.clone()))?
                    .balance_cents;

                if !state.accounts.contains_key(to) {
                    return Err(LedgerError::AccountNotFound(to.clone()));
                }

                if sender_balance < tx.amount_cents {
                    return Err(LedgerError::InsufficientFunds {
                        account_id: from.clone(),
                        balance: sender_balance,
                        requested: tx.amount_cents,
                    });
                }

                state.accounts.get_mut(from).unwrap().balance_cents -= tx.amount_cents;
                state.accounts.get_mut(to).unwrap().balance_cents += tx.amount_cents;
            }
        }

        // 5. Persist to WAL before finalizing
        if persist {
            if let Some(ref wal) = state.wal {
                wal.append(tx)?;
            }
        }

        state.processed_tx_ids.insert(tx.id.clone());
        Ok(())
    }

    fn ensure_accounts_exist_for_replay(state: &mut LedgerState, tx: &Transaction) {
        let mut insert_if_missing = |id: &String| {
            state.accounts.entry(id.clone()).or_insert_with(|| Account {
                id: id.clone(),
                owner: "Recovered Account".to_string(),
                balance_cents: 0,
                created_at: Utc::now(),
            });
        };

        match &tx.tx_type {
            TransactionType::Deposit { to } => insert_if_missing(to),
            TransactionType::Withdrawal { from } => insert_if_missing(from),
            TransactionType::Transfer { from, to } => {
                insert_if_missing(from);
                insert_if_missing(to);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deposit_and_transfer() {
        let engine = LedgerEngine::new(None, 1_000_000).unwrap();
        engine.create_account("acc1".into(), "Alice".into()).unwrap();
        engine.create_account("acc2".into(), "Bob".into()).unwrap();

        let dep = Transaction::new("tx1".into(), TransactionType::Deposit { to: "acc1".into() }, 50_000);
        engine.process_transaction(dep).unwrap();

        let transfer = Transaction::new(
            "tx2".into(),
            TransactionType::Transfer { from: "acc1".into(), to: "acc2".into() },
            20_000,
        );
        engine.process_transaction(transfer).unwrap();

        assert_eq!(engine.get_balance("acc1").unwrap(), 30_000);
        assert_eq!(engine.get_balance("acc2").unwrap(), 20_000);
    }

    #[test]
    fn test_idempotency_prevents_double_spend() {
        let engine = LedgerEngine::new(None, 1_000_000).unwrap();
        engine.create_account("acc1".into(), "Alice".into()).unwrap();

        let dep = Transaction::new("same-key".into(), TransactionType::Deposit { to: "acc1".into() }, 10_000);
        engine.process_transaction(dep.clone()).unwrap();

        let second_attempt = engine.process_transaction(dep);
        assert!(matches!(second_attempt, Err(LedgerError::DuplicateTransaction(_))));
        assert_eq!(engine.get_balance("acc1").unwrap(), 10_000);
    }

    #[test]
    fn test_fraud_detection_blocks_large_tx() {
        let engine = LedgerEngine::new(None, 50_000).unwrap(); // $500 limit
        engine.create_account("acc1".into(), "Alice".into()).unwrap();

        let suspicious = Transaction::new("tx-fraud".into(), TransactionType::Deposit { to: "acc1".into() }, 100_000);
        let result = engine.process_transaction(suspicious);
        assert!(matches!(result, Err(LedgerError::FraudDetected(_))));
    }
}