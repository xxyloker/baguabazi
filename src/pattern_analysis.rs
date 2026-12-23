//! 通用格局成破提示（启发式参考）。
//!
//! 七杀格由 `qisha` 单独做制化分析；本模块覆盖其余常见格局，
//! 只输出“有利提示 / 风险提示”，不判成格、破格的绝对结论。

use serde::{Deserialize, Serialize};

use crate::ganzhi::*;
use crate::geju::PatternInfo;

const PILLAR_NAMES: [&str; 4] = ["年", "月", "日", "时"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternAnalysis {
    pub pattern: String,
    pub supports: Vec<PatternItem>,
    pub risks: Vec<PatternItem>,
    pub summary: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternItem {
    pub label: String,
    pub evidence: Vec<String>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Hits {
    visible: Vec<String>,
    hidden: Vec<String>,
}

impl Hits {
    fn any(&self) -> bool {
        !self.visible.is_empty() || !self.hidden.is_empty()
    }

    fn evidence(&self) -> Vec<String> {
        let mut out = self.visible.clone();
        out.extend(self.hidden.clone());
        out
    }
}

fn hits<F>(gzs: &[GanZhi; 4], day_stem: Stem, predicate: F) -> Hits
where
    F: Fn(TenGod) -> bool,
{
    let mut result = Hits::default();
    for (index, gz) in gzs.iter().enumerate() {
        if index != 2 && predicate(ten_god(day_stem, gz.stem)) {
            result.visible.push(format!(
                "{}干{}({})",
                PILLAR_NAMES[index],
                gz.stem,
                ten_god(day_stem, gz.stem).name()
            ));
        }
        for hidden in hidden_stems(gz.branch) {
            if predicate(ten_god(day_stem, hidden.stem)) {
                result.hidden.push(format!(
                    "{}支{}{}藏{}({})",
                    PILLAR_NAMES[index],
                    gz.branch,
                    hidden.role,
                    hidden.stem,
                    ten_god(day_stem, hidden.stem).name()
                ));
            }
        }
    }
    result
}

fn item(label: &str, hits: &Hits) -> PatternItem {
    PatternItem {
        label: label.to_string(),
        evidence: hits.evidence(),
        note: None,
    }
}

fn push_if(out: &mut Vec<PatternItem>, label: &str, hits: &Hits) {
    if hits.any() {
        out.push(item(label, hits));
    }
}

fn note_item(label: &str, note: &str) -> PatternItem {
    PatternItem {
        label: label.to_string(),
        evidence: Vec::new(),
        note: Some(note.to_string()),
    }
}

fn analyze_guan(gzs: &[GanZhi; 4], day_stem: Stem) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let yin = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengYin | TenGod::PianYin)
    });
    let shangguan = hits(gzs, day_stem, |g| g == TenGod::ShangGuan);
    let guan = hits(gzs, day_stem, |g| g == TenGod::ZhengGuan);
    let sha = hits(gzs, day_stem, |g| g == TenGod::QiSha);
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if(&mut supports, "财星生官", &cai);
    push_if(&mut supports, "印星护官", &yin);
    if shangguan.any() && guan.any() {
        let mut combined = shangguan.clone();
        combined.hidden.extend(guan.hidden.clone());
        combined.visible.extend(guan.visible.clone());
        risks.push(item("伤官见官", &combined));
    }
    if sha.any() && guan.any() {
        let mut mixed = sha;
        mixed.hidden.extend(guan.hidden);
        mixed.visible.extend(guan.visible);
        risks.push(item("官杀混杂", &mixed));
    }
    (supports, risks)
}

fn analyze_cai(
    gzs: &[GanZhi; 4],
    day_stem: Stem,
    strength_label: &str,
    partial: bool,
) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let shishang = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
    });
    let bijie = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::BiJian | TenGod::JieCai)
    });
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if(&mut supports, "食伤生财", &shishang);
    if strength_label == "偏旺" {
        supports.push(note_item("身强任财", "日主旺衰粗评偏旺，更能承担财星"));
    }
    if bijie.any() {
        let label = if partial {
            "比劫分财"
        } else {
            "比劫夺财"
        };
        risks.push(item(label, &bijie));
    }
    if strength_label == "偏弱" {
        risks.push(note_item("财多身弱", "日主偏弱，财星过重时容易感到压力"));
    }
    (supports, risks)
}

