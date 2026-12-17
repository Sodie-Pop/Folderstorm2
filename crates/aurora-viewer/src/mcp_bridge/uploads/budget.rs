//! The user's one-time upload allowance, shared by all clients and profiles
//! of one account on this grid. A preferences rollback must never restore it.
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
use uuid::Uuid;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Budget(PathBuf);

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Balance {
    pub remaining: u32,
    generation: Uuid,
}

pub struct Charge {
    store: Budget,
    generation: Uuid,
    reserved: u32,
}

impl Budget {
    pub fn for_account(agent: Uuid, grid: &str, demo: bool) -> Option<Self> {
        if agent.is_nil() || (!demo && grid.is_empty()) {
            return None;
        }
        let root = if demo || cfg!(test) {
            crate::settings::config_dir()
        } else {
            crate::settings::default_config_root()
        };
        let grid = if demo { "demo" } else { grid };
        Some(Self(root.join("mcp-budgets").join(format!("{agent}-{grid}.json"))))
    }

    #[cfg(test)]
    pub fn test(dir: &std::path::Path) -> Self {
        Self(dir.join("budget.json"))
    }

    pub fn read(&self) -> io::Result<Balance> {
        match fs::read(&self.0) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Balance::default()),
            Err(e) => Err(e),
        }
    }

    fn update(&self, change: impl FnOnce(&mut Balance) -> io::Result<()>) -> io::Result<Balance> {
        fs::create_dir_all(self.0.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        // Lock a stable sibling since publishing replaces the data file.
        let lock = fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.with_extension("lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        let mut balance = self.read()?;
        change(&mut balance)?;
        crate::atomic_file::write(&self.0, &serde_json::to_vec(&balance)?)?;
        Ok(balance)
    }

    /// Only the confirmation dialog can replace the remaining amount.
    pub fn confirm(&self, before: Balance, remaining: u32) -> io::Result<()> {
        self.update(|balance| {
            if *balance != before {
                return Err(io::Error::other("budget changed during confirmation"));
            }
            *balance = Balance {
                remaining,
                generation: Uuid::new_v4(),
            };
            Ok(())
        })?;
        Ok(())
    }

    pub fn covers(&self, price: i32) -> bool {
        price > 0 && self.read().is_ok_and(|b| b.remaining >= price as u32)
    }

    /// Debit durably before the chargeable network command leaves the viewer.
    pub fn reserve(&self, reserved: u32) -> io::Result<Charge> {
        let balance = self.update(|balance| {
            balance.remaining = balance
                .remaining
                .checked_sub(reserved)
                .ok_or_else(|| io::Error::other("insufficient upload budget"))?;
            Ok(())
        })?;
        Ok(Charge {
            store: self.clone(),
            generation: balance.generation,
            reserved,
        })
    }
}

impl Charge {
    /// A lost reply keeps the reservation. A rejection refunds it, unless
    /// the user has already set a new budget in the meantime.
    pub fn settle(self, paid: u32) -> io::Result<()> {
        if paid == self.reserved {
            return Ok(());
        }
        self.store.update(|balance| {
            if balance.generation == self.generation {
                balance.remaining = balance.remaining.saturating_add(self.reserved).saturating_sub(paid);
            }
            Ok(())
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowance_is_shared_durable_and_old_refunds_cannot_refill_a_reset() {
        let dir = tempfile::tempdir().unwrap();
        let a = Budget::test(dir.path());
        let b = Budget::test(dir.path());
        assert!(!a.covers(1));
        a.confirm(Balance::default(), 15).unwrap();
        let before = b.read().unwrap();
        let charge = a.reserve(10).unwrap();
        assert!(b.reserve(10).is_err());
        assert!(b.confirm(before, 15).is_err());
        charge.settle(7).unwrap();
        assert_eq!(b.read().unwrap().remaining, 8);
        let outstanding = b.reserve(5).unwrap();
        a.confirm(a.read().unwrap(), 0).unwrap();
        outstanding.settle(0).unwrap();
        assert!(!b.covers(1));
        fs::write(&a.0, b"corrupt").unwrap();
        assert!(!a.covers(1));
        assert!(b.reserve(1).is_err());
    }
}
