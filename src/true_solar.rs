//! 真太阳时校正。
//!
//! 真太阳时 = 北京时间 + (经度 - 120°) × 4 分钟 + 均时差。
//! 均时差采用 NOAA 近似式（误差约 ±0.3 分钟量级），用于时柱/日柱与节气边界判断足够。
//!
//! 注意：校正的是“本地时钟读数”，绝对时刻不变；因此节气时刻也需用同一经度与
//! 均时差换算到同一时制后再比较，避免节气边界附近出现不一致。

use anyhow::{Result, bail};
use chrono::{Datelike, NaiveDateTime, TimeDelta, Timelike};

pub const STANDARD_MERIDIAN: f64 = 120.0;

pub fn validate_longitude(longitude: f64) -> Result<()> {
    if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) {
        bail!("经度需在 -180 到 180 之间（东经为正），收到：{longitude}");
    }
    Ok(())
}

/// 经度带来的钟表差（分钟）：每偏离 120°E 一度差 4 分钟。
pub fn longitude_offset_minutes(longitude: f64) -> f64 {
    (longitude - STANDARD_MERIDIAN) * 4.0
}

/// 均时差（分钟）：真太阳时 - 平太阳时。
pub fn equation_of_time_minutes(dt: NaiveDateTime) -> f64 {
    let day_of_year = f64::from(dt.ordinal());
    let hour =
        f64::from(dt.hour()) + f64::from(dt.minute()) / 60.0 + f64::from(dt.second()) / 3600.0;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (day_of_year - 1.0 + (hour - 12.0) / 24.0);
    229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin())
}

/// 总偏移（分钟）= 经度差 + 均时差。
pub fn offset_minutes(dt: NaiveDateTime, longitude: f64) -> f64 {
    longitude_offset_minutes(longitude) + equation_of_time_minutes(dt)
}

/// 把北京时间换算为指定经度的真太阳时钟表读数。
pub fn to_true_solar(dt: NaiveDateTime, longitude: f64) -> NaiveDateTime {
    let secs = (offset_minutes(dt, longitude) * 60.0).round() as i64;
    dt + TimeDelta::seconds(secs)
}

pub fn to_true_solar_option(dt: NaiveDateTime, longitude: Option<f64>) -> NaiveDateTime {
    match longitude {
        Some(lon) => to_true_solar(dt, lon),
        None => dt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap()
    }

    #[test]
    fn eot_known_values() {
        // 2 月中旬约 -14.2 分钟，11 月初约 +16.4 分钟
        let e1 = equation_of_time_minutes(dt(2024, 2, 11, 12, 0));
        assert!((e1 + 14.2).abs() < 1.0, "EoT(Feb 11) = {e1}");
        let e2 = equation_of_time_minutes(dt(2023, 11, 3, 12, 0));
        assert!((e2 - 16.4).abs() < 1.0, "EoT(Nov 3) = {e2}");
    }

    #[test]
    fn longitude_offset_and_true_solar() {
        assert!((longitude_offset_minutes(120.0)).abs() < 1e-9);
        assert!((longitude_offset_minutes(116.4) + 14.4).abs() < 1e-9);
        assert!((longitude_offset_minutes(87.6) + 129.6).abs() < 1e-9);

        // 乌鲁木齐经度 87.6°E，2024-02-10 12:00 北京时间 → 真太阳时约 09:36
        let base = dt(2024, 2, 10, 12, 0);
        let offset = offset_minutes(base, 87.6);
        assert!((-145.0..-140.0).contains(&offset), "offset = {offset}");
        let shifted = to_true_solar(base, 87.6);
        assert_eq!(shifted.format("%Y-%m-%d").to_string(), "2024-02-10");
        assert_eq!(shifted.hour(), 9);
    }

    #[test]
    fn validates_longitude() {
        assert!(validate_longitude(116.4).is_ok());
        assert!(validate_longitude(180.0).is_ok());
        assert!(validate_longitude(-180.0).is_ok());
        assert!(validate_longitude(181.0).is_err());
        assert!(validate_longitude(f64::NAN).is_err());
    }
}
