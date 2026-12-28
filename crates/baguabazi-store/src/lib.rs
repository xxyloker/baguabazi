//! 存储层：默认本地 SQLite，PostgreSQL 作为可选后端（`postgres` feature，桌面端默认开启）。
//!
//! - 未提供连接串时使用本地 SQLite：`<XDG_DATA_HOME>/baguabazi/baguabazi.db`
//!   （Windows 为 `%APPDATA%\baguabazi\baguabazi.db`），可用 `BAGUABAZI_DB` 覆盖；
//! - 传入 `sqlite:path`（或 `.db` / `.sqlite` 路径）使用 SQLite；
//! - 传入 `postgres://...` 或 `host=...` 连接串时使用 PostgreSQL（需启用 `postgres` feature）。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use baguabazi_core::places::{self, City, Province};
use baguabazi_core::rules::{self, JudgmentRule};
#[cfg(feature = "postgres")]
use postgres::{Client, NoTls};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use baguabazi_core::rules::{SEED_JSON, load_seed_rules};

/// 一条已保存的排盘记录。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChartRecord {
    pub id: i64,
    pub input_datetime: String,
    pub gender: Option<String>,
    pub day_boundary: String,
    pub created_at: String,
    pub chart: Value,
}

pub struct Store {
    backend: Backend,
}

enum Backend {
    Sqlite(Connection),
    #[cfg(feature = "postgres")]
    Postgres(Client),
}

