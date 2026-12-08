use rusqlite::Connection;

pub const SCHEMA_VERSION: i64 = 1;

pub fn migrate(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS tasks (
          id            INTEGER PRIMARY KEY AUTOINCREMENT,
          title         TEXT    NOT NULL CHECK(length(title) > 0),
          note          TEXT    NOT NULL DEFAULT '',
          status        INTEGER NOT NULL DEFAULT 0,
          priority      INTEGER NOT NULL DEFAULT 1,
          due_at        TEXT,
          sort_order    INTEGER NOT NULL DEFAULT 0,
          created_at    TEXT    NOT NULL,
          updated_at    TEXT    NOT NULL,
          completed_at  TEXT,
          deleted_at    TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status, deleted_at);
        CREATE INDEX IF NOT EXISTS idx_tasks_sort   ON tasks(sort_order);

        CREATE TABLE IF NOT EXISTS reminder_log (
          id         INTEGER PRIMARY KEY AUTOINCREMENT,
          fired_at   TEXT NOT NULL,
          action     TEXT NOT NULL,
          duration_s INTEGER
        );

        CREATE TABLE IF NOT EXISTS meta (
          key   TEXT PRIMARY KEY,
          value TEXT NOT NULL
        );
        "#,
    )
    .map_err(|e| format!("DB_MIGRATE: 建表失败 - {}", e))?;

    let version: i64 = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    if version < SCHEMA_VERSION {
        conn.execute(
            "INSERT INTO meta(key, value) VALUES('schema_version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [SCHEMA_VERSION.to_string()],
        )
        .map_err(|e| format!("DB_MIGRATE: 写入版本失败 - {}", e))?;
        log::info!("数据库迁移完成: schema_version={}", SCHEMA_VERSION);
    }

    Ok(())
}
