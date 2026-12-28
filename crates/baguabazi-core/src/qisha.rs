//! 七杀格制化分析（启发式 · 候选 + 依据）。
//!
//! 仅在格局为“七杀格”时输出；只做四柱静态分析，不看大运流年、不判合化真伪，
//! 结果用于提示可能的制化方式与风险，不下“成格 / 破格”的绝对结论。

use serde::{Deserialize, Serialize};

use crate::ganzhi::*;
use crate::geju::PatternInfo;
use crate::shensha;
use crate::ten_god_match::{Matches, PILLAR_NAMES, WEIGHT_THRESHOLD, hits};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QishaAnalysis {
    /// 七杀出现的位置与干支，如“年干庚(七杀)”“月支申本气藏庚(七杀)”。
    pub qisha_positions: Vec<String>,
    /// 七杀是否在年/月/时干透出。
    pub transparent: bool,
    /// 正官是否在年/月/时干透出（官杀混杂）。
    pub official_mixed: bool,
    pub candidates: Vec<ControlCandidate>,
    pub risks: Vec<QishaRisk>,
    pub summary: String,
    pub note: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 七杀位置等依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ControlCandidate {
    /// 食神制杀 / 伤官制杀 / 伤官合杀 / 印绶化杀 / 羊刃驾杀。
    pub method: String,
    /// 有力 / 有气 / 微弱 / 无。
    pub level: String,
    pub evidence: Vec<String>,
    pub note: Option<String>,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QishaRisk {
    pub code: String,
    pub label: String,
    pub evidence: Vec<String>,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
}

struct AnalysisContext<'a> {
    gzs: &'a [GanZhi; 4],
    day_stem: Stem,
    strength_label: &'a str,
    qisha: Matches,
    shishen: Matches,
    shangguan: Matches,
    yin: Matches,
    official: Matches,
    wealth: Matches,
}

fn is_combined_away(gzs: &[GanZhi; 4], matches: &Matches) -> bool {
    matches.visible.iter().any(|(position, stem)| {
        gzs.iter().enumerate().any(|(index, gz)| {
            index != 2 && index != *position && stem_combine(*stem, gz.stem).is_some()
        })
    })
}

fn combine_pairs(shangguan: &Matches, qisha: &Matches) -> Vec<String> {
    let mut out = Vec::new();
    for (sg_pos, sg_stem) in &shangguan.visible {
        for (qs_pos, qs_stem) in &qisha.visible {
            if stem_combine(*sg_stem, *qs_stem).is_some() {
                out.push(format!(
                    "{}干{}（伤官）与{}干{}（七杀）构成天干五合",
                    PILLAR_NAMES[*sg_pos], sg_stem, PILLAR_NAMES[*qs_pos], qs_stem
                ));
            }
        }
    }
    out
}

fn shishen_note(
    gzs: &[GanZhi; 4],
    strength_label: &str,
    shishen: &Matches,
    has_pian_yin: bool,
) -> Option<String> {
    let mut notes = Vec::new();
    if strength_label == "偏弱" {
        notes.push("日主偏弱，食神制杀时需兼顾扶身".to_string());
    }
    if has_pian_yin {
        notes.push("偏印同见，食神受制，制杀力打折".to_string());
    }
    if is_combined_away(gzs, shishen) {
        notes.push("食神被合，制杀力打折".to_string());
    }
    if notes.is_empty() {
        None
    } else {
        Some(notes.join("；"))
    }
}

fn build_candidates(ctx: &AnalysisContext<'_>, pian_yin_present: bool) -> Vec<ControlCandidate> {
    let day_stem = ctx.day_stem;
    let qisha = &ctx.qisha;
    let shishen = &ctx.shishen;
    let shangguan = &ctx.shangguan;
    let yin = &ctx.yin;
    let mut candidates = Vec::new();
    if !shishen.is_empty() {
        candidates.push(ControlCandidate {
            method: "食神制杀".to_string(),
            level: shishen.level().to_string(),
            evidence: shishen.evidence(day_stem),
            note: shishen_note(ctx.gzs, ctx.strength_label, shishen, pian_yin_present),
            plain: candidate_plain("食神制杀").to_string(),
        });
    }
    if !shangguan.is_empty() {
        let pairs = combine_pairs(shangguan, qisha);
        if pairs.is_empty() {
            let note = if ctx.strength_label == "偏弱" {
                Some("日主偏弱，伤官制杀泄身需慎".to_string())
            } else {
                None
            };
            candidates.push(ControlCandidate {
                method: "伤官制杀".to_string(),
                level: shangguan.level().to_string(),
                evidence: shangguan.evidence(day_stem),
                note,
                plain: candidate_plain("伤官制杀").to_string(),
            });
        } else {
            let level =
                if shangguan.has_main_root() || shangguan.hidden_weight() >= WEIGHT_THRESHOLD {
                    "有力"
                } else {
                    "有气"
                };
            let mut evidence = pairs;
            evidence.extend(shangguan.evidence(day_stem));
            candidates.push(ControlCandidate {
                method: "伤官合杀".to_string(),
                level: level.to_string(),
                evidence,
                note: Some("只标合绊/合制，不判真化".to_string()),
                plain: candidate_plain("伤官合杀").to_string(),
            });
        }
    }
    if !yin.is_empty() {
        let note = if ctx.strength_label == "偏旺" {
            Some("日主偏旺，印重时注意化杀过度".to_string())
        } else {
            None
        };
        candidates.push(ControlCandidate {
            method: "印绶化杀".to_string(),
            level: yin.level().to_string(),
            evidence: yin.evidence(day_stem),
            note,
            plain: candidate_plain("印绶化杀").to_string(),
        });
    }
    let yangren = yang_ren_evidence(ctx.gzs, day_stem);
    if !yangren.is_empty() {
        candidates.push(ControlCandidate {
            method: "羊刃驾杀".to_string(),
            level: "有力".to_string(),
            evidence: yangren,
            note: Some("羊刃只论阳干；地支见刃列为有力".to_string()),
            plain: candidate_plain("羊刃驾杀").to_string(),
        });
    }
    candidates
}

fn yang_ren_evidence(gzs: &[GanZhi; 4], day_stem: Stem) -> Vec<String> {
    if day_stem.yin_yang() != YinYang::Yang {
        return Vec::new();
    }
    let Some(target) = shensha::yang_ren_target(day_stem) else {
        return Vec::new();
    };
    gzs.iter()
        .enumerate()
        .filter(|(_, gz)| gz.branch == target)
        .map(|(index, gz)| format!("{}支{}（羊刃）", PILLAR_NAMES[index], gz.branch))
        .collect()
}

fn candidate_plain(method: &str) -> &'static str {
    match method {
        "食神制杀" => "用技能、作品和稳定输出去应对压力，往往比硬扛更有效。",
        "伤官制杀" => "用点子、表达和突破去化解压力，但要注意方式，别让锋芒变成冲突。",
        "伤官合杀" => "用灵活表达和方案把压力“合住”，适合以沟通、创意换取空间。",
        "印绶化杀" => "用学习、平台、资质或贵人把压力接住，先补足底气和资源。",
        "羊刃驾杀" => "用自身行动力和决断力扛住压力，适合目标清晰、规则明确的场景。",
        _ => "这是一种应对压力的参考方式，需结合全局与行运判断。",
    }
}