/// 默认 SQLite 文件路径（遵循 XDG 数据目录；Windows 使用 APPDATA）。
pub fn default_sqlite_path() -> PathBuf {
    if let Ok(path) = env::var("BAGUABAZI_DB") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let base = if cfg!(target_os = "windows") {
        env::var_os("APPDATA")
            .or_else(|| env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."))
    };
    base.join("baguabazi").join("baguabazi.db")
}

fn explicit_target(dsn: Option<&str>) -> Option<String> {
    if let Some(dsn) = dsn.map(str::trim).filter(|value| !value.is_empty()) {
        return Some(dsn.to_string());
    }
    for key in ["BAGUABAZI_DSN", "DATABASE_URL"] {
        if let Ok(value) = env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn sqlite_path_from_target(target: &str) -> Option<PathBuf> {
    if let Some(path) = target.strip_prefix("sqlite:") {
        let path = path.trim();
        if path.is_empty() {
            return Some(default_sqlite_path());
        }
        return Some(PathBuf::from(path));
    }
    let lower = target.to_ascii_lowercase();
    if lower == ":memory:"
        || lower.ends_with(".db")
        || lower.ends_with(".sqlite")
        || lower.ends_with(".sqlite3")
    {
        return Some(PathBuf::from(target));
    }
    None
}

/// 连接默认存储后端：未配置连接串时为本地 SQLite。
pub fn connect(dsn: Option<&str>) -> Result<Store> {
    match explicit_target(dsn) {
        Some(target) => {
            if let Some(path) = sqlite_path_from_target(&target) {
                connect_sqlite(&path)
            } else {
                #[cfg(feature = "postgres")]
                {
                    connect_postgres(&target)
                }
                #[cfg(not(feature = "postgres"))]
                {
                    anyhow::bail!("未启用 PostgreSQL 后端（需要 feature = \"postgres\"）：{target}")
                }
            }
        }
        None => connect_sqlite(default_sqlite_path()),
    }
}

pub fn connect_sqlite(path: impl AsRef<Path>) -> Result<Store> {
    let path = path.as_ref();
    let is_memory = path == Path::new(":memory:");
    if !is_memory
        && let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("创建 SQLite 数据目录失败：{}", parent.display()))?;
    }
    let conn = Connection::open(path)
        .with_context(|| format!("打开 SQLite 数据库失败：{}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))
        .context("设置 SQLite busy_timeout 失败")?;
    if !is_memory {
        conn.pragma_update(None, "journal_mode", "WAL")
            .context("开启 SQLite WAL 失败")?;
    }
    conn.pragma_update(None, "foreign_keys", "ON")
        .context("开启 SQLite foreign_keys 失败")?;
    Ok(Store {
        backend: Backend::Sqlite(conn),
    })
}

#[cfg(feature = "postgres")]
pub fn connect_postgres(dsn: &str) -> Result<Store> {
    let client = Client::connect(dsn, NoTls).with_context(|| {
        format!(
            "连接 PostgreSQL 失败（DSN: {dsn}）。请确认数据库已创建：createdb baguabazi，或通过 --dsn 指定连接串"
        )
    })?;
    Ok(Store {
        backend: Backend::Postgres(client),
    })
}

#[cfg(feature = "postgres")]
const POSTGRES_MIGRATIONS: [(&str, &str); 3] = [
    ("001_init.sql", include_str!("../migrations/001_init.sql")),
    (
        "002_places.sql",
        include_str!("../migrations/002_places.sql"),
    ),
    (
        "003_judgment_explain.sql",
        include_str!("../migrations/003_judgment_explain.sql"),
    ),
];

const SQLITE_MIGRATIONS: [(&str, &str); 3] = [
    (
        "001_init.sql",
        include_str!("../migrations/sqlite/001_init.sql"),
    ),
    (
        "002_places.sql",
        include_str!("../migrations/sqlite/002_places.sql"),
    ),
    (
        "003_judgment_explain.sql",
        include_str!("../migrations/sqlite/003_judgment_explain.sql"),
    ),
];

/// 创建/升级表结构：只执行尚未记录在 `schema_migrations` 中的迁移。
pub fn init_schema(store: &mut Store) -> Result<usize> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => init_schema_postgres(client),
        Backend::Sqlite(conn) => init_schema_sqlite(conn),
    }
}

#[cfg(feature = "postgres")]
fn init_schema_postgres(client: &mut Client) -> Result<usize> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version    TEXT PRIMARY KEY,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
            )",
        )
        .context("创建 schema_migrations 失败")?;
    let mut applied_count = 0;
    for (version, sql) in POSTGRES_MIGRATIONS {
        let already = client
            .query_opt(
                "SELECT 1 FROM schema_migrations WHERE version = $1",
                &[&version],
            )?
            .is_some();
        if already {
            continue;
        }
        client
            .batch_execute(sql)
            .with_context(|| format!("执行 migrations/{version} 失败"))?;
        client.execute(
            "INSERT INTO schema_migrations (version) VALUES ($1) ON CONFLICT DO NOTHING",
            &[&version],
        )?;
        applied_count += 1;
    }
    Ok(applied_count)
}

fn init_schema_sqlite(conn: &mut Connection) -> Result<usize> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    TEXT PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
        )",
    )
    .context("创建 SQLite schema_migrations 失败")?;
    let mut applied_count = 0;
    for (version, sql) in SQLITE_MIGRATIONS {
        let already: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                params![version],
                |row| row.get(0),
            )
            .with_context(|| format!("读取 SQLite 迁移记录失败：{version}"))?;
        if already {
            continue;
        }
        conn.execute_batch(sql)
            .with_context(|| format!("执行 migrations/sqlite/{version} 失败"))?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version) VALUES (?1)",
            params![version],
        )?;
        applied_count += 1;
    }
    Ok(applied_count)
}

/// 当前已记录的迁移版本。
pub fn applied_migrations(store: &mut Store) -> Result<Vec<String>> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let rows = client.query(
                "SELECT version FROM schema_migrations ORDER BY version",
                &[],
            )?;
            Ok(rows.iter().map(|row| row.get("version")).collect())
        }
        Backend::Sqlite(conn) => {
            let mut stmt =
                conn.prepare("SELECT version FROM schema_migrations ORDER BY version")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let mut versions = Vec::new();
            for row in rows {
                versions.push(row?);
            }
            Ok(versions)
        }
    }
}

