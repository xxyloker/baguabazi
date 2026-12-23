//! 常用神煞查表。
//!
//! 说明：
//! - 神煞流派众多，本模块收录比较通行的一套规则，并在 `basis` 中注明取法。
//! - 天乙贵人采用“甲戊庚牛羊、乙己鼠猴乡、丙丁猪鸡位、壬癸兔蛇藏、辛逢马虎”一系。
//! - 羊刃只论阳干（甲卯、丙戊午、庚酉、壬子）。
//! - 规则可通过修改本文件扩展；后续可迁移到数据库配置。

use crate::ganzhi::*;
use serde::{Deserialize, Serialize};

pub const PILLAR_TARGETS: [&str; 4] = ["年柱", "月柱", "日柱", "时柱"];
pub const BRANCH_TARGETS: [&str; 4] = ["年支", "月支", "日支", "时支"];
pub const STEM_TARGETS: [&str; 4] = ["年干", "月干", "日干", "时干"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShenShaHit {
    pub name: String,
    /// 命中的位置，如“年支”“月干”“日柱”。
    pub target: String,
    /// 命中的干支值。
    pub value: String,
    /// 查法说明，如“以日干查”“以年支查”。
    pub basis: String,
    /// 白话说明。
    #[serde(default)]
    pub plain: String,
    /// 查法与命中位置依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

fn shensha_plain(name: &str) -> &'static str {
    match name {
        "天乙贵人" => "传统上视为容易遇到帮助与转机的贵人星，重点仍在主动经营关系。",
        "文昌贵人" => "常用来象征学习、写作与表达方面的助力，适合持续积累专业能力。",
        "禄神" => "常用来象征资源、自立与稳定收入，提醒把能力落到具体积累上。",
        "羊刃" => "象征行动力、决断和冲劲，用得好是执行力，用过头则容易急躁。",
        "金舆" => "常用来象征交通、环境与资源上的助力，可理解为外在条件的便利。",
        "太极贵人" => "常用来象征悟性、思考与接触传统文化的兴趣，宜结合全局参考。",
        "驿马" => "常用来象征迁移、出行和环境变化，面对变动时先稳住节奏。",
        "桃花" => "常用来象征人缘、吸引力与社交机会，关系里仍需边界和真诚。",
        "将星" => "常用来象征组织力、担当与主导机会，适合在团队中承担责任。",
        "华盖" => "常用来象征独立思考、艺术或专业钻研，也可能带来独处需求。",
        "劫煞" => "常用来提示竞争、突发消耗或压力，宜提前留余量、做风险准备。",
        "亡神" => "常用来提示精力分散或思虑过多，注意休息与信息取舍。",
        "天德贵人" => "传统上视为温和的助力与包容之象，重点在待人宽厚、积累信誉。",
        "月德贵人" => "传统上视为缓和矛盾、带来助缘之象，遇事先稳情绪再处理。",
        "天医" => "常用来象征恢复、调养与健康意识，只作息与压力管理参考，不作医疗诊断。",
        "孤辰" => "常用来象征独立、独处或自我空间需求，适度独处与沟通可以平衡。",
        "寡宿" => "常用来象征独处倾向与内心边界，重要关系里多表达真实需求。",
        "红鸾" => "常用来象征关系、喜庆与社交机会，具体仍看个人选择与经营。",
        "天喜" => "常用来象征轻松、喜悦与庆祝场合，可理解为关系中的暖色调。",
        "魁罡" => "常用来象征果断、主见与担当，也提醒避免过于刚硬。",
        "空亡" => "常用来提示所在领域容易有落差或反复，宜务实评估、留有余地。",
        _ => "神煞多作辅助象意，适合结合全局、格局与喜忌一起参考。",
    }
}

fn add_hit(hits: &mut Vec<ShenShaHit>, name: &str, target: &str, value: &str, basis: &str) {
    let duplicate = hits
        .iter()
        .any(|h| h.name == name && h.target == target && h.value == value && h.basis == basis);
    if !duplicate {
        hits.push(ShenShaHit {
            name: name.to_string(),
            target: target.to_string(),
            value: value.to_string(),
            basis: basis.to_string(),
            plain: shensha_plain(name).to_string(),
            evidence: vec![
                format!("命中位置：{target}{value}"),
                format!("查法：{basis}"),
            ],
        });
    }
}

fn branch_hit(
    hits: &mut Vec<ShenShaHit>,
    name: &str,
    target: Branch,
    basis: &str,
    branches: &[Branch; 4],
) {
    for (i, b) in branches.iter().enumerate() {
        if *b == target {
            add_hit(hits, name, BRANCH_TARGETS[i], b.name(), basis);
        }
    }
}

fn stem_hit(hits: &mut Vec<ShenShaHit>, name: &str, target: Stem, basis: &str, stems: &[Stem; 4]) {
    for (i, s) in stems.iter().enumerate() {
        if *s == target {
            add_hit(hits, name, STEM_TARGETS[i], s.name(), basis);
        }
    }
}

/// 三合局分组（按地支 % 4）：
/// 0 = 申子辰，1 = 巳酉丑，2 = 寅午戌，3 = 亥卯未。
fn trine_group(branch: Branch) -> usize {
    branch.0 as usize % 4
}

fn tian_yi_targets(stem: Stem) -> &'static [Branch] {
    match stem.0 {
        0 | 4 | 6 => &[Branch(1), Branch(7)], // 甲戊庚：丑未
        1 | 5 => &[Branch(0), Branch(8)],     // 乙己：子申
        2 | 3 => &[Branch(11), Branch(9)],    // 丙丁：亥酉
        8 | 9 => &[Branch(3), Branch(5)],     // 壬癸：卯巳
        7 => &[Branch(6), Branch(2)],         // 辛：午寅
        _ => &[],
    }
}

