//! 五行统计与日主旺衰粗评（简单 / 加权两档）。

use std::collections::BTreeMap;

use crate::bazi::{DayMasterStrength, StrengthMethod, WuxingSummary};
use crate::ganzhi::*;

pub(crate) fn compute_wuxing(gzs: &[GanZhi; 4]) -> WuxingSummary {
    let mut scores: BTreeMap<String, f64> = BTreeMap::new();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for wx in WuXing::ALL {
        scores.insert(wx.name().to_string(), 0.0);
        counts.insert(wx.name().to_string(), 0);
    }
    for gz in gzs {
        *scores
            .entry(gz.stem.wuxing().name().to_string())
            .or_default() += 1.0;
        *counts
            .entry(gz.stem.wuxing().name().to_string())
            .or_default() += 1;
        for h in hidden_stems(gz.branch) {
            *scores
                .entry(h.stem.wuxing().name().to_string())
                .or_default() += h.weight as f64 / 100.0;
            *counts
                .entry(h.stem.wuxing().name().to_string())
                .or_default() += 1;
        }
    }

    let missing: Vec<String> = WuXing::ALL
        .iter()
        .filter(|wx| counts.get(wx.name()).copied().unwrap_or(0) == 0)
        .map(|wx| wx.name().to_string())
        .collect();

    let dominant = WuXing::ALL
        .iter()
        .max_by(|a, b| {
            scores
                .get(a.name())
                .copied()
                .unwrap_or(0.0)
                .total_cmp(&scores.get(b.name()).copied().unwrap_or(0.0))
        })
        .map(|w| w.name().to_string())
        .unwrap_or_default();

    let weakest = WuXing::ALL
        .iter()
        .min_by(|a, b| {
            scores
                .get(a.name())
                .copied()
                .unwrap_or(0.0)
                .total_cmp(&scores.get(b.name()).copied().unwrap_or(0.0))
        })
        .map(|w| w.name().to_string())
        .unwrap_or_default();

    let season = match gzs[1].branch.0 {
        2..=4 => "春",
        5..=7 => "夏",
        8..=10 => "秋",
        _ => "冬",
    }
    .to_string();

    let evidence: Vec<String> = WuXing::ALL
        .iter()
        .map(|wx| {
            format!(
                "{}：力量 {:.2}，出现 {} 次",
                wx.name(),
                scores.get(wx.name()).copied().unwrap_or(0.0),
                counts.get(wx.name()).copied().unwrap_or(0)
            )
        })
        .collect();
    let plain = format!(
        "五行力量上{}偏旺、{}偏弱，生于{}季；看五行更重流通与日主喜忌，不必简单“缺什么补什么”。",
        dominant, weakest, season
    );
    WuxingSummary {
        scores,
        counts,
        missing,
        dominant,
        weakest,
        season,
        note: "天干各计1分；地支藏干按本气/中气/余气权重合计1分；总计8分".to_string(),
        plain,
        evidence,
    }
}

struct StrengthBase {
    de_ling: bool,
    roots: u32,
    supports: u32,
    root_weight: f64,
}

fn branch_support_factor(gzs: &[GanZhi; 4], index: usize) -> f64 {
    let branch = gzs[index].branch;
    let mut factor = 1.0;
    for (other_index, other) in gzs.iter().enumerate() {
        if other_index == index {
            continue;
        }
        if branch_liu_chong(branch, other.branch) {
            factor *= 0.7;
        } else if branch_liu_he(branch, other.branch) {
            factor *= 0.85;
        }
    }
    factor
}

fn strength_base(gzs: &[GanZhi; 4]) -> StrengthBase {
    let day_wx = gzs[2].stem.wuxing();
    let month_wx = gzs[1].branch.wuxing();
    let de_ling = month_wx == day_wx || month_wx.generates(day_wx);
    let roots = gzs
        .iter()
        .filter(|gz| {
            hidden_stems(gz.branch)
                .iter()
                .any(|h| h.stem.wuxing() == day_wx)
        })
        .count() as u32;
    let supports = gzs
        .iter()
        .enumerate()
        .filter(|(i, gz)| {
            *i != 2 && {
                let wx = gz.stem.wuxing();
                wx == day_wx || wx.generates(day_wx)
            }
        })
        .count() as u32;
    let root_weight = gzs
        .iter()
        .enumerate()
        .flat_map(|(index, gz)| {
            let factor = branch_support_factor(gzs, index);
            hidden_stems(gz.branch)
                .iter()
                .filter(move |hidden| hidden.stem.wuxing() == day_wx)
                .map(move |hidden| hidden.weight as f64 / 100.0 * factor)
        })
        .sum();
    StrengthBase {
        de_ling,
        roots,
        supports,
        root_weight,
    }
}

