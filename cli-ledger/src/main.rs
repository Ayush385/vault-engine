mod engine;
mod error;
mod models;
mod storage;

use engine::LedgerEngine;
use models::{Transaction, TransactionType};
use std::thread;
use uuid::Uuid;

fn main() {
    println!("=== Starting VaultEngine ===\n");

    // Initialize engine with Write-Ahead Log and a $10,000.00 (1,000,000 cents) fraud limit
    let wal_file = "ledger_wal.jsonl";
    let engine = LedgerEngine::new(Some(wal_file), 1_000_000)
        .expect("Failed to initialize LedgerEngine");

    // 1. Create Accounts (ignore error if already recovered from WAL)
    let _ = engine.create_account("ACC-ALICE".into(), "Alice".into());
    let _ = engine.create_account("ACC-BOB".into(), "Bob".into());

    // 2. Initial Deposit of $1,000.00 (100,000 cents)
    let init_tx = Transaction::new(
        "INIT-DEPOSIT-001".into(),
        TransactionType::Deposit { to: "ACC-ALICE".into() },
        100_000,
    );

    match engine.process_transaction(init_tx.clone()) {
        Ok(_) => println!("[OK] Initial deposit of $1,000.00 to ACC-ALICE"),
        Err(e) => println!("[INFO] Initial deposit skipped: {}", e),
    }

    // 3. Test Idempotency (Re-submitting the exact same transaction)
    match engine.process_transaction(init_tx) {
        Ok(_) => println!("[UNEXPECTED] Duplicate succeeded"),
        Err(e) => println!("[PASS] Idempotency check caught duplicate: {}", e),
    }

    // 4. Test Fraud Detection ($15,000.00 exceeds $10,000.00 limit)
    let fraud_tx = Transaction::new(
        Uuid::new_v4().to_string(),
        TransactionType::Deposit { to: "ACC-BOB".into() },
        1_500_000,
    );
    match engine.process_transaction(fraud_tx) {
        Ok(_) => println!("[UNEXPECTED] Fraudulent tx succeeded"),
        Err(e) => println!("[PASS] Fraud engine blocked tx: {}", e),
    }

    // 5. Concurrent Multi-Threaded Transfers (5 threads x $10.00 each)
    println!("\nSpawning 5 concurrent threads transferring $10.00 each from Alice to Bob...");
    let mut handles = vec![];

    for i in 1..=5 {
        let engine_clone = engine.clone();
        let handle = thread::spawn(move || {
            let tx = Transaction::new(
                Uuid::new_v4().to_string(),
                TransactionType::Transfer {
                    from: "ACC-ALICE".into(),
                    to: "ACC-BOB".into(),
                },
                1_000, // $10.00
            );
            match engine_clone.process_transaction(tx) {
                Ok(_) => println!("  [Thread {}] Transfer of $10.00 committed.", i),
                Err(e) => println!("  [Thread {}] Transfer failed: {}", i, e),
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    // 6. Final Balances
    let alice_bal = engine.get_balance("ACC-ALICE").unwrap() as f64 / 100.0;
    let bob_bal = engine.get_balance("ACC-BOB").unwrap() as f64 / 100.0;

    println!("\n=== Final Account Balances ===");
    println!("ACC-ALICE: ${:.2}", alice_bal);
    println!("ACC-BOB:   ${:.2}", bob_bal);
    println!("\nAll committed transactions persisted to '{}'.", wal_file);
}