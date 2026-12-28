//! 通用格局成破提示（启发式参考）。
//!
//! 七杀格由 `qisha` 单独做制化分析；本模块覆盖其余常见格局，
//! 输出候选方式（带档位与证据）与风险提示，不判成格、破格的绝对结论。

use serde::{Deserialize, Serialize};

use crate::ganzhi::*;
use crate::geju::PatternInfo;
use crate::ten_god_match::{Matches, hits};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternAnalysis {
    pub pattern: String,
    pub supports: Vec<PatternItem>,
    pub risks: Vec<PatternItem>,
    pub summary: String,
    pub note: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 成破提示的依据汇总。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatternItem {
    pub label: String,
    #[serde(default)]
    pub level: String,
    pub evidence: Vec<String>,
    pub note: Option<String>,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
}

fn label_plain(label: &str) -> &'static str {
    match label {
        "财星生官" => "资源能支持规则与责任，做事更容易得到平台认可。",
        "印星护官" => "学习、资质或贵人能帮你守住位置与名声。",
        "伤官见官" => "想表达突破和必须守规则之间容易拉扯，注意沟通方式。",
        "官杀混杂" => "规则要求与竞争压力同时出现，容易多头应付，需分清主次。",
        "食伤生财" => "技能和表达能转化为实际资源，适合靠作品、专业和服务积累。",
        "身强任财" => "自身底气较足，更能承担资源与责任，适合稳步经营。",
        "比劫分财" => "同辈或伙伴参与资源分配，合作时先把边界和规则说清楚。",
        "比劫夺财" => "同辈竞争容易分散资源，财务与合作要多留凭据。",
        "财多身弱" => "外部资源和任务较多，但自身容易感到压力，先抓重点。",
        "财星制枭" => "资源与实际目标能拉住过度思虑，帮助思路落地。",
        "食伤泄秀" => "技能、表达和作品输出是不错的释放渠道。",
        "枭神夺食" => "过度思虑或额外安排可能挤压表达和休息，注意留白。",
        "官杀生印" => "外部要求和压力能转化为学习、资质与平台支持。",
        "财星坏印" => "现实利益或忙碌可能消耗学习、休息和长期积累，需要平衡。",
        "印重身滞" => "输入和依靠偏多时，容易想得多做得少，注意落到行动。",
        "食神生财" => "稳定技能与作品输出能带来实际资源和回报。",
        "身旺任食" => "自身能量较足，适合通过表达、创作和输出释放。",
        "食重身弱" => "输出和消耗偏多，容易精力不足，注意休息与取舍。",
        "伤官配印" => "创意表达配上学习与规则，更容易把锋芒变成成果。",
        "伤官生财" => "点子、表达和专业技能可以转化为实际资源。",
        "身弱泄重" => "表达和消耗偏重时，先保存精力，再谈突破。",
        "官杀制劫" => "外部规则和责任能约束同辈竞争，帮助形成秩序。",
        "财星发挥" => "资源、目标和务实安排得到发挥，适合聚焦具体事项。",
        "禄旺少制化" => "自身能量较足但缺少约束或输出方向，需要给精力找目标。",
        "比劫争财" => "同辈竞争或合作分配容易带来资源拉扯，先立规则。",
        "月劫待财官" => "竞争感较强时，更需要财官食伤来形成方向和秩序。",
        "官杀制刃" => "外部规则和责任能疏导冲劲，让行动力更有方向。",
        "刃旺无制" => "冲劲较足但缺少约束，注意把行动纳入目标和规则。",
        _ => "这项提示可作为理解命盘的参考，需结合全局与行运判断。",
    }
}

fn merged(parts: &[&Matches]) -> Matches {
    let mut out = Matches::default();
    for part in parts {
        out.visible.extend(part.visible.iter().copied());
        out.hidden.extend(part.hidden.iter().copied());
    }
    out
}

fn candidate(label: &str, matches: &Matches, day_stem: Stem) -> Option<PatternItem> {
    if !matches.any() {
        return None;
    }
    Some(PatternItem {
        label: label.to_string(),
        level: matches.level().to_string(),
        evidence: matches.evidence(day_stem),
        note: None,
        plain: label_plain(label).to_string(),
    })
}

