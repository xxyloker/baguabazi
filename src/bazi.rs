//! 八字排盘引擎：四柱、十神、藏干、五行统计、大运、神煞、刑冲合害。
//!
//! 输入时间默认按北京时间（东八区）民用时理解；设置 `longitude` 后启用真太阳时校正。
//! 四柱规则：
//! - 年柱以立春为界；
//! - 月柱以十二“节”为界，五虎遁定月干；
//! - 日柱按儒略日连续推算，默认子初（23:00）换日，可切换为 0 点换日；
//! - 时柱五鼠遁定时干。

use anyhow::{Result, bail};
use chrono::{Datelike, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::dayun::compute_dayun;
use crate::ganzhi::*;
use crate::geju::{self, PatternInfo, YongshenInfo};
use crate::pattern_analysis::{self, PatternAnalysis};
use crate::qisha::{self, QishaAnalysis};
use crate::relations::{self, Relation};
use crate::shensha::{self, ShenShaHit};
use crate::solar_terms;
use crate::strength::{compute_strength, compute_wuxing};
use crate::true_solar;

/// 排盘结果 JSON 的结构版本；新增兼容字段时递增。
pub const CHART_SCHEMA_VERSION: u32 = 3;

/// 旧记录没有 `schema_version` 字段时按版本 1 处理。
fn default_chart_schema_version() -> u32 {
    1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    #[serde(rename = "男")]
    Male,
    #[serde(rename = "女")]
    Female,
}

impl Gender {
    pub fn name(self) -> &'static str {
        match self {
            Gender::Male => "男",
            Gender::Female => "女",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "男" | "male" | "m" | "1" => Some(Gender::Male),
            "女" | "female" | "f" | "2" => Some(Gender::Female),
            _ => None,
        }
    }
}

/// 旺衰计算流派：简单粗评或加权粗评。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StrengthMethod {
    #[default]
    Simple,
    Weighted,
}

impl StrengthMethod {
    pub const ALL: [StrengthMethod; 2] = [StrengthMethod::Simple, StrengthMethod::Weighted];

    pub fn name(self) -> &'static str {
        match self {
            StrengthMethod::Simple => "简单粗评",
            StrengthMethod::Weighted => "加权粗评",
        }
    }

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "simple" | "粗评" => Some(StrengthMethod::Simple),
            "weighted" | "加权" => Some(StrengthMethod::Weighted),
            _ => None,
        }
    }
}

/// 日柱换日规则：子初（23:00）或子正（0:00）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayBoundary {
    /// 23:00 起算次日（传统子初换日，默认）。
    ZiChu,
    /// 0:00 换日（晚子时仍算当日）。
    Midnight,
}