pub fn seed_rules(store: &mut Store, rules: &[JudgmentRule]) -> Result<usize> {
    rules::validate_rules(rules)?;
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => seed_rules_postgres(client, rules),
        Backend::Sqlite(conn) => seed_rules_sqlite(conn, rules),
    }
}

#[cfg(feature = "postgres")]
fn seed_rules_postgres(client: &mut Client, rules: &[JudgmentRule]) -> Result<usize> {
    let mut tx = client.transaction().context("开启事务失败")?;
    for rule in rules {
        let condition = &rule.condition;
        let tags = serde_json::to_value(&rule.tags).context("序列化 tags 失败")?;
        tx.execute(
            "INSERT INTO judgment_rules
                (code, category, title, condition, text, explain, source, source_type, priority, enabled, tags, updated_at)
             VALUES ($1, $2, $3, $4::jsonb, $5, $6, $7, $8, $9, $10, $11::jsonb, now())
             ON CONFLICT (code) DO UPDATE SET
                category = EXCLUDED.category,
                title = EXCLUDED.title,
                condition = EXCLUDED.condition,
                text = EXCLUDED.text,
                explain = EXCLUDED.explain,
                source = EXCLUDED.source,
                source_type = EXCLUDED.source_type,
                priority = EXCLUDED.priority,
                enabled = EXCLUDED.enabled,
                tags = EXCLUDED.tags,
                updated_at = now()",
            &[
                &rule.code,
                &rule.category,
                &rule.title,
                condition,
                &rule.text,
                &rule.explain,
                &rule.source,
                &rule.source_type,
                &rule.priority,
                &rule.enabled,
                &tags,
            ],
        )
        .with_context(|| format!("upsert 规则失败：{}", rule.code))?;
    }
    tx.commit().context("提交事务失败")?;
    Ok(rules.len())
}

fn seed_rules_sqlite(conn: &mut Connection, rules: &[JudgmentRule]) -> Result<usize> {
    let tx = conn.transaction().context("开启事务失败")?;
    for rule in rules {
        let condition = serde_json::to_string(&rule.condition).context("序列化 condition 失败")?;
        let tags = serde_json::to_string(&rule.tags).context("序列化 tags 失败")?;
        tx.execute(
            "INSERT INTO judgment_rules
                (code, category, title, condition, text, explain, source, source_type, priority, enabled, tags, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'))
             ON CONFLICT (code) DO UPDATE SET
                category = excluded.category,
                title = excluded.title,
                condition = excluded.condition,
                text = excluded.text,
                explain = excluded.explain,
                source = excluded.source,
                source_type = excluded.source_type,
                priority = excluded.priority,
                enabled = excluded.enabled,
                tags = excluded.tags,
                updated_at = excluded.updated_at",
            params![
                rule.code.as_str(),
                rule.category.as_str(),
                rule.title.as_str(),
                condition,
                rule.text.as_str(),
                rule.explain.as_str(),
                rule.source.as_deref(),
                rule.source_type.as_str(),
                rule.priority,
                rule.enabled,
                tags,
            ],
        )
        .with_context(|| format!("upsert 规则失败：{}", rule.code))?;
    }
    tx.commit().context("提交事务失败")?;
    Ok(rules.len())
}

pub fn seed_embedded(store: &mut Store) -> Result<usize> {
    let rules = load_seed_rules()?;
    seed_rules(store, &rules)
}

/// 把内置省市坐标 upsert 进数据库，返回 (省级行政区数, 城市数)。
pub fn seed_places(store: &mut Store, provinces: &[Province]) -> Result<(usize, usize)> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => seed_places_postgres(client, provinces),
        Backend::Sqlite(conn) => seed_places_sqlite(conn, provinces),
    }
}