fn note_candidate(label: &str, evidence: &str, level: &str) -> PatternItem {
    PatternItem {
        label: label.to_string(),
        level: level.to_string(),
        evidence: vec![evidence.to_string()],
        note: None,
        plain: label_plain(label).to_string(),
    }
}

fn note_risk(label: &str, evidence: &str, note: &str) -> PatternItem {
    PatternItem {
        label: label.to_string(),
        level: String::new(),
        evidence: vec![evidence.to_string()],
        note: Some(note.to_string()),
        plain: label_plain(label).to_string(),
    }
}

fn meaningful(matches: &Matches) -> bool {
    matches!(matches.level(), "有力" | "有气")
}

fn evidence_risk(label: &str, matches: &Matches, day_stem: Stem) -> Option<PatternItem> {
    if !meaningful(matches) {
        return None;
    }
    Some(PatternItem {
        label: label.to_string(),
        level: matches.level().to_string(),
        evidence: matches.evidence(day_stem),
        note: None,
        plain: label_plain(label).to_string(),
    })
}

fn has_control(items: &[PatternItem]) -> bool {
    items
        .iter()
        .any(|item| matches!(item.level.as_str(), "有力" | "有气"))
}

fn push_if_some(out: &mut Vec<PatternItem>, item: Option<PatternItem>) {
    if let Some(item) = item {
        out.push(item);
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
    push_if_some(&mut supports, candidate("财星生官", &cai, day_stem));
    push_if_some(&mut supports, candidate("印星护官", &yin, day_stem));
    if meaningful(&shangguan) && meaningful(&guan) {
        push_if_some(
            &mut risks,
            evidence_risk("伤官见官", &merged(&[&shangguan, &guan]), day_stem),
        );
    }
    if meaningful(&sha) && meaningful(&guan) {
        push_if_some(
            &mut risks,
            evidence_risk("官杀混杂", &merged(&[&sha, &guan]), day_stem),
        );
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
    push_if_some(&mut supports, candidate("食伤生财", &shishang, day_stem));
    if strength_label == "偏旺" {
        supports.push(note_candidate(
            "身强任财",
            "日主旺衰粗评偏旺，更能承担财星",
            "有气",
        ));
    }
    if bijie.any() {
        let label = if partial {
            "比劫分财"
        } else {
            "比劫夺财"
        };
        push_if_some(&mut risks, evidence_risk(label, &bijie, day_stem));
    }
    if strength_label == "偏弱" {
        risks.push(note_risk(
            "财多身弱",
            "日主旺衰粗评为偏弱，财星偏重",
            "日主偏弱，财星过重时容易感到压力",
        ));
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
        push_if_some(&mut supports, candidate("财星制枭", &cai, day_stem));
        push_if_some(&mut supports, candidate("食伤泄秀", &shishang, day_stem));
        push_if_some(&mut risks, evidence_risk("枭神夺食", &shishen, day_stem));
    } else {
        push_if_some(&mut supports, candidate("官杀生印", &guansha, day_stem));
        push_if_some(&mut risks, evidence_risk("财星坏印", &cai, day_stem));
    }
    if strength_label == "偏旺" {
        risks.push(note_risk(
            "印重身滞",
            "日主旺衰粗评为偏旺，又见印星",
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
    push_if_some(&mut supports, candidate("食神生财", &cai, day_stem));
    if strength_label == "偏旺" {
        supports.push(note_candidate("身旺任食", "日主偏旺，食神泄秀更顺", "有气"));
    }
    push_if_some(&mut risks, evidence_risk("枭神夺食", &pian_yin, day_stem));
    if strength_label == "偏弱" {
        risks.push(note_risk(
            "食重身弱",
            "日主旺衰粗评为偏弱，食神泄气",
            "日主偏弱，食神泄气时注意精力分配",
        ));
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
    push_if_some(&mut supports, candidate("伤官配印", &yin, day_stem));
    push_if_some(&mut supports, candidate("伤官生财", &cai, day_stem));
    push_if_some(&mut risks, evidence_risk("伤官见官", &guan, day_stem));
    if strength_label == "偏弱" {
        risks.push(note_risk(
            "身弱泄重",
            "日主旺衰粗评为偏弱，伤官泄气",
            "日主偏弱，伤官泄气时注意收敛与休息",
        ));
    }
    (supports, risks)
}

fn analyze_jianlu(gzs: &[GanZhi; 4], day_stem: Stem) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let guansha = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengGuan | TenGod::QiSha)
    });
    let cai = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengCai | TenGod::PianCai)
    });
    let shishang = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
    });
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if_some(&mut supports, candidate("官杀制劫", &guansha, day_stem));
    push_if_some(&mut supports, candidate("食伤泄秀", &shishang, day_stem));
    push_if_some(&mut supports, candidate("财星发挥", &cai, day_stem));
    if !has_control(&supports) {
        risks.push(note_risk(
            "禄旺少制化",
            "未见有力财官食伤发挥",
            "身旺时需注意把精力落到具体目标",
        ));
    }
    (supports, risks)
}