impl DayBoundary {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "zichu" | "23" | "子初" | "子时" => Some(DayBoundary::ZiChu),
            "midnight" | "0" | "0点" | "子正" => Some(DayBoundary::Midnight),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DayBoundary::ZiChu => "子初换日(23:00)",
            DayBoundary::Midnight => "子正换日(00:00)",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChartOptions {
    pub day_boundary: DayBoundary,
    /// 仅在 `day_boundary = Midnight` 且出生在 23:00-23:59 时生效：
    /// - `false`（默认）：晚子时的时干按**当天**日干起（五鼠遁随日柱）；
    /// - `true`：晚子时的时干按**次日**日干起（`lunar-rs` 的第八字流派 2）。
    #[serde(default)]
    pub midnight_hour_from_next_day: bool,
    /// 出生地经度（东经为正）；设置后启用真太阳时校正。
    #[serde(default)]
    pub longitude: Option<f64>,
    /// 旺衰算法流派：默认简单粗评，可切加权粗评。
    #[serde(default)]
    pub strength_method: StrengthMethod,
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            day_boundary: DayBoundary::ZiChu,
            midnight_hour_from_next_day: false,
            longitude: None,
            strength_method: StrengthMethod::Simple,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChartInput {
    pub datetime: String,
    pub gender: Option<Gender>,
    pub day_boundary: DayBoundary,
    #[serde(default)]
    pub midnight_hour_from_next_day: bool,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub strength_method: StrengthMethod,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayMasterInfo {
    pub stem: String,
    pub element: String,
    pub yin_yang: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HiddenStemInfo {
    pub stem: String,
    pub element: String,
    pub ten_god: String,
    pub weight: u8,
    pub role: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PillarInfo {
    pub label: String,
    pub gan_zhi: String,
    pub stem: String,
    pub branch: String,
    pub stem_element: String,
    pub branch_element: String,
    /// 天干十神；日柱天干固定为“日主”。
    pub ten_god: String,
    pub hidden_stems: Vec<HiddenStemInfo>,
    pub nayin: String,
    /// 日主在该地支的十二长生状态。
    pub life_stage: String,
    /// 该柱自身的旬空（以本柱干支查）。
    pub xun_kong: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pillars {
    pub year: PillarInfo,
    pub month: PillarInfo,
    pub day: PillarInfo,
    pub hour: PillarInfo,
}

impl Pillars {
    pub fn list(&self) -> [&PillarInfo; 4] {
        [&self.year, &self.month, &self.day, &self.hour]
    }

    pub fn gan_zhi(&self) -> [GanZhi; 4] {
        self.list().map(|p| {
            GanZhi::from_name(&p.gan_zhi).expect("PillarInfo always stores a valid ganzhi")
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WuxingSummary {
    /// 五行力量：天干各 1 分，地支藏干按权重合计 1 分，总计 8 分。
    pub scores: BTreeMap<String, f64>,
    /// 五行出现次数：4 天干 + 所有藏干逐个计数。
    pub counts: BTreeMap<String, u32>,
    pub missing: Vec<String>,
    pub dominant: String,
    pub weakest: String,
    pub season: String,
    pub note: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 五行分数依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayMasterStrength {
    /// 粗略评分：得令 +2，每支有根 +0.5，天干印比帮扶 +0.5。
    pub score: f64,
    pub de_ling: bool,
    pub roots: u32,
    pub supports: u32,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub de_di: f64,
    #[serde(default)]
    pub de_shi: f64,
    #[serde(default)]
    pub breakdown: Vec<String>,
    /// 偏旺 / 中和 / 偏弱（仅供初筛，不等同于格局用神）。
    pub label: String,
    pub note: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 旺衰评分依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayunStep {
    pub gan_zhi: String,
    pub stem_ten_god: String,
    pub hidden_ten_gods: Vec<String>,
    pub nayin: String,
    pub start_age: u32,
    pub end_age: u32,
    pub start_year: i32,
    pub end_year: i32,
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub end_date: String,
    /// 白话说明（该阶段的外部主旋律）。
    #[serde(default)]
    pub plain: String,
    /// 该步大运的干支与日期依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DayunInfo {
    pub direction: String,
    pub start_age_years: u32,
    pub start_age_months: u32,
    pub start_age_days: u32,
    pub start_year: i32,
    #[serde(default)]
    pub start_date: String,
    pub basis: String,
    pub steps: Vec<DayunStep>,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 大运起运与排法依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SolarTermPoint {
    pub name: String,
    pub datetime: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SolarTermsAround {
    pub prev_jie: SolarTermPoint,
    pub next_jie: SolarTermPoint,
    pub lichun: SolarTermPoint,
    /// 当前使用的时制：“北京时间”或“真太阳时”。
    #[serde(default)]
    pub time_basis: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrueSolarInfo {
    pub enabled: bool,
    pub longitude: Option<f64>,
    /// 总偏移（分钟）= 经度差 + 均时差。
    pub offset_minutes: f64,
    pub equation_of_time_minutes: f64,
    /// 校正后的真太阳时读数；未启用时等于输入北京时间。
    pub corrected_datetime: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chart {
    #[serde(default = "default_chart_schema_version")]
    pub schema_version: u32,
    pub input: ChartInput,
    pub lunar_date: String,
    pub pillars: Pillars,
    pub day_master: DayMasterInfo,
    pub wuxing: WuxingSummary,
    pub strength: DayMasterStrength,
    pub pattern: PatternInfo,
    /// 七杀格制化分析（仅七杀格输出，旧记录无此字段时为 None）。
    #[serde(default)]
    pub qisha: Option<QishaAnalysis>,
    /// 其他格局的成破提示（旧记录无此字段时为 None）。
    #[serde(default)]
    pub pattern_analysis: Option<PatternAnalysis>,
    pub yongshen: YongshenInfo,
    pub relations: Vec<Relation>,
    pub shensha: Vec<ShenShaHit>,
    pub dayun: Option<DayunInfo>,
    pub solar_terms: SolarTermsAround,
    pub true_solar: TrueSolarInfo,
}

// ---------------------------------------------------------------------------
// 日期解析
// ---------------------------------------------------------------------------

pub fn parse_datetime(input: &str) -> Result<NaiveDateTime> {
    let s = input.trim();
    let formats = [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
    ];
    for fmt in formats {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(dt);
        }
    }
    // 只给日期时按 00:00 处理
    for fmt in ["%Y-%m-%d", "%Y/%m/%d"] {
        if let Ok(date) = chrono::NaiveDate::parse_from_str(s, fmt) {
            return Ok(date.and_hms_opt(0, 0, 0).expect("valid midnight"));
        }
    }
    bail!("无法解析日期时间：{input:?}，支持形如 2000-01-01 00:00 或 2000-01-01T00:00:00")
}

// ---------------------------------------------------------------------------
// 四柱计算
// ---------------------------------------------------------------------------

/// 儒略日数（公历日期当天正午对应的整数 JDN）。
pub fn julian_day_number(year: i32, month: u32, day: u32) -> i64 {
    let m = month as i64;
    let d = day as i64;
    let y = year as i64;
    let a = (14 - m) / 12;
    let yy = y + 4800 - a;
    let mm = m + 12 * a - 3;
    d + (153 * mm + 2) / 5 + 365 * yy + yy / 4 - yy / 100 + yy / 400 - 32045
}

fn build_pillar(label: &str, gz: GanZhi, day_stem: Stem, is_day: bool) -> PillarInfo {
    let hidden = hidden_stems(gz.branch)
        .iter()
        .map(|h| HiddenStemInfo {
            stem: h.stem.name().to_string(),
            element: h.stem.wuxing().name().to_string(),
            ten_god: ten_god(day_stem, h.stem).name().to_string(),
            weight: h.weight,
            role: h.role.to_string(),
        })
        .collect();
    PillarInfo {
        label: label.to_string(),
        gan_zhi: gz.name(),
        stem: gz.stem.name().to_string(),
        branch: gz.branch.name().to_string(),
        stem_element: gz.stem.wuxing().name().to_string(),
        branch_element: gz.branch.wuxing().name().to_string(),
        ten_god: if is_day {
            "日主".to_string()
        } else {
            ten_god(day_stem, gz.stem).name().to_string()
        },
        hidden_stems: hidden,
        nayin: gz.nayin().to_string(),
        life_stage: life_stage(day_stem, gz.branch).to_string(),
        xun_kong: gz.xun_kong().iter().map(|b| b.name().to_string()).collect(),
    }
}

pub fn calc_year_pillar(dt: NaiveDateTime) -> Result<GanZhi> {
    calc_year_pillar_at(dt, None)
}

/// `dt` 与节气时刻处于同一时制（`longitude = Some` 时为真太阳时）。
pub fn calc_year_pillar_at(dt: NaiveDateTime, longitude: Option<f64>) -> Result<GanZhi> {
    let lichun = solar_terms::li_chun_for(dt.year(), longitude)?;
    let gz_year = if dt < lichun {
        dt.year() - 1
    } else {
        dt.year()
    };
    let index = (gz_year - 1984).rem_euclid(60) as usize;
    Ok(GanZhi::from_index(index))
}

pub fn calc_month_pillar(dt: NaiveDateTime, year_stem: Stem) -> Result<GanZhi> {
    calc_month_pillar_at(dt, year_stem, None)
}

/// `dt` 与节气时刻处于同一时制（`longitude = Some` 时为真太阳时）。
pub fn calc_month_pillar_at(
    dt: NaiveDateTime,
    year_stem: Stem,
    longitude: Option<f64>,
) -> Result<GanZhi> {
    let prev = solar_terms::prev_jie_for(dt, longitude)?;
    let branch_index = solar_terms::jie_month_branch(prev.name)
        .ok_or_else(|| anyhow::anyhow!("未知节令：{}", prev.name))?;
    let month_branch = Branch(branch_index);
    // 五虎遁：甲己之年丙作首，乙庚之岁戊为头，丙辛必定寻庚起，丁壬壬位顺行流，戊癸甲寅。
    let first_stem = ((year_stem.0 as usize % 5) * 2 + 2) % 10;
    let offset = ((branch_index as usize) + 12 - 2) % 12; // 寅月为 0
    let month_stem = Stem(((first_stem + offset) % 10) as u8);
    Ok(GanZhi::new(month_stem, month_branch).expect("month stem/branch parity is always valid"))
}

pub fn calc_day_pillar(dt: NaiveDateTime, boundary: DayBoundary) -> GanZhi {
    let mut date = dt.date();
    if boundary == DayBoundary::ZiChu && dt.hour() == 23 {
        date = date.succ_opt().expect("date has a successor");
    }
    let jdn = julian_day_number(date.year(), date.month(), date.day());
    let index = (jdn + 49).rem_euclid(60) as usize;
    GanZhi::from_index(index)
}

pub fn calc_hour_pillar(dt: NaiveDateTime, day_stem: Stem) -> GanZhi {
    let branch_index = dt.hour().div_ceil(2) % 12; // 23-1 子，1-3 丑，…
    // 五鼠遁：甲己还加甲，乙庚丙作初，丙辛从戊起，丁壬庚子居，戊癸壬子。
    let first_stem = (day_stem.0 as usize % 5) * 2;
    let stem_index = (first_stem + branch_index as usize) % 10;
    GanZhi::new(Stem(stem_index as u8), Branch(branch_index as u8))
        .expect("hour stem/branch parity is always valid")
}

// ---------------------------------------------------------------------------
// 排盘入口
// ---------------------------------------------------------------------------

pub fn compute_chart(
    dt: NaiveDateTime,
    gender: Option<Gender>,
    opts: &ChartOptions,
) -> Result<Chart> {
    if let Some(longitude) = opts.longitude {
        true_solar::validate_longitude(longitude)?;
    }
    if !(1..=9999).contains(&dt.year()) {
        bail!(
            "仅支持公元 1–9999 年之间的日期时间，当前为 {} 年",
            dt.year()
        );
    }

    // 真太阳时：把出生时钟换算到当地真太阳时；节气时刻同步换算到同一时制。
    let effective_dt = true_solar::to_true_solar_option(dt, opts.longitude);
    let true_solar_info = build_true_solar_info(dt, opts, effective_dt);

    let year_gz = calc_year_pillar_at(effective_dt, opts.longitude)?;
    let month_gz = calc_month_pillar_at(effective_dt, year_gz.stem, opts.longitude)?;
    let day_gz = calc_day_pillar(effective_dt, opts.day_boundary);
    let hour_gz = calc_hour_pillar_for_chart(effective_dt, day_gz, opts);
    let gzs = [year_gz, month_gz, day_gz, hour_gz];
    let day_stem = day_gz.stem;

    let pillars = Pillars {
        year: build_pillar("年柱", year_gz, day_stem, false),
        month: build_pillar("月柱", month_gz, day_stem, false),
        day: build_pillar("日柱", day_gz, day_stem, true),
        hour: build_pillar("时柱", hour_gz, day_stem, false),
    };

    let lunar_date = build_lunar_date(effective_dt, opts);
    let solar_terms_around = build_solar_terms_around(effective_dt, opts)?;
    let dayun = match gender {
        Some(g) => Some(compute_dayun(
            effective_dt,
            year_gz,
            month_gz,
            day_stem,
            g,
            opts.longitude,
        )?),
        None => None,
    };

    let wuxing = compute_wuxing(&gzs);
    let strength = compute_strength(&gzs, opts.strength_method);
    let pattern = geju::determine_pattern(&gzs);
    let qisha = qisha::analyze(&gzs, &strength.label, &pattern);
    let pattern_analysis = pattern_analysis::analyze(&gzs, &pattern, &strength.label);
    let yongshen = geju::compute_yongshen(day_stem, &strength.label, &wuxing.season);

    Ok(Chart {
        schema_version: CHART_SCHEMA_VERSION,
        input: ChartInput {
            datetime: format_input_datetime(dt),
            gender,
            day_boundary: opts.day_boundary,
            midnight_hour_from_next_day: opts.midnight_hour_from_next_day,
            longitude: opts.longitude,
            strength_method: opts.strength_method,
        },
        lunar_date,
        pillars,
        day_master: DayMasterInfo {
            stem: day_stem.name().to_string(),
            element: day_stem.wuxing().name().to_string(),
            yin_yang: day_stem.yin_yang().name().to_string(),
        },
        wuxing,
        strength,
        pattern,
        qisha,
        pattern_analysis,
        yongshen,
        relations: relations::analyze(&gzs),
        shensha: shensha::compute(&gzs),
        dayun,
        solar_terms: solar_terms_around,
        true_solar: true_solar_info,
    })
}

fn build_true_solar_info(
    dt: NaiveDateTime,
    opts: &ChartOptions,
    effective_dt: NaiveDateTime,
) -> TrueSolarInfo {
    let (offset_minutes, equation_of_time_minutes) = match opts.longitude {
        Some(longitude) => (
            true_solar::offset_minutes(dt, longitude),
            true_solar::equation_of_time_minutes(dt),
        ),
        None => (0.0, 0.0),
    };
    TrueSolarInfo {
        enabled: opts.longitude.is_some(),
        longitude: opts.longitude,
        offset_minutes,
        equation_of_time_minutes,
        corrected_datetime: effective_dt.format("%Y-%m-%d %H:%M:%S").to_string(),
    }
}

fn calc_hour_pillar_for_chart(
    effective_dt: NaiveDateTime,
    day_gz: GanZhi,
    opts: &ChartOptions,
) -> GanZhi {
    let hour_day_stem = if effective_dt.hour() == 23
        && opts.day_boundary == DayBoundary::Midnight
        && opts.midnight_hour_from_next_day
    {
        let next_day = effective_dt
            .date()
            .succ_opt()
            .expect("date has a successor");
        let next_noon = next_day.and_hms_opt(12, 0, 0).expect("valid noon");
        calc_day_pillar(next_noon, opts.day_boundary).stem
    } else {
        day_gz.stem
    };
    calc_hour_pillar(effective_dt, hour_day_stem)
}

fn build_lunar_date(effective_dt: NaiveDateTime, opts: &ChartOptions) -> String {
    // 农历日期跟随日柱换日规则，避免 23 点后（尤其真太阳时跨日时）出现日柱与农历日期不一致。
    let lunar_base_dt = if opts.day_boundary == DayBoundary::ZiChu && effective_dt.hour() == 23 {
        let next_day = effective_dt
            .date()
            .succ_opt()
            .expect("date has a successor");
        next_day.and_hms_opt(12, 0, 0).expect("valid noon")
    } else {
        effective_dt
    };
    solar_terms::ndt_to_solar(lunar_base_dt)
        .map(|solar| solar.lunar().to_string())
        .unwrap_or_default()
}

fn build_solar_terms_around(
    effective_dt: NaiveDateTime,
    opts: &ChartOptions,
) -> Result<SolarTermsAround> {
    let prev_jie = solar_terms::prev_jie_for(effective_dt, opts.longitude)?;
    let next_jie = solar_terms::next_jie_for(effective_dt, opts.longitude)?;
    let lichun = solar_terms::li_chun_for(effective_dt.year(), opts.longitude)?;
    let time_basis = if opts.longitude.is_some() {
        "真太阳时"
    } else {
        "北京时间"
    };
    Ok(SolarTermsAround {
        prev_jie: SolarTermPoint {
            name: prev_jie.name.to_string(),
            datetime: prev_jie.datetime.format("%Y-%m-%d %H:%M:%S").to_string(),
        },
        next_jie: SolarTermPoint {
            name: next_jie.name.to_string(),
            datetime: next_jie.datetime.format("%Y-%m-%d %H:%M:%S").to_string(),
        },
        lichun: SolarTermPoint {
            name: "立春".to_string(),
            datetime: lichun.format("%Y-%m-%d %H:%M:%S").to_string(),
        },
        time_basis: time_basis.to_string(),
    })
}

fn format_input_datetime(dt: NaiveDateTime) -> String {
    if dt.second() == 0 {
        dt.format("%Y-%m-%d %H:%M").to_string()
    } else {
        dt.format("%Y-%m-%d %H:%M:%S").to_string()
    }
}

pub fn compute_chart_from_str(
    datetime: &str,
    gender: Option<Gender>,
    opts: &ChartOptions,
) -> Result<Chart> {
    let dt = parse_datetime(datetime)?;
    compute_chart(dt, gender, opts)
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

    fn pillars(chart: &Chart) -> [String; 4] {
        let p = &chart.pillars;
        [
            p.year.gan_zhi.clone(),
            p.month.gan_zhi.clone(),
            p.day.gan_zhi.clone(),
            p.hour.gan_zhi.clone(),
        ]
    }

    #[test]
    fn known_chart_2000_01_01() {
        let chart = compute_chart(dt(2000, 1, 1, 0, 0), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&chart), ["己卯", "丙子", "戊午", "壬子"]);
        assert_eq!(chart.pattern.name, "正财格");
        assert_eq!(chart.yongshen.favorable_elements, ["火", "土"]);
        assert_eq!(chart.yongshen.unfavorable_elements, ["金", "水", "木"]);
        assert_eq!(chart.yongshen.primary_element.as_deref(), Some("火"));
        assert_eq!(chart.yongshen.tiaohou_element.as_deref(), Some("火"));
    }

    #[test]
    fn known_chart_1949_10_01() {
        let chart = compute_chart(dt(1949, 10, 1, 12, 30), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&chart), ["己丑", "癸酉", "甲子", "庚午"]);
    }

    #[test]
    fn known_chart_2024_02_10() {
        let chart = compute_chart(dt(2024, 2, 10, 12, 0), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&chart), ["甲辰", "丙寅", "甲辰", "庚午"]);
        assert_eq!(chart.pattern.name, "建禄格");
    }

    #[test]
    fn lichun_boundary_2024() {
        let before = compute_chart(dt(2024, 2, 4, 16, 0), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&before)[..2], ["癸卯", "乙丑"]);
        let after = compute_chart(dt(2024, 2, 4, 17, 0), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&after)[..2], ["甲辰", "丙寅"]);
    }

    #[test]
    fn late_zi_hour_day_boundary() {
        // 2000-01-01 23:30：子初换日为 1 月 2 日（己未日），时柱甲子
        let zichu = compute_chart(dt(2000, 1, 1, 23, 30), None, &ChartOptions::default()).unwrap();
        assert_eq!(pillars(&zichu)[2..], ["己未", "甲子"]);
        // 0 点换日：仍为 2000-01-01 戊午日，晚子时壬子
        let midnight = compute_chart(
            dt(2000, 1, 1, 23, 30),
            None,
            &ChartOptions {
                day_boundary: DayBoundary::Midnight,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(pillars(&midnight)[2..], ["戊午", "壬子"]);
        // 另一种晚子时流派：日柱仍为当天，但时干按次日日干起
        let midnight_next_stem = compute_chart(
            dt(2000, 1, 1, 23, 30),
            None,
            &ChartOptions {
                day_boundary: DayBoundary::Midnight,
                midnight_hour_from_next_day: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(pillars(&midnight_next_stem)[2..], ["戊午", "甲子"]);
    }

    #[test]
    fn true_solar_changes_hour_branch_in_urumqi() {
        // 2024-02-10 12:00 北京时间：午时；乌鲁木齐 87.6°E 真太阳时约 09:36 → 巳时
        let base = dt(2024, 2, 10, 12, 0);
        let beijing = compute_chart(base, None, &ChartOptions::default()).unwrap();
        assert_eq!(beijing.pillars.hour.branch, "午");
        assert!(!beijing.true_solar.enabled);

        let opts = ChartOptions {
            longitude: Some(87.6),
            ..Default::default()
        };
        let local = compute_chart(base, None, &opts).unwrap();
        assert_eq!(local.pillars.hour.branch, "巳");
        assert_eq!(local.pillars.day.gan_zhi, beijing.pillars.day.gan_zhi);
        assert_eq!(local.pillars.year.gan_zhi, beijing.pillars.year.gan_zhi);
        assert_eq!(local.pillars.month.gan_zhi, beijing.pillars.month.gan_zhi);
        assert!(local.true_solar.enabled);
        assert_eq!(local.solar_terms.time_basis, "真太阳时");
    }

    #[test]
    fn true_solar_preserves_lichun_ordering() {
        // 真太阳时只是同一绝对时刻的钟表换算，节气是绝对时刻，
        // 因此立春边界附近的年月柱判断应与北京时间一致。
        let opts = ChartOptions {
            longitude: Some(100.0),
            ..Default::default()
        };
        let before = dt(2024, 2, 4, 16, 0);
        let beijing_before = compute_chart(before, None, &ChartOptions::default()).unwrap();
        let local_before = compute_chart(before, None, &opts).unwrap();
        assert_eq!(beijing_before.pillars.year.gan_zhi, "癸卯");
        assert_eq!(beijing_before.pillars.month.gan_zhi, "乙丑");
        assert_eq!(local_before.pillars.year.gan_zhi, "癸卯");
        assert_eq!(local_before.pillars.month.gan_zhi, "乙丑");

        let after = dt(2024, 2, 4, 17, 0);
        let beijing_after = compute_chart(after, None, &ChartOptions::default()).unwrap();
        let local_after = compute_chart(after, None, &opts).unwrap();
        assert_eq!(beijing_after.pillars.year.gan_zhi, "甲辰");
        assert_eq!(beijing_after.pillars.month.gan_zhi, "丙寅");
        assert_eq!(local_after.pillars.year.gan_zhi, "甲辰");
        assert_eq!(local_after.pillars.month.gan_zhi, "丙寅");
    }

    #[test]
    fn true_solar_rejects_invalid_longitude() {
        let opts = ChartOptions {
            longitude: Some(999.0),
            ..Default::default()
        };
        assert!(compute_chart(dt(2024, 1, 1, 12, 0), None, &opts).is_err());
    }

    #[test]
    fn dayun_direction_and_start() {
        // 2000-01-01 00:00 己卯年（阴年），男命逆行，从出生逆推到大雪 1999-12-07 21:47:27
        let chart = compute_chart(
            dt(2000, 1, 1, 0, 0),
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let dayun = chart.dayun.unwrap();
        assert_eq!(dayun.direction, "逆行");
        // 24 天 2 小时 12 分 33 秒 ≈ 8 年 0 个月 11 天，出生加 8 年 0 个月 11 天 → 2008-01-12
        assert_eq!(dayun.start_age_years, 8);
        assert_eq!(dayun.start_age_months, 0);
        assert_eq!(dayun.start_age_days, 11);
        assert_eq!(dayun.start_year, 2008);
        assert_eq!(dayun.start_date, "2008-01-12");
        assert_eq!(dayun.steps[0].start_year, 2008);
        assert_eq!(dayun.steps[0].end_year, 2018);
        assert_eq!(dayun.steps[0].start_date, "2008-01-12");
        assert_eq!(dayun.steps[0].end_date, "2018-01-12");
        // 月柱丙子逆行：第一步乙亥
        assert_eq!(dayun.steps[0].gan_zhi, "乙亥");
        assert_eq!(dayun.steps[1].gan_zhi, "甲戌");
    }

    #[test]
    fn dayun_start_year_counts_months_and_days() {
        // 1999-11-25 10:00 男：起运约 5 岁 8 个月 25 天，交运年份应为 2005
        let first = compute_chart(
            dt(1999, 11, 25, 10, 0),
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap()
        .dayun
        .unwrap();
        assert_eq!(first.start_age_years, 5);
        assert_eq!(first.start_year, 2005);
        assert_eq!(first.steps[0].start_year, 2005);

        // 2000-12-20 10:00 男：起运约 5 岁 4 个月 24 天，交运年份应为 2006
        let second = compute_chart(
            dt(2000, 12, 20, 10, 0),
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap()
        .dayun
        .unwrap();
        assert_eq!(second.start_age_years, 5);
        assert_eq!(second.start_year, 2006);
    }

    #[test]
    fn strength_method_switch_changes_result() {
        let base = dt(1980, 5, 16, 12, 0);
        let simple = compute_chart(base, None, &ChartOptions::default()).unwrap();
        let weighted = compute_chart(
            base,
            None,
            &ChartOptions {
                strength_method: StrengthMethod::Weighted,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(simple.strength.method, "简单粗评");
        assert_eq!(simple.strength.label, "偏旺");
        assert_eq!(weighted.strength.method, "加权粗评");
        assert_eq!(weighted.strength.label, "中和");
        assert_ne!(simple.strength.score, weighted.strength.score);
        assert!(!weighted.strength.breakdown.is_empty());
    }

    #[test]
    fn old_chart_json_without_new_fields_deserializes() {
        let chart = compute_chart(dt(2000, 1, 1, 0, 0), None, &ChartOptions::default()).unwrap();
        let mut value = serde_json::to_value(&chart).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("schema_version");
        object.remove("qisha");
        object.remove("pattern_analysis");
        if let Some(input) = object.get_mut("input").and_then(|v| v.as_object_mut()) {
            input.remove("strength_method");
        }
        if let Some(strength) = object.get_mut("strength").and_then(|v| v.as_object_mut()) {
            strength.remove("method");
            strength.remove("de_di");
            strength.remove("de_shi");
            strength.remove("breakdown");
        }
        let decoded: Chart = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.schema_version, 1);
        assert!(decoded.qisha.is_none());
        assert!(decoded.pattern_analysis.is_none());
        assert_eq!(decoded.input.strength_method, StrengthMethod::Simple);
    }

    #[test]
    fn rejects_invalid_years_instead_of_panicking() {
        // lunar-rs 在部分古老年份会返回无效节气日期，应返回 Err 而不是 panic。
        assert!(compute_chart(dt(1000, 1, 1, 0, 0), None, &ChartOptions::default()).is_err());
        assert!(compute_chart(dt(0, 1, 1, 0, 0), None, &ChartOptions::default()).is_err());
    }

    #[test]
    fn preserves_input_seconds() {
        let with_seconds = NaiveDate::from_ymd_opt(2000, 1, 1)
            .unwrap()
            .and_hms_opt(0, 0, 30)
            .unwrap();
        let chart = compute_chart(with_seconds, None, &ChartOptions::default()).unwrap();
        assert_eq!(chart.input.datetime, "2000-01-01 00:00:30");
        let no_seconds =
            compute_chart(dt(2000, 1, 1, 0, 0), None, &ChartOptions::default()).unwrap();
        assert_eq!(no_seconds.input.datetime, "2000-01-01 00:00");
    }
}
