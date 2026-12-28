//! 流年查询：按立春换年口径给出流年干支、所在大运、十神与柱位关系提示。

use anyhow::{Result, bail};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::bazi::{self, Chart};
use crate::ganzhi::{self, GanZhi, ten_god};
use crate::solar_terms;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LiunianInfo {
    pub year: i32,
    /// 流年参考日：该年立春（流年按立春换年）。
    pub reference_date: String,
    pub gan_zhi: String,
    pub year_ten_god: String,
    /// 参考日相对出生日的周岁近似。
    pub age_approx: i32,
    pub dayun_gan_zhi: Option<String>,
    pub dayun_ten_god: Option<String>,
    pub dayun_range: Option<String>,
    pub relations: Vec<String>,
    pub note: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 流年口径、大运与柱位关系依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

fn full_age_years(birth: NaiveDate, on: NaiveDate) -> i32 {
    let mut years = on.year() - birth.year();
    if (on.month(), on.day()) < (birth.month(), birth.day()) {
        years -= 1;
    }
    years
}

fn step_contains_date(step: &bazi::DayunStep, reference: NaiveDate) -> bool {
    match (
        NaiveDate::parse_from_str(&step.start_date, "%Y-%m-%d").ok(),
        NaiveDate::parse_from_str(&step.end_date, "%Y-%m-%d").ok(),
    ) {
        (Some(start), Some(end)) => reference >= start && reference < end,
        _ => reference.year() >= step.start_year && reference.year() < step.end_year,
    }
}

fn pillar_relations(label: &str, target: GanZhi, flow: GanZhi) -> Vec<String> {
    let mut out = Vec::new();
    if ganzhi::branch_liu_chong(target.branch, flow.branch) {
        out.push(format!("与{label}支{}六冲", target.branch));
    }
    if ganzhi::branch_liu_he(target.branch, flow.branch) {
        out.push(format!("与{label}支{}六合", target.branch));
    }
    if ganzhi::branch_liu_hai(target.branch, flow.branch) {
        out.push(format!("与{label}支{}相害", target.branch));
    }
    if ganzhi::stem_combine(target.stem, flow.stem).is_some() {
        out.push(format!("与{label}干{}五合", target.stem));
    }
    if ganzhi::stem_clash(target.stem, flow.stem) {
        out.push(format!("与{label}干{}相冲", target.stem));
    }
    out
}

pub fn for_year(chart: &Chart, year: i32) -> Result<LiunianInfo> {
    if !(1..=9999).contains(&year) {
        bail!("流年年份需在公元 1–9999 之间，当前为 {year}");
    }
    let gz = GanZhi::from_index((year - 1984).rem_euclid(60) as usize);
    let birth = bazi::parse_datetime(&chart.input.datetime)?;
    let reference = solar_terms::li_chun(year)?.date();
    let age_approx = full_age_years(birth.date(), reference);
    let day_gz = GanZhi::from_name(&chart.pillars.day.gan_zhi)
        .ok_or_else(|| anyhow::anyhow!("日柱干支无法解析：{}", chart.pillars.day.gan_zhi))?;

    let step = chart.dayun.as_ref().and_then(|dayun| {
        dayun
            .steps
            .iter()
            .find(|step| step_contains_date(step, reference))
    });
    let (dayun_gan_zhi, dayun_ten_god, dayun_range) = match step {
        Some(step) => {
            let ten_god_text = GanZhi::from_name(&step.gan_zhi)
                .map(|gz| ten_god(day_gz.stem, gz.stem).name().to_string());
            (
                Some(step.gan_zhi.clone()),
                ten_god_text,
                Some(format!("{}-{}", step.start_year, step.end_year)),
            )
        }
        None => (None, None, None),
    };

    let mut relations = Vec::new();
    let pillars = chart.pillars.gan_zhi();
    for (label, target) in ["年", "月", "日", "时"].iter().zip(pillars) {
        relations.extend(pillar_relations(label, target, gz));
    }
    if let Some(step) = step
        && let Some(step_gz) = GanZhi::from_name(&step.gan_zhi)
    {
        relations.extend(pillar_relations("大运", step_gz, gz));
    }

    let reference_date = reference.format("%Y-%m-%d").to_string();
    let year_ten_god = ten_god(day_gz.stem, gz.stem).name().to_string();
    let theme = crate::dayun::ten_god_theme(&year_ten_god);
    let dayun_plain = match (&dayun_gan_zhi, &dayun_ten_god) {
        (Some(gz_text), Some(god)) => format!(
            "所在{}阶段，阶段主题偏向{}。",
            gz_text,
            crate::dayun::ten_god_theme(god)
        ),
        _ => "该年立春尚未进入第一步大运。".to_string(),
    };
    let plain = format!(
        "{}年（{}）对你来说更像是偏向「{}」的一年；{}具体还要结合原局与大运整体看。",
        year,
        gz.name(),
        theme,
        dayun_plain
    );
    let mut evidence = vec![
        format!("参考日（立春）：{reference_date}"),
        format!("流年干支：{}，流年十神：{year_ten_god}", gz.name()),
        format!(
            "大运匹配：{}",
            dayun_range.clone().unwrap_or_else(|| "未交运".to_string())
        ),
    ];
    if relations.is_empty() {
        evidence.push("与原局四柱及大运未见明显冲合".to_string());
    } else {
        evidence.extend(relations.iter().cloned());
    }
    Ok(LiunianInfo {
        year,
        reference_date,
        gan_zhi: gz.name(),
        year_ten_god,
        age_approx,
        dayun_gan_zhi,
        dayun_ten_god,
        dayun_range,
        relations,
        note: "流年以立春换年，参考日为当年立春；大运按交运日期匹配。该结果仅作传统命理参考，具体需结合原局、大运与流年互动综合判断。".to_string(),
        plain,
        evidence,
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
        assert_eq!(info.year_ten_god, "食神");
        assert_eq!(info.reference_date, "2020-02-04");
        assert_eq!(info.age_approx, 20);
        assert_eq!(info.dayun_gan_zhi.as_deref(), Some("甲戌"));
        assert_eq!(info.dayun_ten_god.as_deref(), Some("七杀"));
        assert_eq!(info.dayun_range.as_deref(), Some("2018-2028"));
        assert!(info.relations.iter().any(|item| item.contains("六冲")));
    }

    #[test]
    fn liunian_matches_dayun_by_exact_start_date() {
        // 2000-08-14 男：起运日期 2008-09-03，2008 立春尚未交运，2009 立春已进入第一步大运
        let chart = crate::bazi::compute_chart_from_str(
            "2000-08-14 12:00",
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let before = for_year(&chart, 2008).unwrap();
        assert!(before.dayun_gan_zhi.is_none());
        let after = for_year(&chart, 2009).unwrap();
        assert_eq!(after.dayun_gan_zhi.as_deref(), Some("乙酉"));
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