fn analyze_yin(
    gzs: &[GanZhi; 4],
    day_stem: Stem,
    strength_label: &str,
    partial: bool,
) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let guansha = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengGuan | TenGod::QiSha)
    });
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let shishen = hits(gzs, day_stem, |g| g == TenGod::ShiShen);
    let shishang = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
    });
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    if partial {
        let cai_count = cai.visible.len() + cai.hidden.len();
        if cai_count > 0 {
            supports.push(item("财星制枭", &cai));
        }
        push_if(&mut supports, "食伤泄秀", &shishang);
        if shishen.any() {
            risks.push(item("枭神夺食", &shishen));
        }
    } else {
        push_if(&mut supports, "官杀生印", &guansha);
        push_if(&mut risks, "财星坏印", &cai);
    }
    if strength_label == "偏旺" {
        risks.push(note_item(
            "印重身滞",
            "日主偏旺又见印星，注意思虑过多或行动迟缓",
        ));
    }
    (supports, risks)
}

fn analyze_food(
    gzs: &[GanZhi; 4],
    day_stem: Stem,
    strength_label: &str,
) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let pian_yin = hits(gzs, day_stem, |g| g == TenGod::PianYin);
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if(&mut supports, "食神生财", &cai);
    if strength_label == "偏旺" {
        supports.push(note_item("身旺任食", "日主偏旺，食神泄秀更顺"));
    }
    push_if(&mut risks, "枭神夺食", &pian_yin);
    if strength_label == "偏弱" {
        risks.push(note_item("食重身弱", "日主偏弱，食神泄气时注意精力分配"));
    }
    (supports, risks)
}

fn analyze_shangguan(
    gzs: &[GanZhi; 4],
    day_stem: Stem,
    strength_label: &str,
) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let yin = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengYin | TenGod::PianYin)
    });
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let guan = hits(gzs, day_stem, |g| g == TenGod::ZhengGuan);
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if(&mut supports, "伤官配印", &yin);
    push_if(&mut supports, "伤官生财", &cai);
    push_if(&mut risks, "伤官见官", &guan);
    if strength_label == "偏弱" {
        risks.push(note_item("身弱泄重", "日主偏弱，伤官泄气时注意收敛与休息"));
    }
    (supports, risks)
}

fn analyze_lu_or_ren(
    gzs: &[GanZhi; 4],
    day_stem: Stem,
    ren: bool,
) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let guansha = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengGuan | TenGod::QiSha)
    });
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let shishang = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
    });
    let bijie = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::BiJian | TenGod::JieCai)
    });
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    if ren {
        push_if(&mut supports, "官杀制刃", &guansha);
        if !guansha.any() {
            risks.push(note_item(
                "刃旺无制",
                "未见官杀制刃，注意把冲劲纳入目标和规则",
            ));
        }
    } else {
        push_if(&mut supports, "官杀制劫", &guansha);
        push_if(&mut supports, "食伤泄秀", &shishang);
        if bijie.any() && cai.any() && !guansha.any() {
            risks.push(item("比劫争财", &bijie));
        }
    }
    (supports, risks)
}