fn risk_plain(code: &str) -> &'static str {
    match code {
        "no_control" => "命里的压力暂时缺少缓冲，建议提升专业能力、寻找靠谱平台和伙伴分担。",
        "kill_heavy_body_light" => "外部要求偏重而自身底气偏弱，容易感到消耗，先稳住节奏和基本盘。",
        "wealth_assists_kill" => "资源或目标反而在放大压力，留意别让忙乱和过度承担消耗自己。",
        "official_mixed" => "规则要求与竞争压力同时出现，容易多头应付，需要分清主次和边界。",
        "food_and_seal" => {
            "表达、技能与学习、依靠两种应对方式同时存在，先看哪边更有力，避免互相牵制。"
        }
        "over_control" => "应对压力的手段偏多，可能把本来能借力的部分压得过紧，需要留出空间。",
        _ => "这里提示的是需要留意的风险方向，只作参考，不作绝对判断。",
    }
}

fn risk(code: &str, label: &str, evidence: Vec<String>) -> QishaRisk {
    QishaRisk {
        code: code.to_string(),
        label: label.to_string(),
        evidence,
        plain: risk_plain(code).to_string(),
    }
}

fn no_control_risk(candidates: &[ControlCandidate]) -> Option<QishaRisk> {
    let has_control = candidates
        .iter()
        .any(|candidate| matches!(candidate.level.as_str(), "有力" | "有气"));
    if has_control {
        return None;
    }
    let evidence = if candidates.is_empty() {
        vec!["未见食伤、印绶、羊刃等制化候选".to_string()]
    } else {
        candidates
            .iter()
            .map(|candidate| format!("{}仅{}", candidate.method, candidate.level))
            .collect()
    };
    Some(risk("no_control", "无制无化", evidence))
}