fn wen_chang_target(stem: Stem) -> Branch {
    match stem.0 {
        0 => Branch(5),  // 甲巳
        1 => Branch(6),  // 乙午
        2 => Branch(8),  // 丙申
        3 => Branch(9),  // 丁酉
        4 => Branch(8),  // 戊申
        5 => Branch(9),  // 己酉
        6 => Branch(11), // 庚亥
        7 => Branch(0),  // 辛子
        8 => Branch(2),  // 壬寅
        _ => Branch(3),  // 癸卯
    }
}

fn lu_shen_target(stem: Stem) -> Branch {
    match stem.0 {
        0 => Branch(2),     // 甲寅
        1 => Branch(3),     // 乙卯
        2 | 4 => Branch(5), // 丙戊巳
        3 | 5 => Branch(6), // 丁己午
        6 => Branch(8),     // 庚申
        7 => Branch(9),     // 辛酉
        8 => Branch(11),    // 壬亥
        _ => Branch(0),     // 癸子
    }
}

pub(crate) fn yang_ren_target(stem: Stem) -> Option<Branch> {
    match stem.0 {
        0 => Some(Branch(3)),     // 甲卯
        2 | 4 => Some(Branch(6)), // 丙戊午
        6 => Some(Branch(9)),     // 庚酉
        8 => Some(Branch(0)),     // 壬子
        _ => None,
    }
}

fn jin_yu_target(stem: Stem) -> Branch {
    match stem.0 {
        0 => Branch(4),     // 甲辰
        1 => Branch(5),     // 乙巳
        2 | 4 => Branch(7), // 丙戊未
        3 | 5 => Branch(8), // 丁己申
        6 => Branch(10),    // 庚戌
        7 => Branch(11),    // 辛亥
        8 => Branch(1),     // 壬丑
        _ => Branch(2),     // 癸寅
    }
}

fn tai_ji_targets(stem: Stem) -> &'static [Branch] {
    match stem.0 {
        0 | 1 => &[Branch(0), Branch(6)], // 甲乙：子午
        2 | 3 => &[Branch(3), Branch(9)], // 丙丁：卯酉
        4 | 5 => &[Branch(4), Branch(10), Branch(1), Branch(7)], // 戊己：辰戌丑未
        6 | 7 => &[Branch(2), Branch(11)], // 庚辛：寅亥
        _ => &[Branch(5), Branch(8)],     // 壬癸：巳申
    }
}

