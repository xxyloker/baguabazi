//! 平台无关的桥接逻辑：排盘、批语与 SQLite 存取，入参与返回值均为 JSON。

use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, bail};
use baguabazi_core::bazi::{self, ChartOptions, DayBoundary, Gender, StrengthMethod};
use baguabazi_core::display_mode::DisplayMode;
use baguabazi_core::{facts, interpreter, liunian, places, render, report};
use baguabazi_store as db;
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};

static DSN: Mutex<Option<String>> = Mutex::new(None);

fn current_dsn() -> Option<String> {
    DSN.lock().ok().and_then(|guard| guard.clone())
}

fn require_dsn() -> Result<String> {
    current_dsn().ok_or_else(|| anyhow!("数据库未初始化，请先调用 initStore"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JudgeRequest {
    datetime: String,
    #[serde(default)]
    gender: Option<String>,
    #[serde(default)]
    day_boundary: Option<String>,
    #[serde(default)]
    midnight_next_day_stem: bool,
    #[serde(default)]
    longitude: Option<f64>,
    #[serde(default)]
    strength_method: Option<String>,
    #[serde(default)]
    year: Option<i32>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    save: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveRecordRequest {
    input_datetime: String,
    #[serde(default)]
    gender: Option<String>,
    #[serde(default)]
    day_boundary: Option<String>,
    chart: JsonValue,
}

fn parse_gender(value: Option<&str>) -> Result<Option<Gender>> {
    match value.map(str::trim) {
        None | Some("") | Some("不排大运") | Some("unspecified") => Ok(None),
        Some(text) => Gender::parse(text)
            .map(Some)
            .ok_or_else(|| anyhow!("无法识别性别：{text}（可用：男 / 女）")),
    }
}

fn parse_options(req: &JudgeRequest) -> Result<ChartOptions> {
    let boundary_text = req.day_boundary.as_deref().unwrap_or("zichu");
    let boundary = DayBoundary::parse(boundary_text)
        .ok_or_else(|| anyhow!("无法识别换日规则：{boundary_text}（可用：zichu / midnight）"))?;
    if boundary == DayBoundary::ZiChu && req.midnight_next_day_stem {
        bail!("midnightNextDayStem 仅在 dayBoundary=midnight 下生效");
    }
    let method_text = req.strength_method.as_deref().unwrap_or("simple");
    let method = StrengthMethod::parse(method_text)
        .ok_or_else(|| anyhow!("无法识别旺衰算法：{method_text}（可用：simple / weighted）"))?;
    Ok(ChartOptions {
        day_boundary: boundary,
        midnight_hour_from_next_day: req.midnight_next_day_stem,
        longitude: req.longitude,
        strength_method: method,
    })
}

pub(crate) fn api_init_store(args: Vec<String>) -> Result<JsonValue> {
    let path = args
        .first()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("缺少数据库路径"))?;
    let dsn = format!("sqlite:{path}");
    let mut store = db::connect(Some(dsn.as_str()))?;
    let applied = db::init_schema(&mut store)?;
    let rules = db::seed_embedded(&mut store)?;
    let (provinces, cities) = db::seed_embedded_places(&mut store)?;
    *DSN.lock().map_err(|_| anyhow!("状态锁失败"))? = Some(dsn);
    Ok(json!({
        "ok": true,
        "appliedMigrations": applied,
        "rules": rules,
        "provinces": provinces,
        "cities": cities,
    }))
}

pub(crate) fn api_judge(args: Vec<String>) -> Result<JsonValue> {
    let raw = args.first().map(String::as_str).unwrap_or("");
    let req: JudgeRequest = serde_json::from_str(raw).context("解析 judge 请求失败")?;
    let options = parse_options(&req)?;
    let gender = parse_gender(req.gender.as_deref())?;
    let mode_text = req.mode.as_deref().unwrap_or("plain");
    let mode = DisplayMode::parse(mode_text)
        .ok_or_else(|| anyhow!("无法识别显示模式：{mode_text}（可用：plain / pro）"))?;

    let chart = bazi::compute_chart_from_str(&req.datetime, gender, &options)?;
    let facts = facts::build_facts(&chart);
    let rules = db::load_rules_fallback(current_dsn().as_deref(), req.category.as_deref())?;
    let matched = interpreter::match_rules(&rules, &facts);
    let liunian = match req.year {
        Some(year) => Some(liunian::for_year(&chart, year)?),
        None => None,
    };
    let record_id = if req.save {
        let dsn = require_dsn()?;
        let mut store = db::connect(Some(dsn.as_str()))?;
        let chart_value = serde_json::to_value(&chart)?;
        Some(db::save_chart_record(
            &mut store,
            &chart.input.datetime,
            chart.input.gender.map(|g| g.name()),
            chart.input.day_boundary.name(),
            &chart_value,
        )?)
    } else {
        None
    };

    let mut text = render::chart_to_text(&chart, mode);
    if let Some(info) = &liunian {
        text.push_str(&render::liunian_to_text(info, mode));
    }
    text.push('\n');
    text.push_str(&render::judgments_to_text(&matched, mode));

    let mut markdown = report::chart_to_markdown(&chart, mode);
    if let Some(info) = &liunian {
        markdown.push_str(&report::liunian_to_markdown(info, mode));
    }
    markdown.push('\n');
    markdown.push_str(&report::judgments_to_markdown(&matched, mode));

    Ok(json!({
        "ok": true,
        "chart": chart,
        "judgments": matched,
        "liunian": liunian,
        "recordId": record_id,
        "text": text,
        "markdown": markdown,
    }))
}

pub(crate) fn api_save_record(args: Vec<String>) -> Result<JsonValue> {
    let raw = args.first().map(String::as_str).unwrap_or("");
    let req: SaveRecordRequest = serde_json::from_str(raw).context("解析 saveRecord 请求失败")?;
    let dsn = require_dsn()?;
    let mut store = db::connect(Some(dsn.as_str()))?;
    let id = db::save_chart_record(
        &mut store,
        &req.input_datetime,
        req.gender.as_deref(),
        req.day_boundary.as_deref().unwrap_or("子初换日(23:00)"),
        &req.chart,
    )?;
    Ok(json!({ "ok": true, "recordId": id }))
}

pub(crate) fn api_list_records(args: Vec<String>) -> Result<JsonValue> {
    let limit_text = args.first().map(String::as_str).unwrap_or("").trim();
    let limit = if limit_text.is_empty() {
        20
    } else {
        limit_text.parse::<i64>().context("limit 必须是整数")?
    };
    let dsn = require_dsn()?;
    let mut store = db::connect(Some(dsn.as_str()))?;
    let records = db::list_chart_records(&mut store, limit)?;
    Ok(json!({ "ok": true, "records": records }))
}

pub(crate) fn api_delete_record(args: Vec<String>) -> Result<JsonValue> {
    let id_text = args.first().map(String::as_str).unwrap_or("").trim();
    let id = id_text.parse::<i64>().context("id 必须是整数")?;
    let dsn = require_dsn()?;
    let mut store = db::connect(Some(dsn.as_str()))?;
    let deleted = db::delete_chart_record(&mut store, id)?;
    Ok(json!({ "ok": true, "deleted": deleted }))
}

fn load_provinces(dsn: Option<&str>) -> Vec<String> {
    if let Some(dsn) = dsn
        && let Ok(mut store) = db::connect(Some(dsn))
        && let Ok(names) = db::load_province_names(&mut store)
        && !names.is_empty()
    {
        return names;
    }
    places::province_names()
}

fn load_cities(dsn: Option<&str>, province: &str) -> Vec<places::City> {
    if let Some(dsn) = dsn
        && let Ok(mut store) = db::connect(Some(dsn))
        && let Ok(cities) = db::load_cities(&mut store, province)
        && !cities.is_empty()
    {
        return cities;
    }
    places::cities_of(province)
}

fn find_city(dsn: Option<&str>, province: &str, city: &str) -> Option<places::City> {
    if let Some(dsn) = dsn
        && let Ok(mut store) = db::connect(Some(dsn))
        && let Ok(Some(found)) = db::find_city(&mut store, province, city)
    {
        return Some(found);
    }
    places::find_city(province, city)
}

pub(crate) fn api_provinces(_args: Vec<String>) -> Result<JsonValue> {
    let names = load_provinces(current_dsn().as_deref());
    Ok(json!({ "ok": true, "provinces": names }))
}

pub(crate) fn api_cities(args: Vec<String>) -> Result<JsonValue> {
    let province = args.first().map(String::as_str).unwrap_or("").trim();
    let cities = load_cities(current_dsn().as_deref(), province);
    Ok(json!({ "ok": true, "cities": cities }))
}

pub(crate) fn api_find_city(args: Vec<String>) -> Result<JsonValue> {
    let province = args.first().map(String::as_str).unwrap_or("").trim();
    let city = args.get(1).map(String::as_str).unwrap_or("").trim();
    let found = find_city(current_dsn().as_deref(), province, city);
    Ok(json!({ "ok": true, "city": found }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn store_flow_and_judge_on_sqlite() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("baguabazi-ohos-{}-{suffix}.db", std::process::id()));
        let path_text = path.to_string_lossy().to_string();

        let init = api_init_store(vec![path_text]).unwrap();
        assert_eq!(init["ok"], true);
        assert_eq!(init["rules"], 124);
        assert_eq!(init["provinces"], 34);
        assert_eq!(init["cities"], 388);

        let provinces = api_provinces(vec![]).unwrap();
        let names = provinces["provinces"].as_array().unwrap();
        assert!(names.iter().any(|name| name.as_str() == Some("北京市")));

        let cities = api_cities(vec!["北京市".to_string()]).unwrap();
        assert!(!cities["cities"].as_array().unwrap().is_empty());
        let city = api_find_city(vec!["北京市".to_string(), "北京市".to_string()]).unwrap();
        assert!(city["city"]["longitude"].as_f64().unwrap() > 115.0);

        let request = json!({
            "datetime": "2000-01-01 00:00",
            "gender": "男",
            "dayBoundary": "zichu",
            "mode": "plain",
            "save": true
        });
        let judged = api_judge(vec![request.to_string()]).unwrap();
        assert_eq!(judged["ok"], true);
        let text = judged["text"].as_str().unwrap();
        assert!(text.contains("四柱"));
        assert!(text.contains("己卯"));
        let record_id = judged["recordId"].as_i64().expect("应保存排盘记录");

        let records = api_list_records(vec!["10".to_string()]).unwrap();
        assert_eq!(records["records"].as_array().unwrap().len(), 1);
        assert_eq!(records["records"][0]["id"].as_i64(), Some(record_id));

        let deleted = api_delete_record(vec![record_id.to_string()]).unwrap();
        assert_eq!(deleted["deleted"], true);
        let records = api_list_records(vec!["10".to_string()]).unwrap();
        assert!(records["records"].as_array().unwrap().is_empty());

        let save = api_save_record(vec![
            json!({
                "inputDatetime": "2000-01-01 00:00",
                "gender": "男",
                "dayBoundary": "子初换日(23:00)",
                "chart": {"pillars": "test"}
            })
            .to_string(),
        ])
        .unwrap();
        assert_eq!(save["ok"], true);
        assert!(save["recordId"].as_i64().unwrap() > 0);

        let bad = api_judge(vec![json!({"datetime": "not-a-date"}).to_string()]);
        assert!(bad.is_err());

        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }
}
