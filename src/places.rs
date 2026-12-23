//! 省级行政区与地级市经纬度数据（用于界面省市联动与真太阳时经度填充）。
//!
//! 内置数据来自 `data/cities.json`，可由 `baguabazi db seed` 同步进数据库（默认 SQLite，可选 PostgreSQL）；
//! 界面优先读取数据库，数据库不可用或未灌库时回退到内置数据。

use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::db;

/// 一个省级行政区及其下属城市。
#[derive(Clone, Debug, Deserialize)]
pub struct Province {
    pub name: String,
    pub cities: Vec<City>,
}

/// 城市中心点坐标（东经、北纬为正）。
#[derive(Clone, Debug, Deserialize)]
pub struct City {
    pub name: String,
    pub longitude: f64,
    pub latitude: f64,
}

/// 内置省市坐标种子数据（编译时嵌入）。
pub const PLACES_JSON: &str = include_str!("../data/cities.json");

pub fn load_embedded() -> Result<Vec<Province>> {
    serde_json::from_str::<Vec<Province>>(PLACES_JSON)
        .context("解析内置省市数据 data/cities.json 失败")
}

fn embedded() -> &'static [Province] {
    static PROVINCES: OnceLock<Vec<Province>> = OnceLock::new();
    PROVINCES.get_or_init(|| load_embedded().expect("内置 data/cities.json 必须是合法 JSON"))
}

/// 内置省级行政区名称列表（保持数据文件顺序）。
pub fn province_names() -> Vec<String> {
    embedded()
        .iter()
        .map(|province| province.name.clone())
        .collect()
}

/// 内置某省的城市列表。
pub fn cities_of(province: &str) -> Vec<City> {
    embedded()
        .iter()
        .find(|item| item.name == province)
        .map(|item| item.cities.clone())
        .unwrap_or_default()
}

/// 在内置数据中查找城市坐标。
pub fn find_city(province: &str, city: &str) -> Option<City> {
    embedded()
        .iter()
        .find(|item| item.name == province)
        .and_then(|item| item.cities.iter().find(|item| item.name == city))
        .cloned()
}

/// 优先从数据库读取省级行政区列表；失败或未灌库时回退内置数据。
pub fn load_province_names(dsn: Option<&str>) -> Vec<String> {
    if let Ok(mut client) = db::connect(dsn)
        && let Ok(names) = db::load_province_names(&mut client)
        && !names.is_empty()
    {
        return names;
    }
    province_names()
}

/// 优先从数据库读取某省城市；失败或未灌库时回退内置数据。
pub fn load_cities_for(dsn: Option<&str>, province: &str) -> Vec<City> {
    if let Ok(mut client) = db::connect(dsn)
        && let Ok(cities) = db::load_cities(&mut client, province)
        && !cities.is_empty()
    {
        return cities;
    }
    cities_of(province)
}

/// 查找城市坐标：优先数据库，失败时回退内置数据。
pub fn find_city_with_fallback(dsn: Option<&str>, province: &str, city: &str) -> Option<City> {
    if let Ok(mut client) = db::connect(dsn)
        && let Ok(Some(found)) = db::find_city(&mut client, province, city)
    {
        return Some(found);
    }
    find_city(province, city)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_places_cover_all_provinces() {
        let provinces = embedded();
        assert_eq!(provinces.len(), 34);
        for province in provinces {
            assert!(!province.name.is_empty());
            assert!(
                !province.cities.is_empty(),
                "{} 缺少城市数据",
                province.name
            );
            for city in &province.cities {
                assert!(!city.name.is_empty());
                assert!(
                    (70.0..=140.0).contains(&city.longitude),
                    "{} {} 经度异常：{}",
                    province.name,
                    city.name,
                    city.longitude
                );
                assert!(
                    (3.0..=54.0).contains(&city.latitude),
                    "{} {} 纬度异常：{}",
                    province.name,
                    city.name,
                    city.latitude
                );
            }
        }
    }

    #[test]
    fn finds_major_city_coordinates() {
        let beijing = find_city("北京市", "北京市").expect("应包含北京市");
        assert!((beijing.longitude - 116.4).abs() < 0.2);

        let guangzhou = find_city("广东省", "广州市").expect("应包含广州市");
        assert!((guangzhou.longitude - 113.26).abs() < 0.2);

        assert!(find_city("广东省", "不存在的城市").is_none());
    }

    #[test]
    fn cities_of_unknown_province_is_empty() {
        assert!(cities_of("不存在省").is_empty());
    }
}
