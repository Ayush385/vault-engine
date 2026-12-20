use crate::error::LedgerError;
use crate::models::Transaction;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

pub struct WriteAheadLog {
    path: PathBuf,
}

impl WriteAheadLog {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, LedgerError> {
        let path_buf = path.as_ref().to_path_buf();
        // Ensure the file exists
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path_buf)?;

        Ok(Self { path: path_buf })
    }

    /// Appends a single transaction as a JSON line and flushes to disk.
    pub fn append(&self, tx: &Transaction) -> Result<(), LedgerError> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;

        let json = serde_json::to_string(tx)?;
        writeln!(file, "{}", json)?;
        file.flush()?;
        Ok(())
    }

    /// Reads all persisted transactions for crash recovery.
    pub fn load_all(&self) -> Result<Vec<Transaction>, LedgerError> {
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut transactions = Vec::new();

        for line in reader.lines() {
            let line = line?;
            if !line.trim().is_empty() {
                let tx: Transaction = serde_json::from_str(&line)?;
                transactions.push(tx);
            }
        }

        Ok(transactions)
    }
}