#[cfg(feature = "postgres")]
fn seed_places_postgres(client: &mut Client, provinces: &[Province]) -> Result<(usize, usize)> {
    let mut tx = client.transaction().context("开启事务失败")?;
    let mut city_count = 0;
    for (province_order, province) in provinces.iter().enumerate() {
        let row = tx
            .query_one(
                "INSERT INTO provinces (name, sort_order)
                 VALUES ($1, $2)
                 ON CONFLICT (name) DO UPDATE SET sort_order = EXCLUDED.sort_order
                 RETURNING id",
                &[&province.name, &(province_order as i32)],
            )
            .with_context(|| format!("upsert 省级行政区失败：{}", province.name))?;
        let province_id: i64 = row.get("id");
        for (city_order, city) in province.cities.iter().enumerate() {
            tx.execute(
                "INSERT INTO cities (province_id, name, longitude, latitude, sort_order)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (province_id, name) DO UPDATE SET
                    longitude = EXCLUDED.longitude,
                    latitude = EXCLUDED.latitude,
                    sort_order = EXCLUDED.sort_order",
                &[
                    &province_id,
                    &city.name,
                    &city.longitude,
                    &city.latitude,
                    &(city_order as i32),
                ],
            )
            .with_context(|| format!("upsert 城市失败：{} {}", province.name, city.name))?;
            city_count += 1;
        }
    }
    tx.commit().context("提交事务失败")?;
    Ok((provinces.len(), city_count))
}

fn seed_places_sqlite(conn: &mut Connection, provinces: &[Province]) -> Result<(usize, usize)> {
    let tx = conn.transaction().context("开启事务失败")?;
    let mut city_count = 0;
    for (province_order, province) in provinces.iter().enumerate() {
        let province_id: i64 = tx
            .query_row(
                "INSERT INTO provinces (name, sort_order)
                 VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET sort_order = excluded.sort_order
                 RETURNING id",
                params![province.name.as_str(), province_order as i32],
                |row| row.get(0),
            )
            .with_context(|| format!("upsert 省级行政区失败：{}", province.name))?;
        for (city_order, city) in province.cities.iter().enumerate() {
            tx.execute(
                "INSERT INTO cities (province_id, name, longitude, latitude, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (province_id, name) DO UPDATE SET
                    longitude = excluded.longitude,
                    latitude = excluded.latitude,
                    sort_order = excluded.sort_order",
                params![
                    province_id,
                    city.name.as_str(),
                    city.longitude,
                    city.latitude,
                    city_order as i32
                ],
            )
            .with_context(|| format!("upsert 城市失败：{} {}", province.name, city.name))?;
            city_count += 1;
        }
    }
    tx.commit().context("提交事务失败")?;
    Ok((provinces.len(), city_count))
}

/// 把内置省市坐标 upsert 进数据库。
pub fn seed_embedded_places(store: &mut Store) -> Result<(usize, usize)> {
    let provinces = places::load_embedded()?;
    seed_places(store, &provinces)
}

/// 读取省级行政区名称列表。
pub fn load_province_names(store: &mut Store) -> Result<Vec<String>> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let rows = client.query("SELECT name FROM provinces ORDER BY sort_order, id", &[])?;
            Ok(rows.iter().map(|row| row.get("name")).collect())
        }
        Backend::Sqlite(conn) => {
            let mut stmt = conn.prepare("SELECT name FROM provinces ORDER BY sort_order, id")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            let mut names = Vec::new();
            for row in rows {
                names.push(row?);
            }
            Ok(names)
        }
    }
}

/// 读取某省的城市及坐标。
pub fn load_cities(store: &mut Store, province: &str) -> Result<Vec<City>> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let rows = client.query(
                "SELECT c.name, c.longitude, c.latitude
                 FROM cities c
                 JOIN provinces p ON p.id = c.province_id
                 WHERE p.name = $1
                 ORDER BY c.sort_order, c.id",
                &[&province],
            )?;
            Ok(rows
                .iter()
                .map(|row| City {
                    name: row.get("name"),
                    longitude: row.get("longitude"),
                    latitude: row.get("latitude"),
                })
                .collect())
        }
        Backend::Sqlite(conn) => {
            let mut stmt = conn.prepare(
                "SELECT c.name, c.longitude, c.latitude
                 FROM cities c
                 JOIN provinces p ON p.id = c.province_id
                 WHERE p.name = ?1
                 ORDER BY c.sort_order, c.id",
            )?;
            let rows = stmt.query_map(params![province], |row| {
                Ok(City {
                    name: row.get(0)?,
                    longitude: row.get(1)?,
                    latitude: row.get(2)?,
                })
            })?;
            let mut cities = Vec::new();
            for row in rows {
                cities.push(row?);
            }
            Ok(cities)
        }
    }
}