pub fn compute(pillars: &[GanZhi; 4]) -> Vec<ShenShaHit> {
    let mut hits = Vec::new();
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

    add_day_stem_shensha(&mut hits, pillars[2].stem, pillars[0].stem, &branches);
    add_trine_shensha(&mut hits, pillars[0].branch, pillars[2].branch, &branches);
    add_month_shensha(&mut hits, pillars[1].branch, &stems, &branches);
    add_year_shensha(&mut hits, pillars[0].branch, &branches);
    add_day_pillar_shensha(&mut hits, pillars, &branches);
    hits
}

fn add_day_stem_shensha(
    hits: &mut Vec<ShenShaHit>,
    day_stem: Stem,
    year_stem: Stem,
    branches: &[Branch; 4],
) {
    for target in tian_yi_targets(day_stem) {
        branch_hit(hits, "天乙贵人", *target, "以日干查", branches);
    }
    if year_stem != day_stem {
        for target in tian_yi_targets(year_stem) {
            branch_hit(hits, "天乙贵人", *target, "以年干查", branches);
        }
    }
    branch_hit(
        hits,
        "文昌贵人",
        wen_chang_target(day_stem),
        "以日干查",
        branches,
    );
    branch_hit(hits, "禄神", lu_shen_target(day_stem), "以日干查", branches);
    if let Some(target) = yang_ren_target(day_stem) {
        branch_hit(hits, "羊刃", target, "以日干查", branches);
    }
    branch_hit(hits, "金舆", jin_yu_target(day_stem), "以日干查", branches);
    for target in tai_ji_targets(day_stem) {
        branch_hit(hits, "太极贵人", *target, "以日干查", branches);
    }
}

fn add_trine_shensha(
    hits: &mut Vec<ShenShaHit>,
    year_branch: Branch,
    day_branch: Branch,
    branches: &[Branch; 4],
) {
    let yi_ma_targets: [Branch; 4] = [Branch(2), Branch(11), Branch(8), Branch(5)];
    let tao_hua_targets: [Branch; 4] = [Branch(9), Branch(6), Branch(3), Branch(0)];
    let jiang_xing_targets: [Branch; 4] = [Branch(0), Branch(9), Branch(6), Branch(3)];
    let hua_gai_targets: [Branch; 4] = [Branch(4), Branch(1), Branch(10), Branch(7)];
    let jie_sha_targets: [Branch; 4] = [Branch(5), Branch(2), Branch(11), Branch(8)];
    let wang_shen_targets: [Branch; 4] = [Branch(11), Branch(8), Branch(5), Branch(2)];

    for (basis, reference) in [("以年支查", year_branch), ("以日支查", day_branch)] {
        let group = trine_group(reference);
        branch_hit(hits, "驿马", yi_ma_targets[group], basis, branches);
        branch_hit(hits, "桃花", tao_hua_targets[group], basis, branches);
        branch_hit(hits, "将星", jiang_xing_targets[group], basis, branches);
        branch_hit(hits, "华盖", hua_gai_targets[group], basis, branches);
        branch_hit(hits, "劫煞", jie_sha_targets[group], basis, branches);
        branch_hit(hits, "亡神", wang_shen_targets[group], basis, branches);
    }
}

fn add_month_shensha(
    hits: &mut Vec<ShenShaHit>,
    month_branch: Branch,
    stems: &[Stem; 4],
    branches: &[Branch; 4],
) {
    let (tian_de_stem, tian_de_branch): (Option<Stem>, Option<Branch>) = match month_branch.0 {
        2 => (Some(Stem(3)), None),    // 寅月丁
        3 => (None, Some(Branch(8))),  // 卯月申
        4 => (Some(Stem(8)), None),    // 辰月壬
        5 => (Some(Stem(7)), None),    // 巳月辛
        6 => (None, Some(Branch(11))), // 午月亥
        7 => (Some(Stem(0)), None),    // 未月甲
        8 => (Some(Stem(9)), None),    // 申月癸
        9 => (None, Some(Branch(2))),  // 酉月寅
        10 => (Some(Stem(2)), None),   // 戌月丙
        11 => (Some(Stem(1)), None),   // 亥月乙
        0 => (None, Some(Branch(5))),  // 子月巳
        _ => (Some(Stem(6)), None),    // 丑月庚
    };
    if let Some(stem) = tian_de_stem {
        stem_hit(hits, "天德贵人", stem, "以月支查", stems);
    }
    if let Some(branch) = tian_de_branch {
        branch_hit(hits, "天德贵人", branch, "以月支查", branches);
    }

    // 月德：申子辰→壬，巳酉丑→庚，寅午戌→丙，亥卯未→甲
    let yue_de_stems: [Stem; 4] = [Stem(8), Stem(6), Stem(2), Stem(0)];
    stem_hit(
        hits,
        "月德贵人",
        yue_de_stems[trine_group(month_branch)],
        "以月支查",
        stems,
    );

    // 天医：月支前一位
    branch_hit(
        hits,
        "天医",
        Branch((month_branch.0 + 11) % 12),
        "以月支查",
        branches,
    );
}

