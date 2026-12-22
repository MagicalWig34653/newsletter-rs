//! Where the bytes of a medium live. Everything that reads or writes them goes through [`MediaStorage`]; the link of
//! a medium (`/media/<token>/<file name>`) is made from the token and the name and never names a storage, so another
//! implementation (S3 later) changes no link. The only implementation now is the database ([`DatabaseStorage`]).
//!
//! Sizes are not asked from the storage: the medium keeps `bytes` and `previous_bytes` itself.
//!
//! Every call runs on the connection of the caller, so a change of a medium is one transaction: bytes and details are
//! stored together or not at all. A storage outside the database cannot roll back and has to keep the old files until
//! the transaction is committed.

use sqlx::MySqlConnection;

/// The current file of a medium, or the version before the last replace (kept 30 days).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Current,
    Previous,
}

// The trait is only used inside this crate, with static dispatch.
#[allow(async_fn_in_trait)]
pub trait MediaStorage {
    /// The bytes of the medium, `None` when the medium or the slot has none.
    async fn read(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
    ) -> Result<Option<Vec<u8>>, sqlx::Error>;
    async fn write(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
        bytes: &[u8],
    ) -> Result<(), sqlx::Error>;
    /// Drops the bytes of the slot (nothing happens when there are none).
    async fn remove(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
    ) -> Result<(), sqlx::Error>;
}

/// The bytes in the columns `data` and `previous_data` of the table `media`.
#[derive(Clone, Copy)]
pub struct DatabaseStorage;

impl MediaStorage for DatabaseStorage {
    async fn read(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
    ) -> Result<Option<Vec<u8>>, sqlx::Error> {
        let sql = match slot {
            Slot::Current => "SELECT data FROM media WHERE id = ?",
            Slot::Previous => "SELECT previous_data FROM media WHERE id = ?",
        };
        let row: Option<(Option<Vec<u8>>,)> =
            sqlx::query_as(sql).bind(id).fetch_optional(conn).await?;
        Ok(row.and_then(|(bytes,)| bytes))
    }

    async fn write(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
        bytes: &[u8],
    ) -> Result<(), sqlx::Error> {
        let sql = match slot {
            Slot::Current => "UPDATE media SET data = ? WHERE id = ?",
            Slot::Previous => "UPDATE media SET previous_data = ? WHERE id = ?",
        };
        sqlx::query(sql).bind(bytes).bind(id).execute(conn).await?;
        Ok(())
    }

    async fn remove(
        &self,
        conn: &mut MySqlConnection,
        id: u64,
        slot: Slot,
    ) -> Result<(), sqlx::Error> {
        let sql = match slot {
            Slot::Current => "UPDATE media SET data = NULL WHERE id = ?",
            Slot::Previous => "UPDATE media SET previous_data = NULL WHERE id = ?",
        };
        sqlx::query(sql).bind(id).execute(conn).await?;
        Ok(())
    }
}