/// 在数据库中查找指定省份下的指定城市。
pub fn find_city(store: &mut Store, province: &str, city: &str) -> Result<Option<City>> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let row = client.query_opt(
                "SELECT c.name, c.longitude, c.latitude
                 FROM cities c
                 JOIN provinces p ON p.id = c.province_id
                 WHERE p.name = $1 AND c.name = $2",
                &[&province, &city],
            )?;
            Ok(row.map(|row| City {
                name: row.get("name"),
                longitude: row.get("longitude"),
                latitude: row.get("latitude"),
            }))
        }
        Backend::Sqlite(conn) => {
            let found = conn
                .query_row(
                    "SELECT c.name, c.longitude, c.latitude
                     FROM cities c
                     JOIN provinces p ON p.id = c.province_id
                     WHERE p.name = ?1 AND c.name = ?2",
                    params![province, city],
                    |row| {
                        Ok(City {
                            name: row.get(0)?,
                            longitude: row.get(1)?,
                            latitude: row.get(2)?,
                        })
                    },
                )
                .optional()?;
            Ok(found)
        }
    }
}

pub fn load_rules_fallback(dsn: Option<&str>, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
    if let Ok(mut store) = connect(dsn)
        && let Ok(rules) = load_rules(&mut store, category)
        && !rules.is_empty()
    {
        return Ok(rules);
    }
    let mut rules = load_seed_rules()?;
    if let Some(category) = category {
        rules.retain(|rule| rule.category == category);
    }
    Ok(rules)
}

pub fn load_rules(store: &mut Store, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
    let rules = match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => load_rules_postgres(client, category)?,
        Backend::Sqlite(conn) => load_rules_sqlite(conn, category)?,
    };
    rules::validate_rules(&rules)?;
    Ok(rules)
}

#[cfg(feature = "postgres")]
fn load_rules_postgres(client: &mut Client, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
    let rows = match category {
        Some(category) => client.query(
            "SELECT id, code, category, title, condition, text, explain, source, source_type, priority, enabled, tags
             FROM judgment_rules
             WHERE category = $1
             ORDER BY priority DESC, code ASC",
            &[&category],
        )?,
        None => client.query(
            "SELECT id, code, category, title, condition, text, explain, source, source_type, priority, enabled, tags
             FROM judgment_rules
             ORDER BY priority DESC, code ASC",
            &[],
        )?,
    };

    let mut rules = Vec::with_capacity(rows.len());
    for row in rows {
        let condition: Value = row.get("condition");
        let tags_value: Value = row.get("tags");
        let tags: Vec<String> = serde_json::from_value(tags_value).unwrap_or_default();
        rules.push(JudgmentRule {
            id: Some(row.get::<_, i64>("id")),
            code: row.get("code"),
            category: row.get("category"),
            title: row.get("title"),
            condition,
            text: row.get("text"),
            explain: row.get("explain"),
            source: row.get::<_, Option<String>>("source"),
            source_type: row.get("source_type"),
            priority: row.get("priority"),
            enabled: row.get("enabled"),
            tags,
        });
    }
    Ok(rules)
}

