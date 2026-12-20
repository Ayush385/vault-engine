# VaultEngine

A thread-safe, concurrent financial transaction ledger and fraud detection engine built in Rust. Designed to demonstrate core backend and systems engineering principles including exact integer arithmetic, idempotency, lock-based concurrency, and crash recovery via a Write-Ahead Log (WAL).

## Key Features

- **Zero Floating-Point Precision Errors:** All monetary values are stored and processed in integer cents (`i64`) rather than `f64`, eliminating binary rounding inaccuracies.
- **Idempotency Guarantees:** Every transaction requires a unique idempotency key (`id`), preventing duplicate processing or double-spending during network retries.
- **Thread-Safe Concurrency:** Uses `Arc<RwLock<LedgerState>>` to allow concurrent read access for balance queries while enforcing strict mutual exclusion for state-mutating writes.
- **Crash Recovery (Write-Ahead Log):** Committed transactions are appended to a JSON Lines (`ledger_wal.jsonl`) file and flushed to disk. On startup, the engine replays the log to deterministically reconstruct account states.
- **Rule-Based Fraud Detection:** Validates incoming transactions against configurable single-transaction thresholds before mutating balances.
- **Strongly Typed Error Handling:** Uses `thiserror` for clear, domain-specific error variants (`InsufficientFunds`, `DuplicateTransaction`, `FraudDetected`, etc.).

## Project Structure

```text
vault_engine/
├── Cargo.toml        # Project metadata and dependencies
└── src/
    ├── main.rs       # Entry point and multi-threaded transfer simulation
    ├── engine.rs     # Core ledger state, concurrency control, and unit tests
    ├── error.rs      # Custom domain error definitions
    ├── models.rs     # Account and Transaction data structures
    └── storage.rs    # Append-only Write-Ahead Log (WAL) persistence
