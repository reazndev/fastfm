//! Account-scoped public mirrors, independent of ownership and write permissions.

use rusqlite::{OptionalExtension, params};

use crate::{AccountId, Result, Store, UserId};

const ACTIVE_FOLLOWS: &str = "SELECT f.user_id FROM profile_follows f
    LEFT JOIN accounts a ON a.id = f.account_id
    WHERE (f.account_id IS NULL OR a.status = 'active')";

impl Store {
    /// The sync worker needs one name for all active subscribers to a profile.
    pub async fn tracked_names(&self) -> Result<Vec<String>> {
        self.read(|conn| {
            let sql = format!("SELECT name FROM users WHERE id IN ({ACTIVE_FOLLOWS})");
            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Whether an active link or any follow still needs this mirror.
    pub async fn is_tracked(&self, id: UserId) -> Result<bool> {
        self.read(move |conn| {
            let sql = format!(
                "{ACTIVE_FOLLOWS} AND f.user_id = ?1
                UNION ALL SELECT u.id FROM users u JOIN accounts a
                ON lfm_fold(a.lastfm_user) = u.name_fold
                WHERE u.id = ?1 AND a.status = 'active'"
            );
            Ok(conn.prepare_cached(&sql)?.exists([id])?)
        })
        .await
    }

    /// Change only the named list. NULL denotes an instance-wide follow.
    pub async fn track_profile(
        &self,
        owner: Option<AccountId>,
        id: UserId,
        track: bool,
    ) -> Result<bool> {
        self.write_auxiliary(move |tx| {
            let sql = if track {
                "INSERT INTO profile_follows (account_id, user_id) VALUES (?1, ?2)
                 ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM profile_follows WHERE account_id IS ?1 AND user_id = ?2"
            };
            Ok(tx.execute(sql, params![owner, id])? > 0)
        })
        .await
    }

    /// Reserve a lookup before contacting Last.fm. Return seconds to wait if the window is full.
    pub async fn reserve_profile_lookup(
        &self,
        account: AccountId,
        now: i64,
        limit: u32,
    ) -> Result<Option<i64>> {
        const HOUR: i64 = 3600;
        self.write_auxiliary(move |tx| {
            tx.execute(
                "DELETE FROM profile_attempts WHERE account_id = ?1 AND attempted_at <= ?2",
                params![account, now - HOUR],
            )?;
            let oldest: Option<i64> = tx
                .query_row(
                    "SELECT min(attempted_at) FROM profile_attempts
                 WHERE account_id = ?1 HAVING count(*) >= ?2",
                    params![account, limit],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(start) = oldest {
                return Ok(Some(start + HOUR - now));
            }
            tx.execute(
                "INSERT INTO profile_attempts (account_id, attempted_at) VALUES (?1, ?2)",
                params![account, now],
            )?;
            Ok(None)
        })
        .await
    }
}
