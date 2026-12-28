//! 格局与喜用神参考（启发式，非唯一流派结论）。
//!
//! - 取格：采用“月令本气法”，即取月支本气藏干与日主的十神关系定格局；
//!   比肩取建禄格，劫财按是否阳干羊刃取羊刃格 / 月劫格。
//! - 喜用：结合日主旺衰粗评与月令调候大方向推导五行喜忌，仅供初筛参考，
//!   不等同于完整格局成败、调候与行运分析。

use crate::ganzhi::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatternInfo {
    /// 格局名，如“正官格”“建禄格”。
    pub name: String,
    /// 月令本气对应的十神。
    pub ten_god: String,
    pub month_branch: String,
    pub main_hidden_stem: String,
    /// 月令本气是否透干（不计日干本身）。
    pub transparent: bool,
    pub basis: String,
    pub method: String,
    pub note: String,
    /// 白话说明（面向普通读者）。
    #[serde(default)]
    pub plain: String,
    /// 推导依据（干支与规则）。
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct YongshenInfo {
    /// 喜用五行（有序，首项为主用候选）。
    pub favorable_elements: Vec<String>,
    /// 忌神五行。
    pub unfavorable_elements: Vec<String>,
    /// 主用五行候选；中和无调候时为空。
    pub primary_element: Option<String>,
    /// 调候大方向（冬喜火、夏喜水），其余季节为空。
    pub tiaohou_element: Option<String>,
    pub reasoning: String,
    pub note: String,
    /// 白话说明（面向普通读者）。
    #[serde(default)]
    pub plain: String,
    /// 推导依据（旺衰、季节、喜忌候选）。
    #[serde(default)]
    pub evidence: Vec<String>,
}

fn is_yang_ren_branch(stem: Stem, branch: Branch) -> bool {
    matches!(
        (stem.0, branch.0),
        (0, 3) | (2, 6) | (4, 6) | (6, 9) | (8, 0)
    )
}

/// 日主临官禄位：甲寅、乙卯、丙戊巳、丁己午、庚申、辛酉、壬亥、癸子。
fn is_lu_branch(stem: Stem, branch: Branch) -> bool {
    matches!(
        (stem.0, branch.0),
        (0, 2) | (1, 3) | (2, 5) | (3, 6) | (4, 5) | (5, 6) | (6, 8) | (7, 9) | (8, 11) | (9, 0)
    )
}

/// 月令本气法取格。
pub fn determine_pattern(gzs: &[GanZhi; 4]) -> PatternInfo {
    let day_stem = gzs[2].stem;
    let month_branch = gzs[1].branch;
    let hidden = hidden_stems(month_branch);
    let main = hidden.first().copied().unwrap_or(HiddenStem {
        stem: Stem(0),
        weight: 100,
        role: "本气",
    });
    let god = ten_god(day_stem, main.stem);
    let direct = if is_lu_branch(day_stem, month_branch) {
        Some((
            "建禄格",
            format!("日主{}临官在{}（禄位）", day_stem, month_branch),
        ))
    } else if is_yang_ren_branch(day_stem, month_branch) {
        Some(("羊刃格", format!("日主{}羊刃在{}", day_stem, month_branch)))
    } else {
        None
    };

    let name = if let Some((name, _)) = &direct {
        *name
    } else {
        match god {
            TenGod::ZhengGuan => "正官格",
            TenGod::QiSha => "七杀格",
            TenGod::ZhengCai => "正财格",
            TenGod::PianCai => "偏财格",
            TenGod::ZhengYin => "正印格",
            TenGod::PianYin => "偏印格",
            TenGod::ShiShen => "食神格",
            TenGod::ShangGuan => "伤官格",
            TenGod::BiJian => "建禄格",
            TenGod::JieCai => {
                if is_yang_ren_branch(day_stem, month_branch) {
                    "羊刃格"
                } else {
                    "月劫格"
                }
            }
        }
    };

    // 本气是否透干：只看年、月、时干，日干本身不算“透”。
    let transparent = gzs
        .iter()
        .enumerate()
        .any(|(i, gz)| i != 2 && gz.stem == main.stem);

    let direct_note = direct
        .as_ref()
        .map(|(_, note)| format!("；{note}"))
        .unwrap_or_default();
    let basis = format!(
        "月令{}本气藏{}，为日主{}；{}{}",
        month_branch,
        main.stem,
        god.name(),
        if transparent {
            "本气透干"
        } else {
            "本气不透干"
        },
        direct_note
    );

    let evidence = vec![
        format!(
            "月令{}本气藏{}，为日主{}",
            month_branch,
            main.stem,
            god.name()
        ),
        format!("本气{}", if transparent { "透干" } else { "不透干" }),
        format!(
            "取格：{}",
            direct
                .as_ref()
                .map(|(_, note)| note.as_str())
                .unwrap_or("月令本气十神")
        ),
    ];
    let plain = format!(
        "这张盘以{}为主要气质（{}）：可以从「{}」这个主题去理解日常表现；格局只是启发式参考，具体还要结合旺衰、调候与行运。",
        name,
        god.name(),
        pattern_theme(name)
    );
    PatternInfo {
        name: name.to_string(),
        ten_god: god.name().to_string(),
        month_branch: month_branch.name().to_string(),
        main_hidden_stem: main.stem.name().to_string(),
        transparent,
        basis,
        method: "月令本气法（参考）".to_string(),
        note: "格局取法有本气、透干、月令分日等不同流派；建禄/羊刃按日主禄刃位优先判定，其余取月令本气，供初步参考。"
            .to_string(),
        plain,
        evidence,
    }
}

fn pattern_theme(name: &str) -> &'static str {
    match name {
        "正官格" => "规则、责任与名誉",
        "七杀格" => "压力、竞争与执行力",
        "正财格" => "稳定资源与务实经营",
        "偏财格" => "机会、人脉与灵活资源",
        "正印格" => "学习、平台与依靠",
        "偏印格" => "思考、专业与独特路径",
        "食神格" => "技能、表达与生活品质",
        "伤官格" => "创意、表达与突破",
        "建禄格" => "自立、底气与独立发展",
        "羊刃格" => "行动力、决断与自我掌控",
        "月劫格" => "同辈竞争、合作与自主",
        _ => "综合气质与资源调配",
    }
}