fn load_rules_sqlite(conn: &mut Connection, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
    let sql = match category {
        Some(_) => {
            "SELECT id, code, category, title, condition, text, explain, source, source_type, priority, enabled, tags
             FROM judgment_rules
             WHERE category = ?1
             ORDER BY priority DESC, code ASC"
        }
        None => {
            "SELECT id, code, category, title, condition, text, explain, source, source_type, priority, enabled, tags
             FROM judgment_rules
             ORDER BY priority DESC, code ASC"
        }
    };
    let mut stmt = conn.prepare(sql)?;
    let map_rule = |row: &rusqlite::Row<'_>| -> rusqlite::Result<JudgmentRule> {
        let condition_text: String = row.get("condition")?;
        let tags_text: String = row.get("tags")?;
        let condition: Value = serde_json::from_str(&condition_text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
        let tags: Vec<String> = serde_json::from_str(&tags_text).unwrap_or_default();
        Ok(JudgmentRule {
            id: Some(row.get::<_, i64>("id")?),
            code: row.get("code")?,
            category: row.get("category")?,
            title: row.get("title")?,
            condition,
            text: row.get("text")?,
            explain: row.get("explain")?,
            source: row.get::<_, Option<String>>("source")?,
            source_type: row.get("source_type")?,
            priority: row.get("priority")?,
            enabled: row.get("enabled")?,
            tags,
        })
    };
    let rules = if let Some(category) = category {
        stmt.query_map(params![category], map_rule)?
            .collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        stmt.query_map([], map_rule)?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(rules)
}

pub fn count_rules(store: &mut Store) -> Result<i64> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let row = client.query_one("SELECT COUNT(*) AS n FROM judgment_rules", &[])?;
            Ok(row.get::<_, i64>("n"))
        }
        Backend::Sqlite(conn) => {
            let count =
                conn.query_row("SELECT COUNT(*) FROM judgment_rules", [], |row| row.get(0))?;
            Ok(count)
        }
    }
}

pub fn save_chart_record(
    store: &mut Store,
    input_datetime: &str,
    gender: Option<&str>,
    day_boundary: &str,
    chart: &Value,
) -> Result<i64> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            let row = client.query_one(
                "INSERT INTO chart_records (input_datetime, gender, day_boundary, chart)
                 VALUES ($1, $2, $3, $4::jsonb)
                 RETURNING id",
                &[&input_datetime, &gender, &day_boundary, chart],
            )?;
            Ok(row.get::<_, i64>("id"))
        }
        Backend::Sqlite(conn) => {
            let chart_text = serde_json::to_string(chart).context("序列化 chart 失败")?;
            let id = conn.query_row(
                "INSERT INTO chart_records (input_datetime, gender, day_boundary, chart)
                 VALUES (?1, ?2, ?3, ?4)
                 RETURNING id",
                params![input_datetime, gender, day_boundary, chart_text],
                |row| row.get(0),
            )?;
            Ok(id)
        }
    }
}

pub fn list_chart_records(store: &mut Store, limit: i64) -> Result<Vec<ChartRecord>> {
    let limit = limit.clamp(1, 200);
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => list_chart_records_postgres(client, limit),
        Backend::Sqlite(conn) => list_chart_records_sqlite(conn, limit),
    }
}

#[cfg(feature = "postgres")]
fn list_chart_records_postgres(client: &mut Client, limit: i64) -> Result<Vec<ChartRecord>> {
    let rows = client.query(
        "SELECT id, input_datetime, gender, day_boundary, chart,
                to_char(created_at, 'YYYY-MM-DD HH24:MI:SS') AS created_at
         FROM chart_records
         ORDER BY id DESC
         LIMIT $1",
        &[&limit],
    )?;
    let records = rows
        .iter()
        .map(|row| ChartRecord {
            id: row.get("id"),
            input_datetime: row.get("input_datetime"),
            gender: row.get::<_, Option<String>>("gender"),
            day_boundary: row.get("day_boundary"),
            created_at: row.get("created_at"),
            chart: row.get("chart"),
        })
        .collect();
    Ok(records)
}

