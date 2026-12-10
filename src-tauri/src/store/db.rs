use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use super::migrations;
use super::models::{Settings, Status};
use crate::error::{AppError, AppResult};
use crate::roblox::User;

const SETTINGS_KEY: &str = "app";

#[derive(Debug, PartialEq, Eq)]
pub enum Upsert {
    Added,
    Updated,
}

/// A stored account row. `cookie_enc` is DPAPI ciphertext and never leaves Rust.
pub struct AccountRow {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub alias: Option<String>,
    /// Sorted, no duplicates.
    pub groups: Vec<String>,
    pub status: Status,
    pub last_checked: Option<i64>,
}

pub struct Db(Connection);

impl Db {
    pub fn open(path: &Path) -> AppResult<Db> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        migrations::run(&mut conn)?;
        Ok(Db(conn))
    }

    #[cfg(test)]
    pub fn memory() -> Db {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::run(&mut conn).unwrap();
        Db(conn)
    }

    pub fn list_accounts(&self) -> AppResult<Vec<AccountRow>> {
        let mut stmt = self.0.prepare(
            "SELECT id, user_id, username, display_name, alias, status, last_checked
             FROM accounts ORDER BY sort_order, id",
        )?;
        let mut groups = self.groups()?;
        let rows = stmt.query_map([], |r| {
            Ok(AccountRow {
                id: r.get(0)?,
                user_id: r.get(1)?,
                username: r.get(2)?,
                display_name: r.get(3)?,
                alias: r.get(4)?,
                groups: groups.remove(&r.get::<_, i64>(0)?).unwrap_or_default(),
                status: Status::parse(&r.get::<_, String>(5)?),
                last_checked: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn groups(&self) -> AppResult<HashMap<i64, Vec<String>>> {
        let mut stmt = self
            .0
            .prepare("SELECT account_id, name FROM account_groups ORDER BY name COLLATE NOCASE")?;
        let mut map: HashMap<i64, Vec<String>> = HashMap::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = row?;
            map.entry(id).or_default().push(name);
        }
        Ok(map)
    }

    fn add_groups(&self, id: i64, groups: &[String]) -> AppResult<()> {
        let mut stmt = self
            .0
            .prepare("INSERT OR IGNORE INTO account_groups (account_id, name) VALUES (?1, ?2)")?;
        for g in groups {
            stmt.execute(params![id, g])?;
        }
        Ok(())
    }

    pub fn account(&self, id: i64) -> AppResult<AccountRow> {
        self.list_accounts()?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or(AppError::NotFound(id))
    }

    /// Insert a new account, or replace the cookie of the one with the same Roblox user ID.
    /// On update, `groups` are added to the ones the account already has.
    pub fn upsert_account(
        &self,
        user: &User,
        cookie_enc: &[u8],
        groups: &[String],
        now: i64,
    ) -> AppResult<Upsert> {
        let existing: Option<i64> = self
            .0
            .query_row(
                "SELECT id FROM accounts WHERE user_id = ?1",
                [user.id],
                |r| r.get(0),
            )
            .optional()?;
        match existing {
            Some(id) => {
                self.0.execute(
                    "UPDATE accounts SET username = ?2, display_name = ?3, cookie_enc = ?4,
                       status = 'valid', last_checked = ?5
                     WHERE id = ?1",
                    params![id, user.name, user.display_name, cookie_enc, now],
                )?;
                self.add_groups(id, groups)?;
                Ok(Upsert::Updated)
            }
            None => {
                self.0.execute(
                    "INSERT INTO accounts (user_id, username, display_name, cookie_enc, status,
                       last_checked, sort_order, created_at)
                     VALUES (?1, ?2, ?3, ?4, 'valid', ?5,
                       (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM accounts), ?5)",
                    params![user.id, user.name, user.display_name, cookie_enc, now],
                )?;
                self.add_groups(self.0.last_insert_rowid(), groups)?;
                Ok(Upsert::Added)
            }
        }
    }

    pub fn cookie_enc(&self, id: i64) -> AppResult<Vec<u8>> {
        self.0
            .query_row("SELECT cookie_enc FROM accounts WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(AppError::NotFound(id))
    }

    pub fn refresh_profile(&self, id: i64, user: &User) -> AppResult<()> {
        self.0.execute(
            "UPDATE accounts SET username = ?2, display_name = ?3 WHERE id = ?1",
            params![id, user.name, user.display_name],
        )?;
        Ok(())
    }

    pub fn set_status(&self, id: i64, status: Status, checked: i64) -> AppResult<()> {
        self.0.execute(
            "UPDATE accounts SET status = ?2, last_checked = ?3 WHERE id = ?1",
            params![id, status.as_str(), checked],
        )?;
        Ok(())
    }

    /// Sets the alias and replaces the account's groups.
    pub fn update_account(&self, id: i64, alias: Option<&str>, groups: &[String]) -> AppResult<()> {
        let n = self.0.execute(
            "UPDATE accounts SET alias = ?2 WHERE id = ?1",
            params![id, alias],
        )?;
        if n == 0 {
            return Err(AppError::NotFound(id));
        }
        self.0
            .execute("DELETE FROM account_groups WHERE account_id = ?1", [id])?;
        self.add_groups(id, groups)
    }

    pub fn remove_accounts(&self, ids: &[i64]) -> AppResult<usize> {
        let mut stmt = self.0.prepare("DELETE FROM accounts WHERE id = ?1")?;
        let mut groups = self
            .0
            .prepare("DELETE FROM account_groups WHERE account_id = ?1")?;
        let mut n = 0;
        for id in ids {
            groups.execute([id])?;
            n += stmt.execute([id])?;
        }
        Ok(n)
    }

    pub fn get_settings(&self) -> AppResult<Settings> {
        let json: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [SETTINGS_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match json {
            Some(j) => serde_json::from_str(&j)?,
            None => Settings::default(),
        })
    }

    pub fn save_settings(&self, s: &Settings) -> AppResult<()> {
        self.0.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SETTINGS_KEY, serde_json::to_string(s)?],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_then_round_trip() {
        let db = Db::memory();
        assert_eq!(db.get_settings().unwrap(), Settings::default());
        let s = Settings {
            launch_delay_secs: 3,
            ..Settings::default()
        };
        db.save_settings(&s).unwrap();
        assert_eq!(db.get_settings().unwrap(), s);
    }

    #[test]
    fn update_and_remove() {
        let db = Db::memory();
        let u = User {
            id: 9,
            name: "n".into(),
            display_name: "N".into(),
        };
        let gs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            db.upsert_account(&u, b"x", &gs(&["farm"]), 1).unwrap(),
            Upsert::Added
        );
        let id = db.list_accounts().unwrap()[0].id;
        assert_eq!(db.account(id).unwrap().groups, gs(&["farm"]));

        // Adding the same user again merges groups.
        db.upsert_account(&u, b"y", &gs(&["main", "farm"]), 2)
            .unwrap();
        assert_eq!(db.account(id).unwrap().groups, gs(&["farm", "main"]));

        // Editing replaces them.
        db.update_account(id, Some("alt"), &gs(&["trade", "Alt"]))
            .unwrap();
        let a = db.account(id).unwrap();
        assert_eq!(a.alias.as_deref(), Some("alt"));
        assert_eq!(a.groups, gs(&["Alt", "trade"]));
        assert!(matches!(
            db.update_account(999, None, &[]),
            Err(AppError::NotFound(999))
        ));
        assert_eq!(db.remove_accounts(&[id, 999]).unwrap(), 1);
        assert!(db.list_accounts().unwrap().is_empty());
        assert!(db.groups().unwrap().is_empty());
    }
}