/// 结合旺衰粗评与调候大方向给出喜用神参考。
pub fn compute_yongshen(day_stem: Stem, strength_label: &str, season: &str) -> YongshenInfo {
    let day_wx = day_stem.wuxing();
    let tiaohou = match season {
        "冬" => Some(WuXing::Fire),
        "夏" => Some(WuXing::Water),
        _ => None,
    };

    let (favorable, unfavorable, reasoning) = match strength_label {
        "偏弱" => {
            let yin = day_wx.generated_by();
            let bi_jie = day_wx;
            let shi_shang = day_wx.generated();
            let cai = day_wx.controlled();
            let guan_sha = day_wx.controller();
            (
                vec![yin, bi_jie],
                vec![shi_shang, cai, guan_sha],
                format!(
                    "日主{}（{}{}）旺衰粗评偏弱：喜印星（{}）生扶、比劫（{}）帮身；忌食伤（{}）泄气、财星（{}）耗身、官杀（{}）克身。",
                    day_stem.name(),
                    day_stem.yin_yang().name(),
                    day_wx.name(),
                    yin.name(),
                    bi_jie.name(),
                    shi_shang.name(),
                    cai.name(),
                    guan_sha.name()
                ),
            )
        }
        "偏旺" => {
            let yin = day_wx.generated_by();
            let bi_jie = day_wx;
            let shi_shang = day_wx.generated();
            let cai = day_wx.controlled();
            let guan_sha = day_wx.controller();
            (
                vec![shi_shang, cai, guan_sha],
                vec![yin, bi_jie],
                format!(
                    "日主{}（{}{}）旺衰粗评偏旺：喜食伤（{}）泄秀、财星（{}）耗身、官杀（{}）制衡；忌印星（{}）生扶、比劫（{}）助旺。",
                    day_stem.name(),
                    day_stem.yin_yang().name(),
                    day_wx.name(),
                    shi_shang.name(),
                    cai.name(),
                    guan_sha.name(),
                    yin.name(),
                    bi_jie.name()
                ),
            )
        }
        _ => (
            vec![],
            vec![],
            "日主旺衰粗评中和，五行较趋平衡；不强行指定喜忌，宜结合调候与行运灵活取舍。"
                .to_string(),
        ),
    };

    let favorable_elements: Vec<String> = favorable.iter().map(|w| w.name().to_string()).collect();
    let unfavorable_elements: Vec<String> =
        unfavorable.iter().map(|w| w.name().to_string()).collect();

    let primary_element = if !favorable.is_empty() {
        favorable.first().map(|w| w.name().to_string())
    } else {
        tiaohou.map(|w| w.name().to_string())
    };

    let plain = yongshen_plain(strength_label, tiaohou.is_some());
    let evidence = yongshen_evidence(
        strength_label,
        season,
        &favorable_elements,
        &unfavorable_elements,
        tiaohou,
    );
    YongshenInfo {
        favorable_elements,
        unfavorable_elements,
        primary_element,
        tiaohou_element: tiaohou.map(|w| w.name().to_string()),
        reasoning,
        note: "喜用神为启发式参考：按旺衰粗评与调候大方向推导，未做透干、有力无力、格局成败的精细取舍；不同流派结论可能不同。"
            .to_string(),
        plain,
        evidence,
    }
}

fn yongshen_plain(strength_label: &str, has_tiaohou: bool) -> String {
    match strength_label {
        "偏弱" => {
            let mut text = "整体来看，你更适合先补充能量和支撑：多借助学习、平台、贵人和同伴合作，先把根基打稳，再承担更多外部压力。".to_string();
            if has_tiaohou {
                text.push_str("季节上也可参考暖局或润局的生活方式，让状态更平衡。");
            }
            text
        }
        "偏旺" => {
            let mut text = "整体来看，你的能量比较充足，更适合把精力输出到作品、目标和责任上，通过表达、行动与结果来释放。".to_string();
            if has_tiaohou {
                text.push_str("季节上也可参考清凉或润泽的生活方式，避免过度消耗。");
            }
            text
        }
        _ => "整体来看，五行与能量比较均衡，不需要强行补某一种；顺着季节和阶段变化灵活调整即可。"
            .to_string(),
    }
}