pub fn analyze(
    gzs: &[GanZhi; 4],
    pattern: &PatternInfo,
    strength_label: &str,
) -> Option<PatternAnalysis> {
    let day_stem = gzs[2].stem;
    let (supports, risks) = match pattern.name.as_str() {
        "正官格" => analyze_guan(gzs, day_stem),
        "正财格" => analyze_cai(gzs, day_stem, strength_label, false),
        "偏财格" => analyze_cai(gzs, day_stem, strength_label, true),
        "正印格" => analyze_yin(gzs, day_stem, strength_label, false),
        "偏印格" => analyze_yin(gzs, day_stem, strength_label, true),
        "食神格" => analyze_food(gzs, day_stem, strength_label),
        "伤官格" => analyze_shangguan(gzs, day_stem, strength_label),
        "建禄格" => analyze_lu_or_ren(gzs, day_stem, false),
        "羊刃格" => analyze_lu_or_ren(gzs, day_stem, true),
        "月劫格" => {
            let (mut supports, risks) = analyze_lu_or_ren(gzs, day_stem, false);
            let shishang = hits(gzs, day_stem, |g| {
                matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
            });
            if !shishang.any() && supports.is_empty() {
                supports.push(note_item("月劫待财官", "月劫格宜见财官食伤发挥"));
            }
            (supports, risks)
        }
        _ => return None,
    };
    let support_text = if supports.is_empty() {
        "未见明显有利提示".to_string()
    } else {
        supports
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>()
            .join("、")
    };
    let risk_text = if risks.is_empty() {
        "未见明显风险提示".to_string()
    } else {
        risks
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>()
            .join("、")
    };
    let summary = format!(
        "{}参考：有利提示：{}；需要留意：{}。",
        pattern.name, support_text, risk_text
    );
    Some(PatternAnalysis {
        pattern: pattern.name.clone(),
        supports,
        risks,
        summary,
        note: "格局成破提示为启发式候选：取月令本气格局，只看四柱静态，未判合化与行运；仅作初步参考，不下绝对结论。".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gz(name: &str) -> GanZhi {
        GanZhi::from_name(name).unwrap()
    }

    fn pattern(name: &str) -> PatternInfo {
        PatternInfo {
            name: name.to_string(),
            ten_god: String::new(),
            month_branch: String::new(),
            main_hidden_stem: String::new(),
            transparent: false,
            basis: String::new(),
            method: String::new(),
            note: String::new(),
        }
    }

    fn labels(items: &[PatternItem]) -> Vec<&str> {
        items.iter().map(|item| item.label.as_str()).collect()
    }

    #[test]
    fn zhengguan_positive_and_negative() {
        // 甲日：年干辛正官、月干戊偏财、时干壬偏印
        let positive = [gz("辛酉"), gz("戊申"), gz("甲子"), gz("壬申")];
        let analysis = analyze(&positive, &pattern("正官格"), "中和").unwrap();
        let supports = labels(&analysis.supports);
        assert!(supports.contains(&"财星生官"));
        assert!(supports.contains(&"印星护官"));

        // 甲日：年干辛正官、月干丁伤官、时干庚七杀 → 伤官见官、官杀混杂
        let negative = [gz("辛酉"), gz("丁卯"), gz("甲子"), gz("庚午")];
        let analysis = analyze(&negative, &pattern("正官格"), "中和").unwrap();
        let risks = labels(&analysis.risks);
        assert!(risks.contains(&"伤官见官"));
        assert!(risks.contains(&"官杀混杂"));
    }

    #[test]
    fn cai_and_yin_patterns() {
        // 甲日：丙食神、庚七杀、癸正印、己正财
        let gzs = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let cai = analyze(&gzs, &pattern("正财格"), "偏弱").unwrap();
        assert!(labels(&cai.supports).contains(&"食伤生财"));
        assert!(labels(&cai.risks).contains(&"比劫夺财"));
        assert!(labels(&cai.risks).contains(&"财多身弱"));

        let yin = analyze(&gzs, &pattern("正印格"), "偏旺").unwrap();
        assert!(labels(&yin.supports).contains(&"官杀生印"));
        assert!(labels(&yin.risks).contains(&"印重身滞"));
    }

    #[test]
    fn food_shangguan_and_lu_patterns() {
        let gzs = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let food = analyze(&gzs, &pattern("食神格"), "偏弱").unwrap();
        assert!(labels(&food.supports).contains(&"食神生财"));
        assert!(labels(&food.risks).contains(&"食重身弱"));

        let shangguan = analyze(&gzs, &pattern("伤官格"), "偏弱").unwrap();
        assert!(labels(&shangguan.supports).contains(&"伤官配印"));
        assert!(labels(&shangguan.risks).contains(&"身弱泄重"));

        let lu = analyze(&gzs, &pattern("建禄格"), "中和").unwrap();
        assert!(labels(&lu.supports).contains(&"官杀制劫"));
        assert!(labels(&lu.supports).contains(&"食伤泄秀"));
    }

    #[test]
    fn qisha_uses_dedicated_analysis() {
        let gzs = [gz("庚辰"), gz("甲申"), gz("甲辰"), gz("庚午")];
        assert!(analyze(&gzs, &pattern("七杀格"), "偏弱").is_none());
    }
}
