//! 流年查询：按指定公历年给出流年干支、所在大运及与日柱的关系提示。

use anyhow::{Result, bail};
use chrono::Datelike;
use serde::{Deserialize, Serialize};

use crate::bazi::{self, Chart};
use crate::ganzhi::{self, GanZhi};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LiunianInfo {
    pub year: i32,
    pub gan_zhi: String,
    /// 流年减去出生年份，约为周岁/岁数参考。
    pub age_approx: i32,
    pub dayun_gan_zhi: Option<String>,
    pub dayun_range: Option<String>,
    pub relations: Vec<String>,
    pub note: String,
}

pub fn for_year(chart: &Chart, year: i32) -> Result<LiunianInfo> {
    if !(1..=9999).contains(&year) {
        bail!("流年年份需在公元 1–9999 之间，当前为 {year}");
    }
    let gz = GanZhi::from_index((year - 1984).rem_euclid(60) as usize);
    let birth = bazi::parse_datetime(&chart.input.datetime)?;
    let age_approx = year - birth.year();
    let (dayun_gan_zhi, dayun_range) = match &chart.dayun {
        Some(dayun) => match dayun
            .steps
            .iter()
            .find(|step| year >= step.start_year && year < step.end_year)
        {
            Some(step) => (
                Some(step.gan_zhi.clone()),
                Some(format!("{}-{}", step.start_year, step.end_year)),
            ),
            None => (None, None),
        },
        None => (None, None),
    };
    let day_gz = GanZhi::from_name(&chart.pillars.day.gan_zhi)
        .ok_or_else(|| anyhow::anyhow!("日柱干支无法解析：{}", chart.pillars.day.gan_zhi))?;
    let mut relations = Vec::new();
    if ganzhi::branch_liu_chong(day_gz.branch, gz.branch) {
        relations.push(format!("与日支{}六冲", day_gz.branch));
    }
    if ganzhi::branch_liu_he(day_gz.branch, gz.branch) {
        relations.push(format!("与日支{}六合", day_gz.branch));
    }
    if ganzhi::branch_liu_hai(day_gz.branch, gz.branch) {
        relations.push(format!("与日支{}相害", day_gz.branch));
    }
    if ganzhi::stem_combine(day_gz.stem, gz.stem).is_some() {
        relations.push(format!("与日干{}五合", day_gz.stem));
    }
    if ganzhi::stem_clash(day_gz.stem, gz.stem) {
        relations.push(format!("与日干{}相冲", day_gz.stem));
    }
    Ok(LiunianInfo {
        year,
        gan_zhi: gz.name(),
        age_approx,
        dayun_gan_zhi,
        dayun_range,
        relations,
        note: "流年干支按公历年份对应六十甲子排布，仅作传统命理参考；具体吉凶需结合原局、大运与流年互动综合判断。".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bazi::{ChartOptions, Gender};

    #[test]
    fn liunian_for_known_chart() {
        let chart = crate::bazi::compute_chart_from_str(
            "2000-01-01 00:00",
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let info = for_year(&chart, 2020).unwrap();
        assert_eq!(info.gan_zhi, "庚子");
        assert_eq!(info.age_approx, 20);
        assert_eq!(info.dayun_gan_zhi.as_deref(), Some("甲戌"));
        assert_eq!(info.dayun_range.as_deref(), Some("2018-2028"));
        assert!(info.relations.iter().any(|item| item.contains("六冲")));
    }

    #[test]
    fn liunian_rejects_invalid_year() {
        let chart = crate::bazi::compute_chart(
            chrono::NaiveDate::from_ymd_opt(2000, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            None,
            &ChartOptions::default(),
        )
        .unwrap();
        assert!(for_year(&chart, 0).is_err());
    }
}
