//! 桌面侧省市数据：优先读取数据库，失败或未灌库时回退核心内置数据。

pub use baguabazi_core::places::{
    City, PLACES_JSON, Province, cities_of, find_city, load_embedded, province_names,
};

use crate::db;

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
