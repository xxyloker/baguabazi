//! PostgreSQL 存取：批语规则表、排盘记录表与省市坐标表。

use crate::places::{self, City, Province};
use crate::rules::{self, JudgmentRule};
use anyhow::{Context, Result};
use postgres::{Client, NoTls};
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

/// 内置种子批语库（编译时嵌入）。
pub const SEED_JSON: &str = include_str!("../data/judgments.json");

pub fn default_dsn() -> String {
    if let Ok(dsn) = std::env::var("BAGUABAZI_DSN")
        && !dsn.trim().is_empty()
    {
        return dsn;
    }
    if let Ok(dsn) = std::env::var("DATABASE_URL")
        && !dsn.trim().is_empty()
    {
        return dsn;
    }
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "postgres".to_string());
    // Linux 默认走本机 Unix socket；Windows 走本机 TCP。
    let host = if cfg!(target_os = "windows") {
        "host=localhost"
    } else {
        "host=/var/run/postgresql"
    };
    format!("{host} user={user} dbname=baguabazi")
}

pub fn connect(dsn: Option<&str>) -> Result<Client> {
    let dsn_string = dsn
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(default_dsn);
    Client::connect(&dsn_string, NoTls).with_context(|| {
        format!(
            "连接 PostgreSQL 失败（DSN: {dsn_string}）。请确认数据库已创建：createdb baguabazi，或通过 --dsn 指定连接串"
        )
    })
}

const MIGRATIONS: [(&str, &str); 3] = [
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

/// 创建/升级表结构：只执行尚未记录在 `schema_migrations` 中的迁移。
pub fn init_schema(client: &mut Client) -> Result<usize> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version    TEXT PRIMARY KEY,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
            )",
        )
        .context("创建 schema_migrations 失败")?;
    let mut applied_count = 0;
    for (version, sql) in MIGRATIONS {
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

/// 当前已记录的迁移版本。
pub fn applied_migrations(client: &mut Client) -> Result<Vec<String>> {
    let rows = client.query(
        "SELECT version FROM schema_migrations ORDER BY version",
        &[],
    )?;
    Ok(rows.iter().map(|row| row.get("version")).collect())
}

pub fn load_seed_rules() -> Result<Vec<JudgmentRule>> {
    let rules = serde_json::from_str::<Vec<JudgmentRule>>(SEED_JSON)
        .context("解析内置批语库 data/judgments.json 失败")?;
    rules::validate_rules(&rules)?;
    Ok(rules)
}

pub fn seed_rules(client: &mut Client, rules: &[JudgmentRule]) -> Result<usize> {
    rules::validate_rules(rules)?;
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

pub fn seed_embedded(client: &mut Client) -> Result<usize> {
    let rules = load_seed_rules()?;
    seed_rules(client, &rules)
}

/// 把内置省市坐标 upsert 进数据库，返回 (省级行政区数, 城市数)。
pub fn seed_places(client: &mut Client, provinces: &[Province]) -> Result<(usize, usize)> {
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

/// 把内置省市坐标 upsert 进数据库。
pub fn seed_embedded_places(client: &mut Client) -> Result<(usize, usize)> {
    let provinces = places::load_embedded()?;
    seed_places(client, &provinces)
}

/// 读取省级行政区名称列表。
pub fn load_province_names(client: &mut Client) -> Result<Vec<String>> {
    let rows = client.query("SELECT name FROM provinces ORDER BY sort_order, id", &[])?;
    Ok(rows.iter().map(|row| row.get("name")).collect())
}

/// 读取某省的城市及坐标。
pub fn load_cities(client: &mut Client, province: &str) -> Result<Vec<City>> {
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

/// 在数据库中查找指定省份下的指定城市。
pub fn find_city(client: &mut Client, province: &str, city: &str) -> Result<Option<City>> {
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

pub fn load_rules_fallback(dsn: Option<&str>, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
    if let Ok(mut client) = connect(dsn)
        && let Ok(rules) = load_rules(&mut client, category)
    {
        return Ok(rules);
    }
    let mut rules = load_seed_rules()?;
    if let Some(category) = category {
        rules.retain(|rule| rule.category == category);
    }
    Ok(rules)
}

pub fn load_rules(client: &mut Client, category: Option<&str>) -> Result<Vec<JudgmentRule>> {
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
    rules::validate_rules(&rules)?;
    Ok(rules)
}

pub fn count_rules(client: &mut Client) -> Result<i64> {
    let row = client.query_one("SELECT COUNT(*) AS n FROM judgment_rules", &[])?;
    Ok(row.get::<_, i64>("n"))
}

pub fn save_chart_record(
    client: &mut Client,
    input_datetime: &str,
    gender: Option<&str>,
    day_boundary: &str,
    chart: &Value,
) -> Result<i64> {
    let row = client.query_one(
        "INSERT INTO chart_records (input_datetime, gender, day_boundary, chart)
         VALUES ($1, $2, $3, $4::jsonb)
         RETURNING id",
        &[&input_datetime, &gender, &day_boundary, chart],
    )?;
    Ok(row.get::<_, i64>("id"))
}

pub fn list_chart_records(client: &mut Client, limit: i64) -> Result<Vec<ChartRecord>> {
    let limit = limit.clamp(1, 200);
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

pub fn delete_chart_record(client: &mut Client, id: i64) -> Result<bool> {
    let affected = client.execute("DELETE FROM chart_records WHERE id = $1", &[&id])?;
    Ok(affected > 0)
}