fn kill_heavy_body_light_risk(strength_label: &str) -> Option<QishaRisk> {
    if strength_label == "偏弱" {
        Some(risk(
            "kill_heavy_body_light",
            "杀重身轻",
            vec!["日主旺衰粗评为偏弱，七杀又得月令".to_string()],
        ))
    } else {
        None
    }
}

fn wealth_assists_kill_risk(
    strength_label: &str,
    qisha_transparent: bool,
    day_stem: Stem,
    wealth: &Matches,
) -> Option<QishaRisk> {
    let active = wealth.transparent() || wealth.hidden_weight() >= WEIGHT_THRESHOLD;
    if !(active && (strength_label == "偏弱" || qisha_transparent)) {
        return None;
    }
    Some(risk(
        "wealth_assists_kill",
        "财党杀",
        wealth.evidence(day_stem),
    ))
}

fn official_mixed_risk(day_stem: Stem, official: &Matches) -> Option<QishaRisk> {
    if !official.transparent() {
        return None;
    }
    Some(risk(
        "official_mixed",
        "官杀混杂",
        official.evidence(day_stem),
    ))
}

fn food_and_seal_risk(candidates: &[ControlCandidate]) -> Option<QishaRisk> {
    let has_food = candidates
        .iter()
        .any(|candidate| candidate.method.contains("食神") || candidate.method.contains("伤官"));
    let has_seal = candidates
        .iter()
        .any(|candidate| candidate.method == "印绶化杀");
    if !(has_food && has_seal) {
        return None;
    }
    Some(risk(
        "food_and_seal",
        "食伤与印并存",
        vec!["同时存在制杀与化杀候选，主次需看位置、透藏与旺衰".to_string()],
    ))
}

fn over_control_risk(
    qisha: &Matches,
    shishen: &Matches,
    shangguan: &Matches,
    day_stem: Stem,
) -> Option<QishaRisk> {
    let food_count = shishen.visible.len()
        + shishen.hidden.len()
        + shangguan.visible.len()
        + shangguan.hidden.len();
    let month_main_only =
        qisha.hidden.len() == 1 && qisha.hidden[0].0 == 1 && qisha.hidden[0].2.role == "本气";
    if !(food_count >= 2 && !qisha.transparent() && month_main_only) {
        return None;
    }
    let mut evidence = qisha.evidence(day_stem);
    evidence.push(format!("食伤出现 {food_count} 处，七杀仅月令本气藏而不透"));
    Some(risk("over_control", "制杀偏过（疑似）", evidence))
}

fn build_risks(ctx: &AnalysisContext<'_>, candidates: &[ControlCandidate]) -> Vec<QishaRisk> {
    let mut risks = Vec::new();
    if let Some(item) = no_control_risk(candidates) {
        risks.push(item);
    }
    if let Some(item) = kill_heavy_body_light_risk(ctx.strength_label) {
        risks.push(item);
    }
    if let Some(item) = wealth_assists_kill_risk(
        ctx.strength_label,
        ctx.qisha.transparent(),
        ctx.day_stem,
        &ctx.wealth,
    ) {
        risks.push(item);
    }
    if let Some(item) = official_mixed_risk(ctx.day_stem, &ctx.official) {
        risks.push(item);
    }
    if let Some(item) = food_and_seal_risk(candidates) {
        risks.push(item);
    }
    if let Some(item) = over_control_risk(&ctx.qisha, &ctx.shishen, &ctx.shangguan, ctx.day_stem) {
        risks.push(item);
    }
    risks
}

