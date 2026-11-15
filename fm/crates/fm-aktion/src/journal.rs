//! The storage of an Aktion, as narrow as it can be: named blocks of bytes, read one at a time, written several at once or not at all. The host
//! (a Durable Object) keeps them in one table with one key; there is nothing here a rule could hide in.
//!
//! The free plan of the host counts every row written. [`MemJournal`] counts the same way, so tests can hold the numbers down.
use std::collections::BTreeMap;

/// Why the storage did not do it. Nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Failed(String),
    /// The host has used up what it may read or write today.
    Quota,
}

pub trait Journal {
    fn get(&mut self, key: &str) -> Result<Option<Vec<u8>>, Fault>;
    /// Write all of these blocks, or none of them.
    fn write(&mut self, puts: Vec<(String, Vec<u8>)>) -> Result<(), Fault>;
}

/// The stored world, the clock and the positions.
pub const WORLD: &str = "w";

/// The log is a ring: beat `no` lies in slot `no % ring`, and the newest beats overwrite the oldest. A row is never deleted.
pub fn log_key(slot: u64) -> String {
    format!("l/{slot:05}")
}

pub fn sheet_key(gebiet: &str, part: u32) -> String {
    format!("s/{gebiet}/{part:04}")
}

/// A journal in memory, for tests and for the simulation: it counts rows as the host's plan does, and fails when told to.
#[derive(Clone, Debug, Default)]
pub struct MemJournal {
    pub blocks: BTreeMap<String, Vec<u8>>,
    pub rows_read: u64,
    pub rows_written: u64,
    /// Calls of `write` that wrote something.
    pub writes: u64,
    /// Calls of `get` and `write` together.
    pub calls: u64,
    /// Fail the n-th call from now (1: the next one), reads and writes counted together.
    pub fail_in: Option<(u64, Fault)>,
}

impl MemJournal {
    fn tick(&mut self) -> Result<(), Fault> {
        self.calls += 1;
        match self.fail_in.take() {
            Some((1, fault)) => Err(fault),
            Some((n, fault)) => {
                self.fail_in = Some((n - 1, fault));
                Ok(())
            }
            None => Ok(()),
        }
    }
}

impl Journal for MemJournal {
    fn get(&mut self, key: &str) -> Result<Option<Vec<u8>>, Fault> {
        self.tick()?;
        let found = self.blocks.get(key).cloned();
        self.rows_read += u64::from(found.is_some());
        Ok(found)
    }

    fn write(&mut self, puts: Vec<(String, Vec<u8>)>) -> Result<(), Fault> {
        self.tick()?;
        self.rows_written += puts.len() as u64;
        self.writes += u64::from(!puts.is_empty());
        self.blocks.extend(puts);
        Ok(())
    }
}
