//! 节气时刻封装。
//!
//! 农历/节气计算借用 `lunar-rs`（寿星天文历算法的 Rust 移植，MIT/Apache）。
//! 注意：只使用 `JieQi::from_index(year, index)` 取精确时刻，不使用
//! `Lunar::next_jie()/prev_jie()`（该 crate 当前版本对节气名称的映射有误）。
//!
//! 约定：所有时间均为北京时间（东八区）民用时。

use anyhow::{Result, anyhow};
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};
use lunar_rs::{JieQi, Solar};

use crate::true_solar;

/// 一年中 12 个“节”（月令分界），按日期先后排列。
/// 对应 `JieQi::from_index(year, idx)` 的奇数下标：小寒、立春、……、大雪。
pub const JIE_NAMES: [&str; 12] = [
    "小寒", "立春", "惊蛰", "清明", "立夏", "芒种", "小暑", "立秋", "白露", "寒露", "立冬", "大雪",
];

pub const JIE_INDEXES: [usize; 12] = [1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23];

/// 某个节对应的月支（寅月从立春开始）。
pub fn jie_month_branch(name: &str) -> Option<u8> {
    match name {
        "立春" => Some(2),  // 寅
        "惊蛰" => Some(3),  // 卯
        "清明" => Some(4),  // 辰
        "立夏" => Some(5),  // 巳
        "芒种" => Some(6),  // 午
        "小暑" => Some(7),  // 未
        "立秋" => Some(8),  // 申
        "白露" => Some(9),  // 酉
        "寒露" => Some(10), // 戌
        "立冬" => Some(11), // 亥
        "大雪" => Some(0),  // 子
        "小寒" => Some(1),  // 丑
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JieMoment {
    pub name: &'static str,
    /// 在 `JieQi::JIE_QI` 中的下标（1,3,...,23）。
    pub index: usize,
    pub datetime: NaiveDateTime,
}

pub fn solar_to_ndt(solar: &Solar) -> Result<NaiveDateTime> {
    let date = NaiveDate::from_ymd_opt(solar.year(), solar.month() as u32, solar.day() as u32)
        .ok_or_else(|| anyhow!("invalid solar term date: {:?}", solar))?;
    let time = NaiveTime::from_hms_opt(
        solar.hour() as u32,
        solar.minute() as u32,
        solar.second() as u32,
    )
    .ok_or_else(|| anyhow!("invalid solar term time: {:?}", solar))?;
    Ok(NaiveDateTime::new(date, time))
}

pub fn ndt_to_solar(dt: NaiveDateTime) -> Result<Solar> {
    use chrono::Timelike;
    Solar::from_ymd_hms(
        dt.year(),
        dt.month() as i32,
        dt.day() as i32,
        dt.hour() as i32,
        dt.minute() as i32,
        dt.second() as i32,
    )
    .map_err(|e| anyhow!("invalid solar datetime: {e}"))
}

/// 返回某公历年内的 12 个“节”时刻（小寒 → 大雪）。
pub fn jie_moments_for_year(year: i32) -> Result<Vec<JieMoment>> {
    let mut moments = Vec::with_capacity(JIE_INDEXES.len());
    for (i, &idx) in JIE_INDEXES.iter().enumerate() {
        let jq = JieQi::from_index(year, idx as isize);
        let datetime = solar_to_ndt(&jq.solar()).map_err(|e| {
            anyhow!(
                "lunar-rs 返回无效节气时刻（{year} 年 {}）：{e}",
                JIE_NAMES[i]
            )
        })?;
        moments.push(JieMoment {
            name: JIE_NAMES[i],
            index: idx,
            datetime,
        });
    }
    Ok(moments)
}

/// 该年的立春时刻（北京时间）。
pub fn li_chun(year: i32) -> Result<NaiveDateTime> {
    let jq = JieQi::from_index(year, 3);
    solar_to_ndt(&jq.solar()).map_err(|e| anyhow!("lunar-rs 返回无效立春时刻（{year} 年）：{e}"))
}

/// 该年的立春时刻，按指定经度换算到同一时制（None = 北京时间）。
pub fn li_chun_for(year: i32, longitude: Option<f64>) -> Result<NaiveDateTime> {
    Ok(true_solar::to_true_solar_option(li_chun(year)?, longitude))
}

fn localize_moment(mut moment: JieMoment, longitude: Option<f64>) -> JieMoment {
    if let Some(lon) = longitude {
        moment.datetime = true_solar::to_true_solar(moment.datetime, lon);
    }
    moment
}

/// 出生时刻之前（含同一时刻）最近的一个“节”（北京时间）。
pub fn prev_jie(dt: NaiveDateTime) -> Result<JieMoment> {
    prev_jie_for(dt, None)
}

/// 出生时刻之前（含同一时刻）最近的一个“节”。
///
/// `dt` 与返回的 `datetime` 处于同一时制：`longitude = Some` 时为真太阳时，
/// `None` 时为北京时间。
pub fn prev_jie_for(dt: NaiveDateTime, longitude: Option<f64>) -> Result<JieMoment> {
    let mut candidates = jie_moments_for_year(dt.year() - 1)?;
    candidates.extend(jie_moments_for_year(dt.year())?);
    candidates
        .into_iter()
        .map(|m| localize_moment(m, longitude))
        .filter(|m| m.datetime <= dt)
        .max_by_key(|m| m.datetime)
        .ok_or_else(|| anyhow!("未找到 {dt} 之前的节气"))
}

/// 出生时刻之后（严格大于）最近的一个“节”（北京时间）。
pub fn next_jie(dt: NaiveDateTime) -> Result<JieMoment> {
    next_jie_for(dt, None)
}

/// 出生时刻之后（严格大于）最近的一个“节”。
///
/// `dt` 与返回的 `datetime` 处于同一时制：`longitude = Some` 时为真太阳时，
/// `None` 时为北京时间。
pub fn next_jie_for(dt: NaiveDateTime, longitude: Option<f64>) -> Result<JieMoment> {
    let mut candidates = jie_moments_for_year(dt.year())?;
    candidates.extend(jie_moments_for_year(dt.year() + 1)?);
    candidates
        .into_iter()
        .map(|m| localize_moment(m, longitude))
        .filter(|m| m.datetime > dt)
        .min_by_key(|m| m.datetime)
        .ok_or_else(|| anyhow!("未找到 {dt} 之后的节气"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn lichun_2024() {
        let dt = li_chun(2024).unwrap();
        // 2024 立春：2024-02-04 16:27 左右（北京时间）
        assert_eq!(dt.date(), NaiveDate::from_ymd_opt(2024, 2, 4).unwrap());
        assert_eq!(dt.format("%H:%M").to_string(), "16:27");
    }

    #[test]
    fn prev_next_jie_around_2000_new_year() {
        let dt = NaiveDate::from_ymd_opt(2000, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let prev = prev_jie(dt).unwrap();
        assert_eq!(prev.name, "大雪");
        assert_eq!(prev.datetime.format("%Y-%m-%d").to_string(), "1999-12-07");

        let next = next_jie(dt).unwrap();
        assert_eq!(next.name, "小寒");
        assert_eq!(next.datetime.format("%Y-%m-%d").to_string(), "2000-01-06");
    }

    #[test]
    fn boundary_at_exact_jie_moment() {
        // 立春 12:00 之前属于丑月，之后属于寅月。
        let before = NaiveDate::from_ymd_opt(2024, 2, 4)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert_eq!(prev_jie(before).unwrap().name, "小寒");
        assert_eq!(next_jie(before).unwrap().name, "立春");

        let after = NaiveDate::from_ymd_opt(2024, 2, 4)
            .unwrap()
            .and_hms_opt(17, 0, 0)
            .unwrap();
        assert_eq!(prev_jie(after).unwrap().name, "立春");
        assert_eq!(next_jie(after).unwrap().name, "惊蛰");
    }

    #[test]
    fn invalid_lunar_term_date_returns_error() {
        // lunar-rs 在公元 1000 年会给出 2 月 29 日（非闰年）的无效节气日期，应返回 Err 而不是 panic。
        assert!(jie_moments_for_year(1000).is_err());
    }
}