fn add_year_shensha(hits: &mut Vec<ShenShaHit>, year_branch: Branch, branches: &[Branch; 4]) {
    let (gu_chen, gua_su) = match year_branch.0 {
        11 | 0 | 1 => (Branch(2), Branch(10)), // 亥子丑
        2..=4 => (Branch(5), Branch(1)),       // 寅卯辰
        5..=7 => (Branch(8), Branch(4)),       // 巳午未
        _ => (Branch(11), Branch(7)),          // 申酉戌
    };
    branch_hit(hits, "孤辰", gu_chen, "以年支查", branches);
    branch_hit(hits, "寡宿", gua_su, "以年支查", branches);

    let hong_luan = Branch((3 + 12 - year_branch.0 % 12) % 12);
    let tian_xi = Branch((hong_luan.0 + 6) % 12);
    branch_hit(hits, "红鸾", hong_luan, "以年支查", branches);
    branch_hit(hits, "天喜", tian_xi, "以年支查", branches);
}

fn add_day_pillar_shensha(
    hits: &mut Vec<ShenShaHit>,
    pillars: &[GanZhi; 4],
    branches: &[Branch; 4],
) {
    if matches!(
        pillars[2].name().as_str(),
        "庚辰" | "庚戌" | "壬辰" | "戊戌"
    ) {
        add_hit(hits, "魁罡", "日柱", &pillars[2].name(), "日柱专论");
    }

    let [kong1, kong2] = pillars[2].xun_kong();
    for target in [kong1, kong2] {
        branch_hit(hits, "空亡", target, "以日柱旬空查", branches);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gz(s: &str) -> GanZhi {
        GanZhi::from_name(s).unwrap()
    }

    fn names(hits: &[ShenShaHit]) -> Vec<&str> {
        let mut v: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    #[test]
    fn detects_common_shensha() {
        // 甲子年、丙寅月、甲子日、庚午时
        let pillars = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("庚午")];
        let hits = compute(&pillars);
        let n = names(&hits);
        // 甲日：文昌在巳（无），禄神在寅（月支寅有），天乙在丑未（无）
        assert!(n.contains(&"禄神"));
        // 日支子、年支子 → 申子辰组：桃花在酉（无）、将星在子（有）
        assert!(n.contains(&"将星"));
        // 甲子旬空戌亥，四支中无戌亥 → 无空亡
        assert!(!n.contains(&"空亡"));
    }

    #[test]
    fn detects_kui_gang_and_xunkong() {
        // 日柱庚辰为魁罡；庚辰属甲戌旬，旬空申酉（此处验魁罡）
        let pillars = [gz("庚辰"), gz("戊寅"), gz("庚辰"), gz("丁亥")];
        let hits = compute(&pillars);
        assert!(hits.iter().any(|h| h.name == "魁罡" && h.target == "日柱"));
        // 甲子日旬空戌亥
        let pillars2 = [gz("甲子"), gz("丙寅"), gz("甲子"), gz("乙亥")];
        let hits2 = compute(&pillars2);
        assert!(
            hits2
                .iter()
                .any(|h| h.name == "空亡" && h.target == "时支" && h.value == "亥")
        );
    }

    #[test]
    fn tian_yi_for_jia_and_geng() {
        let targets = tian_yi_targets(Stem::from_name("甲").unwrap());
        assert_eq!(targets, &[Branch(1), Branch(7)]);
        let targets_geng = tian_yi_targets(Stem::from_name("庚").unwrap());
        assert_eq!(targets_geng, &[Branch(1), Branch(7)]);
        let targets_xin = tian_yi_targets(Stem::from_name("辛").unwrap());
        assert_eq!(targets_xin, &[Branch(6), Branch(2)]);
    }
}