fn yongshen_evidence(
    strength_label: &str,
    season: &str,
    favorable: &[String],
    unfavorable: &[String],
    tiaohou: Option<WuXing>,
) -> Vec<String> {
    let mut evidence = vec![
        format!("日主旺衰粗评：{strength_label}"),
        format!("出生季节：{season}"),
        format!("喜用候选：{}", join_elements(favorable)),
        format!("忌神候选：{}", join_elements(unfavorable)),
    ];
    if let Some(wx) = tiaohou {
        evidence.push(format!("调候参考：{}", wx.name()));
    }
    evidence
}

fn join_elements(items: &[String]) -> String {
    if items.is_empty() {
        "—".to_string()
    } else {
        items.join("、")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gz(name: &str) -> GanZhi {
        GanZhi::from_name(name).unwrap()
    }

    #[test]
    fn pattern_zhengcai() {
        // 戊午日，月令子本气癸为正财
        let gzs = [gz("己卯"), gz("丙子"), gz("戊午"), gz("壬子")];
        let pattern = determine_pattern(&gzs);
        assert_eq!(pattern.name, "正财格");
        assert_eq!(pattern.ten_god, "正财");
        assert_eq!(pattern.main_hidden_stem, "癸");
        assert!(!pattern.transparent);
    }

    #[test]
    fn pattern_jianlu_and_zhengguan() {
        // 甲日寅月，建禄格
        let gzs = [gz("甲辰"), gz("丙寅"), gz("甲辰"), gz("庚午")];
        assert_eq!(determine_pattern(&gzs).name, "建禄格");

        // 甲日酉月，酉藏辛为正官 → 正官格
        let gzs2 = [gz("甲子"), gz("癸酉"), gz("甲子"), gz("庚午")];
        let pattern = determine_pattern(&gzs2);
        assert_eq!(pattern.name, "正官格");
        assert_eq!(pattern.main_hidden_stem, "辛");
    }

    #[test]
    fn pattern_yangren_and_yuejie() {
        // 丙日午月，午藏丁为己身劫财，且午为丙之羊刃
        let gzs = [gz("甲午"), gz("庚午"), gz("丙午"), gz("甲午")];
        assert_eq!(determine_pattern(&gzs).name, "羊刃格");

        // 乙日寅月，寅藏甲为劫财，乙非阳干羊刃 → 月劫格
        let gzs2 = [gz("甲子"), gz("丙寅"), gz("乙丑"), gz("庚辰")];
        assert_eq!(determine_pattern(&gzs2).name, "月劫格");
    }

    #[test]
    fn pattern_direct_lu_and_yangren_branches() {
        // 戊日巳月：戊禄在巳，应为建禄格（而非月令本气丙火所对应的偏印格）
        let wu_si = [gz("甲午"), gz("己巳"), gz("戊寅"), gz("戊午")];
        let p = determine_pattern(&wu_si);
        assert_eq!(p.name, "建禄格");
        assert!(p.basis.contains("禄位"));

        // 己日午月：己禄在午，应为建禄格
        let ji_wu = [gz("甲午"), gz("庚午"), gz("己丑"), gz("庚午")];
        assert_eq!(determine_pattern(&ji_wu).name, "建禄格");

        // 戊日午月：戊羊刃在午，应为羊刃格
        let wu_wu = [gz("甲午"), gz("庚午"), gz("戊申"), gz("戊午")];
        let p = determine_pattern(&wu_wu);
        assert_eq!(p.name, "羊刃格");
        assert!(p.basis.contains("羊刃"));
    }

    #[test]
    fn yongshen_weak_and_strong() {
        let weak = compute_yongshen(Stem::from_name("戊").unwrap(), "偏弱", "冬");
        assert_eq!(weak.favorable_elements, ["火", "土"]);
        assert_eq!(weak.unfavorable_elements, ["金", "水", "木"]);
        assert_eq!(weak.primary_element.as_deref(), Some("火"));
        assert_eq!(weak.tiaohou_element.as_deref(), Some("火"));

        let strong = compute_yongshen(Stem::from_name("甲").unwrap(), "偏旺", "夏");
        assert_eq!(strong.favorable_elements, ["火", "土", "金"]);
        assert_eq!(strong.unfavorable_elements, ["水", "木"]);
        assert_eq!(strong.tiaohou_element.as_deref(), Some("水"));

        let balanced = compute_yongshen(Stem::from_name("甲").unwrap(), "中和", "春");
        assert!(balanced.favorable_elements.is_empty());
        assert!(balanced.primary_element.is_none());
        assert!(balanced.tiaohou_element.is_none());
    }
}