fn analyze_yuejie(gzs: &[GanZhi; 4], day_stem: Stem) -> (Vec<PatternItem>, Vec<PatternItem>) {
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
    push_if_some(&mut supports, candidate("官杀制劫", &guansha, day_stem));
    push_if_some(&mut supports, candidate("食伤泄秀", &shishang, day_stem));
    if bijie.any() && cai.any() && !has_control(&supports) {
        push_if_some(&mut risks, evidence_risk("比劫争财", &bijie, day_stem));
    }
    if !has_control(&supports) {
        risks.push(note_risk(
            "月劫待财官",
            "未见有力财官食伤发挥",
            "月劫格宜见财官食伤发挥，否则竞争感容易多于稳定积累",
        ));
    }
    (supports, risks)
}

fn analyze_yangren(gzs: &[GanZhi; 4], day_stem: Stem) -> (Vec<PatternItem>, Vec<PatternItem>) {
    let guansha = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ZhengGuan | TenGod::QiSha)
    });
    let shishang = hits(gzs, day_stem, |g| {
        matches!(g, TenGod::ShiShen | TenGod::ShangGuan)
    });
    let mut supports = Vec::new();
    let mut risks = Vec::new();
    push_if_some(&mut supports, candidate("官杀制刃", &guansha, day_stem));
    push_if_some(&mut supports, candidate("食伤泄秀", &shishang, day_stem));
    if !has_control(&supports) {
        risks.push(note_risk(
            "刃旺无制",
            "未见有力官杀制刃或食伤泄秀",
            "注意把冲劲纳入目标和规则",
        ));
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
        "建禄格" => analyze_jianlu(gzs, day_stem),
        "羊刃格" => analyze_yangren(gzs, day_stem),
        "月劫格" => analyze_yuejie(gzs, day_stem),
        _ => return None,
    };
    let support_text = if supports.is_empty() {
        "未见明显有利提示".to_string()
    } else {
        supports
            .iter()
            .map(|item| format!("{}（{}）", item.label, item.level))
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
    let support_plain = if supports.is_empty() {
        "暂未见明显有利配合。".to_string()
    } else {
        supports
            .iter()
            .map(|item| item.plain.clone())
            .collect::<Vec<_>>()
            .join("")
    };
    let risk_plain_text = if risks.is_empty() {
        "暂未见明显风险。".to_string()
    } else {
        risks
            .iter()
            .map(|item| item.plain.clone())
            .collect::<Vec<_>>()
            .join("")
    };
    let plain = format!(
        "这张盘按{}参考：{support_plain}需要留意：{risk_plain_text}",
        pattern.name
    );
    let mut evidence: Vec<String> = supports
        .iter()
        .chain(risks.iter())
        .flat_map(|item| item.evidence.iter().cloned())
        .collect();
    if evidence.is_empty() {
        evidence.push(format!("{}：四柱静态未见明显成破依据", pattern.name));
    }
    Some(PatternAnalysis {
        pattern: pattern.name.clone(),
        supports,
        risks,
        summary,
        note: "格局成破提示为启发式候选：取月令本气格局，只看四柱静态，未判合化与行运；档位按本气根/藏干权重 60 判定，仅作初步参考，不下绝对结论。".to_string(),
        plain,
        evidence,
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
            plain: String::new(),
            evidence: vec![],
        }
    }

    fn labels(items: &[PatternItem]) -> Vec<&str> {
        items.iter().map(|item| item.label.as_str()).collect()
    }

    #[test]
    fn zhengguan_candidates_and_risks() {
        // 甲日：年干辛正官、月干戊偏财、时干壬偏印
        let positive = [gz("辛酉"), gz("戊申"), gz("甲子"), gz("壬申")];
        let analysis = analyze(&positive, &pattern("正官格"), "中和").unwrap();
        let supports = labels(&analysis.supports);
        assert!(supports.contains(&"财星生官"));
        assert!(supports.contains(&"印星护官"));
        assert!(analysis.supports.iter().all(|item| !item.level.is_empty()));

        // 甲日：年干辛正官、月干丁伤官、时干庚七杀 → 伤官见官、官杀混杂
        let negative = [gz("辛酉"), gz("丁卯"), gz("甲子"), gz("庚午")];
        let analysis = analyze(&negative, &pattern("正官格"), "中和").unwrap();
        let risks = labels(&analysis.risks);
        assert!(risks.contains(&"伤官见官"));
        assert!(risks.contains(&"官杀混杂"));
        assert!(analysis.risks.iter().all(|item| !item.evidence.is_empty()));
    }

    #[test]
    fn cai_yin_candidates_have_levels() {
        let gzs = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let cai = analyze(&gzs, &pattern("正财格"), "偏弱").unwrap();
        let supports = labels(&cai.supports);
        assert!(supports.contains(&"食伤生财"));
        let item = cai
            .supports
            .iter()
            .find(|item| item.label == "食伤生财")
            .unwrap();
        assert_eq!(item.level, "有力");
        assert!(labels(&cai.risks).contains(&"比劫夺财"));
        assert!(labels(&cai.risks).contains(&"财多身弱"));

        let yin = analyze(&gzs, &pattern("正印格"), "偏旺").unwrap();
        assert!(labels(&yin.supports).contains(&"官杀生印"));
        assert!(labels(&yin.risks).contains(&"印重身滞"));
    }

    #[test]
    fn food_shangguan_lu_and_ren_analysis() {
        let gzs = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let food = analyze(&gzs, &pattern("食神格"), "偏弱").unwrap();
        assert!(labels(&food.supports).contains(&"食神生财"));
        assert!(labels(&food.risks).contains(&"食重身弱"));

        let shangguan = analyze(&gzs, &pattern("伤官格"), "偏弱").unwrap();
        assert!(labels(&shangguan.supports).contains(&"伤官配印"));
        assert!(labels(&shangguan.supports).contains(&"伤官生财"));
        assert!(labels(&shangguan.risks).contains(&"身弱泄重"));

        let lu = analyze(&gzs, &pattern("建禄格"), "中和").unwrap();
        assert!(labels(&lu.supports).contains(&"官杀制劫"));
        assert!(labels(&lu.supports).contains(&"食伤泄秀"));
        assert!(labels(&lu.supports).contains(&"财星发挥"));

        let ren = analyze(&gzs, &pattern("羊刃格"), "偏弱").unwrap();
        assert!(labels(&ren.supports).contains(&"官杀制刃"));
    }

    #[test]
    fn weak_hidden_wealth_does_not_trigger_bad_seal_risk() {
        // 甲日：寅中戊余气 10 + 寅中戊 10 + 午中己中气 30 = 财星 50，未透干也不算根气
        let gzs = [gz("甲寅"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let analysis = analyze(&gzs, &pattern("正印格"), "中和").unwrap();
        assert!(!labels(&analysis.risks).contains(&"财星坏印"));

        // 财星透干时才会触发财星坏印
        let visible = [gz("辛酉"), gz("戊申"), gz("甲子"), gz("壬申")];
        let analysis = analyze(&visible, &pattern("正印格"), "中和").unwrap();
        assert!(labels(&analysis.risks).contains(&"财星坏印"));
    }

    #[test]
    fn qisha_uses_dedicated_analysis() {
        let gzs = [gz("庚辰"), gz("甲申"), gz("甲辰"), gz("庚午")];
        assert!(analyze(&gzs, &pattern("七杀格"), "偏弱").is_none());
    }
}