fn build_summary(analysis: &QishaAnalysis) -> String {
    let mut parts = Vec::new();
    parts.push(if analysis.transparent {
        "七杀透干，外部压力与竞争感较明显".to_string()
    } else {
        "七杀藏于地支，压力更多体现为内在或阶段性".to_string()
    });
    if analysis.candidates.is_empty() {
        parts.push("未见明确制化候选".to_string());
    } else {
        let items = analysis
            .candidates
            .iter()
            .map(|candidate| format!("{}（{}）", candidate.method, candidate.level))
            .collect::<Vec<_>>()
            .join("、");
        parts.push(format!("制化候选：{items}"));
    }
    if !analysis.risks.is_empty() {
        let items = analysis
            .risks
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>()
            .join("、");
        parts.push(format!("需要留意：{items}"));
    }
    format!("七杀格参考：{}。", parts.join("；"))
}

pub fn analyze(
    gzs: &[GanZhi; 4],
    strength_label: &str,
    pattern: &PatternInfo,
) -> Option<QishaAnalysis> {
    if pattern.name != "七杀格" {
        return None;
    }
    let day_stem = gzs[2].stem;
    let qisha = hits(gzs, day_stem, |god| god == TenGod::QiSha);
    let shishen = hits(gzs, day_stem, |god| god == TenGod::ShiShen);
    let shangguan = hits(gzs, day_stem, |god| god == TenGod::ShangGuan);
    let yin = hits(gzs, day_stem, |god| {
        matches!(god, TenGod::ZhengYin | TenGod::PianYin)
    });
    let pian_yin = hits(gzs, day_stem, |god| god == TenGod::PianYin);
    let official = hits(gzs, day_stem, |god| god == TenGod::ZhengGuan);
    let wealth = hits(gzs, day_stem, |god| {
        matches!(god, TenGod::ZhengCai | TenGod::PianCai)
    });

    let ctx = AnalysisContext {
        gzs,
        day_stem,
        strength_label,
        qisha,
        shishen,
        shangguan,
        yin,
        official,
        wealth,
    };
    let candidates = build_candidates(&ctx, !pian_yin.is_empty());
    let risks = build_risks(&ctx, &candidates);
    let mut note = "七杀制化为启发式候选分析：仅看四柱静态，不看大运流年，不判合化真伪；档位阈值（本气根、藏干权重合计 60）为 v1 参考，不下成格或破格绝对结论。".to_string();
    if ctx.official.hidden_weight() > 0 && !ctx.official.transparent() {
        note.push_str(" 另见支藏正官（未透干），仅作提示。");
    }
    let mut analysis = QishaAnalysis {
        qisha_positions: ctx.qisha.evidence(day_stem),
        transparent: ctx.qisha.transparent(),
        official_mixed: ctx.official.transparent(),
        candidates,
        risks,
        summary: String::new(),
        note,
        plain: String::new(),
        evidence: Vec::new(),
    };
    analysis.summary = build_summary(&analysis);
    let control_plain = if analysis.candidates.is_empty() {
        "应对压力的方式暂未见特别突出的组合。".to_string()
    } else {
        analysis
            .candidates
            .iter()
            .map(|item| item.plain.as_str())
            .collect::<Vec<_>>()
            .join("")
    };
    let risk_plain_text = if analysis.risks.is_empty() {
        "暂时未见明显风险提示。".to_string()
    } else {
        analysis
            .risks
            .iter()
            .map(|item| item.plain.as_str())
            .collect::<Vec<_>>()
            .join("")
    };
    analysis.plain =
        format!("这张盘的压力与竞争感较明显。应对上：{control_plain}需要留意：{risk_plain_text}");
    analysis.evidence = if analysis.qisha_positions.is_empty() {
        vec!["月令七杀本气".to_string()]
    } else {
        analysis.qisha_positions.clone()
    };
    Some(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geju;

    fn gz(name: &str) -> GanZhi {
        GanZhi::from_name(name).unwrap()
    }

    #[test]
    fn non_qisha_pattern_returns_none() {
        let gzs = [gz("己卯"), gz("丙子"), gz("戊午"), gz("壬子")];
        let pattern = geju::determine_pattern(&gzs);
        assert_eq!(pattern.name, "正财格");
        assert!(analyze(&gzs, "偏弱", &pattern).is_none());
    }

    #[test]
    fn qisha_analysis_matches_2000_08_14_example() {
        // 庚辰 甲申 甲辰 庚午：七杀格、日主偏弱
        let gzs = [gz("庚辰"), gz("甲申"), gz("甲辰"), gz("庚午")];
        let pattern = geju::determine_pattern(&gzs);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&gzs, "偏弱", &pattern).unwrap();
        assert!(analysis.transparent);
        assert!(!analysis.official_mixed);
        assert!(
            analysis
                .qisha_positions
                .iter()
                .any(|p| p.contains("年干庚"))
        );
        assert!(
            analysis
                .qisha_positions
                .iter()
                .any(|p| p.contains("月支申"))
        );
        let shangguan = analysis
            .candidates
            .iter()
            .find(|c| c.method == "伤官制杀")
            .expect("应有伤官制杀候选");
        assert_eq!(shangguan.level, "有气");
        let yin = analysis
            .candidates
            .iter()
            .find(|c| c.method == "印绶化杀")
            .expect("应有印绶化杀候选");
        assert_eq!(yin.level, "微弱");
        let labels: Vec<&str> = analysis.risks.iter().map(|r| r.label.as_str()).collect();
        assert!(labels.contains(&"杀重身轻"));
        assert!(labels.contains(&"财党杀"));
        assert!(labels.contains(&"食伤与印并存"));
    }

    #[test]
    fn qisha_analysis_matches_1982_03_17_example() {
        // 壬戌 癸卯 己亥 乙亥：七杀格、日主偏弱
        let gzs = [gz("壬戌"), gz("癸卯"), gz("己亥"), gz("乙亥")];
        let pattern = geju::determine_pattern(&gzs);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&gzs, "偏弱", &pattern).unwrap();
        assert!(analysis.transparent);
        assert!(
            analysis
                .qisha_positions
                .iter()
                .any(|p| p.contains("时干乙"))
        );
        let labels: Vec<&str> = analysis.risks.iter().map(|r| r.label.as_str()).collect();
        assert!(labels.contains(&"无制无化"));
        assert!(labels.contains(&"杀重身轻"));
        assert!(labels.contains(&"财党杀"));
        assert!(labels.contains(&"食伤与印并存"));
        assert!(analysis.summary.contains("七杀格参考"));
    }

    #[test]
    fn shangguan_combine_is_not_always_strong() {
        // 乙日酉月：月令酉本气辛为七杀，年干丙伤官与辛七杀合；丙无根，不应一律判有力
        let gzs = [gz("丙子"), gz("辛酉"), gz("乙丑"), gz("辛亥")];
        let pattern = geju::determine_pattern(&gzs);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&gzs, "偏弱", &pattern).unwrap();
        let combine = analysis
            .candidates
            .iter()
            .find(|c| c.method == "伤官合杀")
            .expect("应有伤官合杀候选");
        assert_eq!(combine.level, "有气");
    }

    #[test]
    fn official_mixed_and_over_control_risks() {
        // 甲日申月七杀，年干庚七杀、时干辛正官 → 官杀混杂
        let mixed = [gz("庚申"), gz("甲申"), gz("甲子"), gz("辛未")];
        let pattern = geju::determine_pattern(&mixed);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&mixed, "偏弱", &pattern).unwrap();
        assert!(analysis.official_mixed);
        assert!(analysis.risks.iter().any(|r| r.label == "官杀混杂"));

        // 甲日申月七杀藏而不透，食伤多处 → 制杀偏过（疑似）
        let over = [gz("甲寅"), gz("甲申"), gz("甲子"), gz("丙寅")];
        let pattern = geju::determine_pattern(&over);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&over, "偏弱", &pattern).unwrap();
        assert!(!analysis.transparent);
        assert!(analysis.risks.iter().any(|r| r.label == "制杀偏过（疑似）"));
    }

    #[test]
    fn yang_ren_candidate_for_yang_day_master() {
        // 甲日申月为七杀格，四支见卯为甲之羊刃
        let gzs = [gz("乙卯"), gz("壬申"), gz("甲子"), gz("庚午")];
        let pattern = geju::determine_pattern(&gzs);
        assert_eq!(pattern.name, "七杀格");
        let analysis = analyze(&gzs, "偏弱", &pattern).unwrap();
        assert!(
            analysis
                .candidates
                .iter()
                .any(|c| c.method == "羊刃驾杀" && c.level == "有力")
        );
    }
}
