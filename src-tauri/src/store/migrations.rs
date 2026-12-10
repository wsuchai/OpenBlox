use rusqlite::Connection;

/// Ordered list; index + 1 is the schema version stored in `PRAGMA user_version`.
const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE accounts (
  id            INTEGER PRIMARY KEY,
  user_id       INTEGER NOT NULL UNIQUE,
  username      TEXT    NOT NULL,
  display_name  TEXT    NOT NULL,
  alias         TEXT,
  group_name    TEXT,
  cookie_enc    BLOB    NOT NULL,
  status        TEXT    NOT NULL DEFAULT 'unknown',
  last_checked  INTEGER,
  sort_order    INTEGER NOT NULL DEFAULT 0,
  created_at    INTEGER NOT NULL
);

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
"#,
    // An account can be in several groups.
    r#"
CREATE TABLE account_groups (
  account_id  INTEGER NOT NULL,
  name        TEXT    NOT NULL,
  PRIMARY KEY (account_id, name)
) WITHOUT ROWID;

INSERT INTO account_groups (account_id, name)
  SELECT id, TRIM(group_name) FROM accounts WHERE TRIM(COALESCE(group_name, '')) <> '';

ALTER TABLE accounts DROP COLUMN group_name;
"#,
];

pub fn run(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: usize = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotent() {
        let mut c = Connection::open_in_memory().unwrap();
        run(&mut c).unwrap();
        run(&mut c).unwrap();
        let v: usize = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, MIGRATIONS.len());
    }

    #[test]
    fn single_group_moves_to_account_groups() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        c.execute_batch(
            "INSERT INTO accounts (id, user_id, username, display_name, group_name, cookie_enc, created_at)
             VALUES (1, 10, 'a', 'A', ' farm ', x'00', 0),
                    (2, 20, 'b', 'B', NULL, x'00', 0),
                    (3, 30, 'c', 'C', '  ', x'00', 0);",
        )
        .unwrap();
        run(&mut c).unwrap();
        let rows: Vec<(i64, String)> = c
            .prepare("SELECT account_id, name FROM account_groups")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, vec![(1, "farm".to_string())]);
    }
}
