//! 四柱之间的刑冲合害关系。

use crate::ganzhi::*;
use serde::{Deserialize, Serialize};

pub const PILLAR_LABELS: [&str; 4] = ["年", "月", "日", "时"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Relation {
    /// 关系类型：天干五合、天干相冲、地支六合、地支六冲、地支六害、三合、三会、三刑、相刑、自刑。
    pub kind: String,
    /// 可读描述。
    pub detail: String,
    /// 涉及的四柱下标（0=年，1=月，2=日，3=时）。
    pub positions: Vec<usize>,
    /// 涉及的天干（若有）。
    pub stems: Vec<String>,
    /// 涉及的地支（若有）。
    pub branches: Vec<String>,
    /// 传统合化/会方的结果五行（未判成化/成局条件）。
    pub result: Option<String>,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 关系细节与柱位依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

fn relation_plain(kind: &str) -> &'static str {
    match kind {
        "天干五合" => "两股力量有相互吸引、合作的倾向，但是否真正合化还要看条件和全局。",
        "天干相冲" => "观念或立场容易正面碰撞，沟通时先分清目标和情绪。",
        "地支六合" => "两个宫位之间容易形成连接或牵绊，合作与关系议题更突出。",
        "地支六冲" => "对应领域容易出现变动、迁移或拉扯，先稳住节奏再调整。",
        "地支六害" => "关系里容易有隐性摩擦或误会，重要约定尽量说清楚。",
        "三合" | "三会" => "多方力量汇聚成一股合力，相关主题更容易集中显现。",
        "三刑" | "相刑" | "自刑" => "内在或人际容易出现反复纠结和摩擦，宜用规则和沟通化解。",
        _ => "这组干支之间存在互动，具体影响需要结合全局喜忌参考。",
    }
}

fn first_position(branches: &[Branch; 4], target: Branch) -> Option<usize> {
    branches.iter().position(|b| *b == target)
}

fn triplet_positions(branches: &[Branch; 4], set: [u8; 3]) -> Option<Vec<usize>> {
    let mut positions = Vec::with_capacity(3);
    for raw in set {
        let target = Branch(raw);
        let pos = first_position(branches, target)?;
        if positions.contains(&pos) {
            return None;
        }
        positions.push(pos);
    }
    positions.sort_unstable();
    Some(positions)
}

pub fn analyze(pillars: &[GanZhi; 4]) -> Vec<Relation> {
    let mut out: Vec<Relation> = Vec::new();
    let stems = [
        pillars[0].stem,
        pillars[1].stem,
        pillars[2].stem,
        pillars[3].stem,
    ];
    let branches = [
        pillars[0].branch,
        pillars[1].branch,
        pillars[2].branch,
        pillars[3].branch,
    ];

    analyze_stem_relations(&stems, &mut out);
    analyze_branch_pairs(&branches, &mut out);
    analyze_branch_combinations(&branches, &mut out);
    analyze_three_punishments(&branches, &mut out);
    analyze_zi_mao_punishment(&branches, &mut out);
    analyze_self_punishments(&branches, &mut out);
    for relation in &mut out {
        relation.plain = relation_plain(&relation.kind).to_string();
        let positions = relation
            .positions
            .iter()
            .map(|index| PILLAR_LABELS[*index].to_string())
            .collect::<Vec<_>>()
            .join("、");
        relation.evidence = vec![relation.detail.clone(), format!("涉及柱位：{positions}")];
    }
    out
}

fn analyze_stem_relations(stems: &[Stem; 4], out: &mut Vec<Relation>) {
    for i in 0..4 {
        for j in (i + 1)..4 {
            if let Some(wx) = stem_combine(stems[i], stems[j]) {
                out.push(Relation {
                    kind: "天干五合".to_string(),
                    detail: format!(
                        "{}干{}与{}干{}相合（传统化{}，化气条件未判）",
                        PILLAR_LABELS[i],
                        stems[i],
                        PILLAR_LABELS[j],
                        stems[j],
                        wx.name()
                    ),
                    positions: vec![i, j],
                    stems: vec![stems[i].name().to_string(), stems[j].name().to_string()],
                    branches: vec![],
                    result: Some(format!("{}合", wx.name())),
                    ..Default::default()
                });
            }
            if stem_clash(stems[i], stems[j]) {
                out.push(Relation {
                    kind: "天干相冲".to_string(),
                    detail: format!(
                        "{}干{}与{}干{}相冲",
                        PILLAR_LABELS[i], stems[i], PILLAR_LABELS[j], stems[j]
                    ),
                    positions: vec![i, j],
                    stems: vec![stems[i].name().to_string(), stems[j].name().to_string()],
                    branches: vec![],
                    result: None,
                    ..Default::default()
                });
            }
        }
    }
}

fn push_branch_pair(
    out: &mut Vec<Relation>,
    kind: &str,
    suffix: &str,
    i: usize,
    j: usize,
    a: Branch,
    b: Branch,
) {
    out.push(Relation {
        kind: kind.to_string(),
        detail: format!(
            "{}支{}与{}支{}{}",
            PILLAR_LABELS[i], a, PILLAR_LABELS[j], b, suffix
        ),
        positions: vec![i, j],
        stems: vec![],
        branches: vec![a.name().to_string(), b.name().to_string()],
        result: None,
        ..Default::default()
    });
}

fn analyze_branch_pairs(branches: &[Branch; 4], out: &mut Vec<Relation>) {
    for i in 0..4 {
        for j in (i + 1)..4 {
            let (a, b) = (branches[i], branches[j]);
            if branch_liu_he(a, b) {
                push_branch_pair(out, "地支六合", "六合", i, j, a, b);
            }
            if branch_liu_chong(a, b) {
                push_branch_pair(out, "地支六冲", "相冲", i, j, a, b);
            }
            if branch_liu_hai(a, b) {
                push_branch_pair(out, "地支六害", "相害", i, j, a, b);
            }
        }
    }
}

fn push_triplet_relation(
    out: &mut Vec<Relation>,
    kind: &str,
    set: [u8; 3],
    branches: &[Branch; 4],
    detail_suffix: &str,
    result: String,
) {
    let Some(positions) = triplet_positions(branches, set) else {
        return;
    };
    let names: Vec<String> = set
        .iter()
        .map(|raw| Branch(*raw).name().to_string())
        .collect();
    out.push(Relation {
        kind: kind.to_string(),
        detail: format!("{}{}", names.join(""), detail_suffix),
        positions,
        stems: vec![],
        branches: names,
        result: Some(result),
        ..Default::default()
    });
}

fn analyze_branch_combinations(branches: &[Branch; 4], out: &mut Vec<Relation>) {
    for (set, wx) in SAN_HE {
        push_triplet_relation(
            out,
            "三合",
            set,
            branches,
            &format!("三合{}局（成局条件未判）", wx.name()),
            format!("{}局", wx.name()),
        );
    }
    for (set, wx) in SAN_HUI {
        push_triplet_relation(
            out,
            "三会",
            set,
            branches,
            &format!("三会{}方（成方条件未判）", wx.name()),
            format!("{}方", wx.name()),
        );
    }
}

fn analyze_three_punishments(branches: &[Branch; 4], out: &mut Vec<Relation>) {
    for (label, set) in [("寅巳申", [2u8, 5, 8]), ("丑戌未", [1, 10, 7])] {
        if let Some(positions) = triplet_positions(branches, set) {
            let names: Vec<String> = set
                .iter()
                .map(|raw| Branch(*raw).name().to_string())
                .collect();
            out.push(Relation {
                kind: "三刑".to_string(),
                detail: format!("{label}三刑"),
                positions,
                stems: vec![],
                branches: names,
                result: Some(format!("{label}三刑")),
                ..Default::default()
            });
        } else {
            analyze_partial_punishments(out, branches, label, set);
        }
    }
}

fn analyze_partial_punishments(
    out: &mut Vec<Relation>,
    branches: &[Branch; 4],
    label: &str,
    set: [u8; 3],
) {
    for i in 0..3 {
        for j in (i + 1)..3 {
            let targets = [set[i], set[j]];
            let (Some(pi), Some(pj)) = (
                first_position(branches, Branch(targets[0])),
                first_position(branches, Branch(targets[1])),
            ) else {
                continue;
            };
            out.push(Relation {
                kind: "相刑".to_string(),
                detail: format!(
                    "{}支{}与{}支{}相刑（{}三刑之一）",
                    PILLAR_LABELS[pi],
                    Branch(targets[0]),
                    PILLAR_LABELS[pj],
                    Branch(targets[1]),
                    label
                ),
                positions: vec![pi.min(pj), pi.max(pj)],
                stems: vec![],
                branches: vec![
                    Branch(targets[0]).name().to_string(),
                    Branch(targets[1]).name().to_string(),
                ],
                result: Some(format!("{label}三刑")),
                ..Default::default()
            });
        }
    }
}

fn analyze_zi_mao_punishment(branches: &[Branch; 4], out: &mut Vec<Relation>) {
    let (Some(pi), Some(pj)) = (
        first_position(branches, Branch(0)),
        first_position(branches, Branch(3)),
    ) else {
        return;
    };
    out.push(Relation {
        kind: "相刑".to_string(),
        detail: format!(
            "{}支子与{}支卯相刑（无礼之刑）",
            PILLAR_LABELS[pi], PILLAR_LABELS[pj]
        ),
        positions: vec![pi.min(pj), pi.max(pj)],
        stems: vec![],
        branches: vec!["子".to_string(), "卯".to_string()],
        result: Some("子卯相刑".to_string()),
        ..Default::default()
    });
}

fn analyze_self_punishments(branches: &[Branch; 4], out: &mut Vec<Relation>) {
    for raw in [4u8, 6, 9, 11] {
        let positions: Vec<usize> = branches
            .iter()
            .enumerate()
            .filter_map(|(i, b)| if b.0 == raw { Some(i) } else { None })
            .collect();
        if positions.len() >= 2 {
            out.push(Relation {
                kind: "自刑".to_string(),
                detail: format!("{}支{}自刑", PILLAR_LABELS[positions[0]], Branch(raw)),
                positions,
                stems: vec![],
                branches: vec![Branch(raw).name().to_string()],
                result: None,
                ..Default::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gz(s: &str) -> GanZhi {
        GanZhi::from_name(s).unwrap()
    }

    #[test]
    fn detects_liu_chong_and_san_he() {
        let pillars = [gz("甲子"), gz("丙寅"), gz("戊辰"), gz("庚申")];
        let rels = analyze(&pillars);
        assert!(
            rels.iter()
                .any(|r| r.kind == "三合" && r.result.as_deref() == Some("水局"))
        );
        assert!(rels.iter().any(|r| r.kind == "地支六冲"));
    }

    #[test]
    fn detects_stem_combine() {
        let pillars = [gz("甲子"), gz("己丑"), gz("丙寅"), gz("丁卯")];
        let rels = analyze(&pillars);
        assert!(
            rels.iter()
                .any(|r| r.kind == "天干五合" && r.result.as_deref() == Some("土合"))
        );
    }

    #[test]
    fn detects_self_punishment() {
        let pillars = [gz("甲辰"), gz("丙辰"), gz("戊午"), gz("庚午")];
        let rels = analyze(&pillars);
        assert_eq!(rels.iter().filter(|r| r.kind == "自刑").count(), 2);
    }
}
