# VaultEngine — Financial Ledger & Fraud Detection Engine (Rust)

A financial ledger written in Rust, structured as a monorepo with two deployment architectures sharing identical accounting and fraud-prevention invariants.

**Live Interactive Demo (Cloudflare Workers + WebAssembly):** https://vault-engine-worker.vaultengine.workers.dev

## Core Financial Invariants
* **Zero Floating-Point Errors:** Balances and transfers use signed 64-bit integer cents (`i64`) with overflow protection.
* **Idempotency Enforcement:** Every transaction requires a unique idempotency key; duplicate retries are rejected to prevent double-spending.
* **Rule-Based Fraud Guard:** Blocks transactions breaching configured risk thresholds (`$10,000.00` single-transaction limit) before ledger state mutates.
* **Typed Domain Errors:** Distinct error variants map to deterministic handling (and semantic HTTP status codes `400`, `403`, `404`, `409` on the edge API).

## Repository Architecture

| Module | Runtime | Concurrency & Persistence | Purpose |
| :--- | :--- | :--- | :--- |
| [`cli-ledger/`](./cli-ledger) | Native Rust Binary | `std::thread`, `Arc<RwLock<T>>`, append-only disk Write-Ahead Log (`WAL`) | Multithreaded simulation & crash recovery |
| [`cloudflare-worker/`](./cloudflare-worker) | Rust compiled to WebAssembly (`wasm32`) | Serverless HTTP REST API + Cloudflare Workers KV + embedded web dashboard | Live publicly testable edge deployment |

> **Production Consistency Note:** The live demo uses Cloudflare Workers KV for zero-cost global persistence. Because KV is eventually consistent, a high-concurrency production deployment on Cloudflare would serialize ledger mutations through a strongly consistent **Cloudflare Durable Object**.

## Running Locally

### 1. Native Multithreaded CLI Engine
```bash
cd cli-ledger
cargo test
cargo run
```

### 2. Cloudflare Workers Edge API (WebAssembly)
```bash
cd cloudflare-worker
cargo test
npx wrangler dev
```

## Edge API Endpoints
* `GET /` — Interactive web dashboard for testing transfers, idempotency retries, and fraud blocking
* `GET /api/state` — Returns all accounts and the append-only audit log
* `POST /api/accounts` — Creates a new account (`{ "id": "ACC-CHARLIE", "owner": "Charlie" }`)
* `POST /api/transactions` — Executes a `deposit`, `withdrawal`, or `transfer` in integer cents
* `POST /api/reset` — Resets the demo ledger to its seeded state
