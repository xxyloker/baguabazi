//! 大运排算：阳男阴女顺行、阴男阳女逆行，三天折一年。

use anyhow::Result;
use chrono::{Datelike, NaiveDateTime};

use crate::bazi::{DayunInfo, DayunStep, Gender};
use crate::ganzhi::*;
use crate::solar_terms::{self, JieMoment};

pub(crate) fn compute_dayun(
    birth: NaiveDateTime,
    year_gz: GanZhi,
    month_gz: GanZhi,
    day_stem: Stem,
    gender: Gender,
    longitude: Option<f64>,
) -> Result<DayunInfo> {
    let yang_year = year_gz.stem.yin_yang() == YinYang::Yang;
    let forward = match gender {
        Gender::Male => yang_year,
        Gender::Female => !yang_year,
    };
    let target: JieMoment = if forward {
        solar_terms::next_jie_for(birth, longitude)?
    } else {
        solar_terms::prev_jie_for(birth, longitude)?
    };

    let diff = if forward {
        target.datetime.signed_duration_since(birth)
    } else {
        birth.signed_duration_since(target.datetime)
    };
    let secs = diff.num_seconds().max(0) as f64;

    // 三天折一年，一天折四个月，一小时折五天。
    let total_years = secs / (3.0 * 86400.0);
    let mut years = total_years.floor() as u32;
    let rem_months = (total_years - years as f64) * 12.0;
    let mut months = rem_months.floor() as u32;
    let mut days = ((rem_months - months as f64) * 30.0).round() as u32;
    if days >= 30 {
        days -= 30;
        months += 1;
    }
    if months >= 12 {
        months -= 12;
        years += 1;
    }

    let start_age = years;
    let start_dt = birth
        .checked_add_months(chrono::Months::new(years * 12 + months))
        .and_then(|dt| dt.checked_add_days(chrono::Days::new(days as u64)))
        .ok_or_else(|| anyhow::anyhow!("计算大运起运日期溢出：{birth}"))?;
    let start_year = start_dt.year();
    let sign = if forward { 1 } else { -1 };

    let steps = (0..10u32)
        .map(|k| build_dayun_step(k, day_stem, month_gz, sign, start_age, start_dt, start_year))
        .collect();

    let direction = if forward {
        "顺行".to_string()
    } else {
        "逆行".to_string()
    };
    let start_date = start_dt.format("%Y-%m-%d").to_string();
    let plain = format!(
        "大运{}，约 {} 岁 {} 个月 {} 天起运（{}）；每步约十年，可理解为人生阶段的外部主旋律，需配合原局一起看。",
        direction, years, months, days, start_date
    );
    let evidence = vec![
        format!("起运日期：{start_date}"),
        format!("起运年龄：{} 岁 {} 个月 {} 天", years, months, days),
        format!(
            "{}年{}，{}；阳男阴女顺行、阴男阳女逆行；三天折一年",
            year_gz.stem,
            if yang_year { "阳" } else { "阴" },
            gender.name()
        ),
    ];
    Ok(DayunInfo {
        direction,
        start_age_years: years,
        start_age_months: months,
        start_age_days: days,
        start_year,
        start_date,
        basis: evidence[2].clone(),
        steps,
        plain,
        evidence,
    })
}

fn build_dayun_step(
    k: u32,
    day_stem: Stem,
    month_gz: GanZhi,
    sign: i32,
    start_age: u32,
    start_dt: NaiveDateTime,
    start_year: i32,
) -> DayunStep {
    let gz = month_gz.next(sign * (k as i32 + 1));
    let hidden_ten_gods = hidden_stems(gz.branch)
        .iter()
        .map(|h| ten_god(day_stem, h.stem).name().to_string())
        .collect();
    let step_start_age = start_age + k * 10;
    let step_end_age = step_start_age + 10;
    let step_start_year = start_year + (k * 10) as i32;
    let step_start_date = format_date_offset(start_dt, k as i32 * 120);
    let step_end_date = format_date_offset(start_dt, (k as i32 + 1) * 120);
    let stem_ten_god = ten_god(day_stem, gz.stem).name().to_string();
    let step_plain = format!(
        "{}阶段（{}~{}岁）：外部主旋律偏向{}，可作为这一阶段的心态与选择参考。",
        gz.name(),
        step_start_age,
        step_end_age,
        ten_god_theme(&stem_ten_god)
    );
    let step_evidence = vec![
        format!("大运干支：{}", gz.name()),
        format!("起止日期：{} ~ {}", step_start_date, step_end_date),
        format!("天干十神：{stem_ten_god}"),
    ];
    DayunStep {
        gan_zhi: gz.name(),
        stem_ten_god,
        hidden_ten_gods,
        nayin: gz.nayin().to_string(),
        start_age: step_start_age,
        end_age: step_end_age,
        start_year: step_start_year,
        end_year: step_start_year + 10,
        start_date: step_start_date,
        end_date: step_end_date,
        plain: step_plain,
        evidence: step_evidence,
    }
}

pub(crate) fn ten_god_theme(ten_god: &str) -> &'static str {
    match ten_god {
        "比肩" => "自主、同辈合作与自我节奏",
        "劫财" => "竞争、伙伴关系与资源分配",
        "食神" => "技能、表达、作品与生活品质",
        "伤官" => "创意、表达、突破与锋芒",
        "正财" => "稳定收入、责任与务实积累",
        "偏财" => "机会、人脉与灵活资源",
        "正官" => "规则、责任、名誉与平台",
        "七杀" => "压力、竞争、执行与挑战",
        "正印" => "学习、平台、资质与贵人",
        "偏印" => "思考、专业、独立路径与洞察",
        _ => "综合成长与资源调配",
    }
}

fn format_date_offset(base: NaiveDateTime, months: i32) -> String {
    base.checked_add_months(chrono::Months::new(months.max(0) as u32))
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}