fn list_chart_records_sqlite(conn: &mut Connection, limit: i64) -> Result<Vec<ChartRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, input_datetime, gender, day_boundary, chart, created_at
         FROM chart_records
         ORDER BY id DESC
         LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
        ))
    })?;
    let mut records = Vec::new();
    for row in rows {
        let (id, input_datetime, gender, day_boundary, chart_text, created_at) = row?;
        let chart: Value = serde_json::from_str(&chart_text)
            .with_context(|| format!("解析排盘记录 #{id} 的 chart JSON 失败"))?;
        records.push(ChartRecord {
            id,
            input_datetime,
            gender,
            day_boundary,
            created_at,
            chart,
        });
    }
    Ok(records)
}

pub fn delete_chart_record(store: &mut Store, id: i64) -> Result<bool> {
    match &mut store.backend {
        #[cfg(feature = "postgres")]
        Backend::Postgres(client) => {
            Ok(client.execute("DELETE FROM chart_records WHERE id = $1", &[&id])? > 0)
        }
        Backend::Sqlite(conn) => {
            Ok(conn.execute("DELETE FROM chart_records WHERE id = ?1", params![id])? > 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sqlite_migrations_and_seed_are_idempotent() {
        let mut store = connect_sqlite(":memory:").unwrap();
        assert_eq!(init_schema(&mut store).unwrap(), 3);
        assert_eq!(
            applied_migrations(&mut store).unwrap(),
            vec![
                "001_init.sql".to_string(),
                "002_places.sql".to_string(),
                "003_judgment_explain.sql".to_string()
            ]
        );
        assert_eq!(init_schema(&mut store).unwrap(), 0);

        assert_eq!(seed_embedded(&mut store).unwrap(), 124);
        assert_eq!(count_rules(&mut store).unwrap(), 124);
        assert_eq!(seed_embedded(&mut store).unwrap(), 124);
        assert_eq!(count_rules(&mut store).unwrap(), 124);

        let all = load_rules(&mut store, None).unwrap();
        assert_eq!(all.len(), 124);
        assert!(all.iter().all(|rule| !rule.explain.is_empty()));
        let geju = load_rules(&mut store, Some("格局")).unwrap();
        assert_eq!(geju.len(), 30);
    }

    #[test]
    fn sqlite_places_and_records_roundtrip() {
        let mut store = connect_sqlite(":memory:").unwrap();
        init_schema(&mut store).unwrap();

        let (province_count, city_count) = seed_embedded_places(&mut store).unwrap();
        assert_eq!((province_count, city_count), (34, 388));
        assert_eq!(seed_embedded_places(&mut store).unwrap(), (34, 388));
        assert_eq!(load_province_names(&mut store).unwrap().len(), 34);

        let cities = load_cities(&mut store, "北京市").unwrap();
        assert!(!cities.is_empty());
        let beijing = find_city(&mut store, "北京市", "北京市")
            .unwrap()
            .expect("SQLite 中应能查到北京市");
        assert!((beijing.longitude - 116.4).abs() < 0.2);
        assert!(find_city(&mut store, "北京市", "不存在").unwrap().is_none());

        let chart = json!({"pillars": "测试"});
        let id = save_chart_record(
            &mut store,
            "2000-01-01 00:00",
            Some("男"),
            "子初换日(23:00)",
            &chart,
        )
        .unwrap();
        let records = list_chart_records(&mut store, 10).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, id);
        assert_eq!(records[0].input_datetime, "2000-01-01 00:00");
        assert_eq!(records[0].gender.as_deref(), Some("男"));
        assert_eq!(records[0].chart, chart);
        assert!(!records[0].created_at.is_empty());

        assert!(delete_chart_record(&mut store, id).unwrap());
        assert!(!delete_chart_record(&mut store, id).unwrap());
        assert!(list_chart_records(&mut store, 10).unwrap().is_empty());
    }

    #[test]
    fn sqlite_fallback_returns_embedded_rules_when_empty() {
        let rules = load_rules_fallback(Some("sqlite::memory:"), None).unwrap();
        assert_eq!(rules.len(), 124);
    }
}