fn simple_strength(base: &StrengthBase) -> DayMasterStrength {
    let de_di = base.roots as f64 * 0.5;
    let de_shi = base.supports as f64 * 0.5;
    let score = if base.de_ling { 2.0 } else { 0.0 } + de_di + de_shi;
    let label = if score >= 4.0 {
        "偏旺"
    } else if score <= 2.0 {
        "偏弱"
    } else {
        "中和"
    };
    DayMasterStrength {
        score,
        de_ling: base.de_ling,
        roots: base.roots,
        supports: base.supports,
        method: StrengthMethod::Simple.name().to_string(),
        de_di,
        de_shi,
        breakdown: vec![
            format!(
                "得令：{}（{}）",
                if base.de_ling { "是" } else { "否" },
                if base.de_ling { 2.0 } else { 0.0 }
            ),
            format!("得地/有根：{} 支（+{de_di:.2}）", base.roots),
            format!("得势/帮扶：{} 干（+{de_shi:.2}）", base.supports),
        ],
        label: label.to_string(),
        note: "粗略参考：月令得令+2，每支有根+0.5，天干印比帮扶+0.5；未定格局用神，仅供初筛"
            .to_string(),
        plain: strength_plain(label).to_string(),
        evidence: Vec::new(),
    }
}

fn weighted_strength(base: &StrengthBase) -> DayMasterStrength {
    let de_di = base.root_weight;
    let de_shi = base.supports as f64 * 0.5;
    let score = if base.de_ling { 1.5 } else { 0.0 } + de_di + de_shi;
    let label = if score >= 3.0 {
        "偏旺"
    } else if score <= 1.5 {
        "偏弱"
    } else {
        "中和"
    };
    DayMasterStrength {
        score,
        de_ling: base.de_ling,
        roots: base.roots,
        supports: base.supports,
        method: StrengthMethod::Weighted.name().to_string(),
        de_di,
        de_shi,
        breakdown: vec![
            format!(
                "得令：{}（{}）",
                if base.de_ling { "是" } else { "否" },
                if base.de_ling { 1.5 } else { 0.0 }
            ),
            format!("得地/藏干权重：{de_di:.2}"),
            format!("得势/帮扶：{} 干（+{de_shi:.2}）", base.supports),
        ],
        label: label.to_string(),
        note: "加权粗评：月令得令+1.5，地支藏干按同五行权重合计，六冲支×0.7、六合支×0.85，天干印比每处+0.5；仅作初筛"
            .to_string(),
        plain: strength_plain(label).to_string(),
        evidence: Vec::new(),
    }
}

fn strength_plain(label: &str) -> &'static str {
    match label {
        "偏旺" => {
            "日主能量偏旺，适合把精力输出到作品、目标或责任上，通过表达和行动释放，避免只靠硬扛。"
        }
        "偏弱" => {
            "日主能量偏弱，容易感到消耗，适合借助学习、贵人和团队合作先稳住根基，不宜同时扛太多压力。"
        }
        _ => "日主能量接近中和，五行相对平衡，行运和选择上更灵活，可顺势调整而无需强行补泻。",
    }
}

fn attach_evidence(strength: &mut DayMasterStrength) {
    let mut evidence = strength.breakdown.clone();
    evidence.push(strength.note.clone());
    strength.evidence = evidence;
}

pub(crate) fn compute_strength(gzs: &[GanZhi; 4], method: StrengthMethod) -> DayMasterStrength {
    let base = strength_base(gzs);
    let mut strength = match method {
        StrengthMethod::Simple => simple_strength(&base),
        StrengthMethod::Weighted => weighted_strength(&base),
    };
    attach_evidence(&mut strength);
    strength
}
