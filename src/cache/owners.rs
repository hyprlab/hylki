//! Which account the cached rows of each account id belong to, kept true
//! while accounts change places.
//!
//! An account's id is its place in the list, so removing one gives the
//! next account its id, and [`Cache::claim_accounts`] moves the cached rows
//! along. The worker of the account that held the id before can still be
//! finishing a write. Each worker's connection is bound to its account
//! here, and refuses any write once its id belongs to someone else. When
//! the rows could not be moved, the cache stays shut until they are.

use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::{params, OptionalExtension};

use super::schema::ACCOUNT_TABLES;
use super::Cache;

/// Set while the cached rows could not be matched to the accounts: an id
/// would read the rows of whichever account held it before.
static UNMATCHED: AtomicBool = AtomicBool::new(false);

fn refusal(why: String) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
        Some(why),
    )
}

/// The address as `account_owner` keeps it.
fn owner_key(email: &str) -> String {
    email.trim().to_lowercase()
}

impl Cache {
    /// Fails while the cached rows are not matched to the accounts.
    pub(super) fn matched() -> rusqlite::Result<()> {
        Self::matched_by(&UNMATCHED)
    }

    pub(super) fn matched_by(unmatched: &AtomicBool) -> rusqlite::Result<()> {
        if unmatched.load(Ordering::Acquire) {
            return Err(refusal(
                "the cached mail could not be matched to the accounts".into(),
            ));
        }
        Ok(())
    }

    /// A connection to match the rows on, open even while they are not.
    pub(crate) fn open_to_claim() -> rusqlite::Result<Cache> {
        Self::open_unchecked()
    }

    /// Match the cached rows to `accounts` (see [`Self::claim_accounts`]).
    /// Until a claim succeeds, no other connection opens: the app drops
    /// this one too when it fails.
    pub(crate) fn claim_for(&self, accounts: &[(u32, String)]) -> rusqlite::Result<()> {
        self.claim_flagging(accounts, &UNMATCHED)
    }

    pub(super) fn claim_flagging(
        &self,
        accounts: &[(u32, String)],
        unmatched: &AtomicBool,
    ) -> rusqlite::Result<()> {
        let claimed = self.claim_accounts(accounts);
        unmatched.store(claimed.is_err(), Ordering::Release);
        claimed
    }

    /// The cache as the worker of account `account_id`, at `email`, uses
    /// it. Fails when the rows at that id are not this account's, and every
    /// write through it fails once the id has gone to another account.
    pub(crate) fn open_for(account_id: u32, email: &str) -> rusqlite::Result<Cache> {
        let cache = Self::open()?;
        cache.serve_only(account_id, email)?;
        Ok(cache)
    }

    pub(super) fn serve_only(&self, account_id: u32, email: &str) -> rusqlite::Result<()> {
        let email = owner_key(email);
        let owner: Option<String> = self
            .conn
            .query_row(
                "SELECT email FROM account_owner WHERE account_id = ?1",
                [account_id],
                |r| r.get(0),
            )
            .optional()?;
        if owner.as_deref() != Some(email.as_str()) {
            return Err(refusal(format!(
                "the cached rows of account {account_id} belong to another account"
            )));
        }
        // Temporary: the table and its triggers belong to this connection
        // alone, so the app's own connection and the other workers' are free.
        self.conn.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS served (account_id INTEGER NOT NULL, email TEXT NOT NULL);
             DELETE FROM temp.served;",
        )?;
        self.conn.execute(
            "INSERT INTO temp.served (account_id, email) VALUES (?1, ?2)",
            params![account_id, email],
        )?;
        for table in ACCOUNT_TABLES {
            for op in ["INSERT", "UPDATE", "DELETE"] {
                self.conn.execute_batch(&format!(
                    "CREATE TEMP TRIGGER IF NOT EXISTS served_{table}_{op} BEFORE {op} ON main.{table} \
                     WHEN NOT EXISTS (SELECT 1 FROM main.account_owner o JOIN temp.served s \
                       ON o.account_id = s.account_id AND o.email = s.email) \
                     BEGIN SELECT RAISE(ABORT, 'the account id went to another account'); END;"
                ))?;
            }
        }
        Ok(())
    }
}
