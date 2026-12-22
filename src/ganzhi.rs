//! 干支基础查表：天干、地支、五行、阴阳、藏干、十神、纳音、十二长生、空亡。
//!
//! 这里的数据都是传统命理中的固定表，不依赖任何历法库。

use std::fmt;

pub const STEMS: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
pub const BRANCHES: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];

/// 五行。按相生顺序排列：木 → 火 → 土 → 金 → 水 → 木。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WuXing {
    Wood,
    Fire,
    Earth,
    Metal,
    Water,
}

impl WuXing {
    pub const ALL: [WuXing; 5] = [
        WuXing::Wood,
        WuXing::Fire,
        WuXing::Earth,
        WuXing::Metal,
        WuXing::Water,
    ];

    pub fn name(self) -> &'static str {
        match self {
            WuXing::Wood => "木",
            WuXing::Fire => "火",
            WuXing::Earth => "土",
            WuXing::Metal => "金",
            WuXing::Water => "水",
        }
    }

    pub fn index(self) -> usize {
        match self {
            WuXing::Wood => 0,
            WuXing::Fire => 1,
            WuXing::Earth => 2,
            WuXing::Metal => 3,
            WuXing::Water => 4,
        }
    }

    /// 我生者。
    pub fn generates(self, other: WuXing) -> bool {
        other.index() == (self.index() + 1) % 5
    }

    /// 我克者。
    pub fn controls(self, other: WuXing) -> bool {
        other.index() == (self.index() + 2) % 5
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.name() == s)
    }

    /// 生我者（印星）。
    pub fn generated_by(self) -> WuXing {
        WuXing::ALL[(self.index() + 4) % 5]
    }

    /// 我生者（食伤）。
    pub fn generated(self) -> WuXing {
        WuXing::ALL[(self.index() + 1) % 5]
    }

    /// 我克者（财星）。
    pub fn controlled(self) -> WuXing {
        WuXing::ALL[(self.index() + 2) % 5]
    }

    /// 克我者（官杀）。
    pub fn controller(self) -> WuXing {
        WuXing::ALL[(self.index() + 3) % 5]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YinYang {
    Yang,
    Yin,
}

impl YinYang {
    pub fn name(self) -> &'static str {
        match self {
            YinYang::Yang => "阳",
            YinYang::Yin => "阴",
        }
    }
}

/// 天干，0..=9 对应 甲..癸。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Stem(pub u8);

impl Stem {
    pub fn new(index: usize) -> Self {
        Stem((index % 10) as u8)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        STEMS.iter().position(|s| *s == name).map(|i| Stem(i as u8))
    }

    pub fn name(self) -> &'static str {
        STEMS[self.0 as usize]
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// 甲乙木、丙丁火、戊己土、庚辛金、壬癸水。
    pub fn wuxing(self) -> WuXing {
        match self.0 / 2 {
            0 => WuXing::Wood,
            1 => WuXing::Fire,
            2 => WuXing::Earth,
            3 => WuXing::Metal,
            _ => WuXing::Water,
        }
    }

    /// 甲丙戊庚壬为阳，乙丁己辛癸为阴。
    pub fn yin_yang(self) -> YinYang {
        if self.0.is_multiple_of(2) {
            YinYang::Yang
        } else {
            YinYang::Yin
        }
    }
}

impl fmt::Display for Stem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// 地支，0..=11 对应 子..亥。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Branch(pub u8);

impl Branch {
    pub fn new(index: usize) -> Self {
        Branch((index % 12) as u8)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        BRANCHES
            .iter()
            .position(|s| *s == name)
            .map(|i| Branch(i as u8))
    }

    pub fn name(self) -> &'static str {
        BRANCHES[self.0 as usize]
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// 子水、丑土、寅木、卯木、辰土、巳火、午火、未土、申金、酉金、戌土、亥水。
    pub fn wuxing(self) -> WuXing {
        match self.0 {
            0 | 11 => WuXing::Water,
            1 | 4 | 7 | 10 => WuXing::Earth,
            2 | 3 => WuXing::Wood,
            5 | 6 => WuXing::Fire,
            _ => WuXing::Metal,
        }
    }

    /// 子寅辰午申戌为阳，丑卯巳未酉亥为阴。
    pub fn yin_yang(self) -> YinYang {
        if self.0.is_multiple_of(2) {
            YinYang::Yang
        } else {
            YinYang::Yin
        }
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// 藏干信息。权重是本项目采用的参考比例（本气/中气/余气），可按流派调整。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenStem {
    pub stem: Stem,
    pub weight: u8,
    pub role: &'static str,
}

const fn hs(stem: u8, weight: u8, role: &'static str) -> HiddenStem {
    HiddenStem {
        stem: Stem(stem),
        weight,
        role,
    }
}

const HIDDEN_ZI: [HiddenStem; 1] = [hs(9, 100, "本气")];
const HIDDEN_CHOU: [HiddenStem; 3] = [hs(5, 60, "本气"), hs(9, 30, "中气"), hs(7, 10, "余气")];
const HIDDEN_YIN: [HiddenStem; 3] = [hs(0, 60, "本气"), hs(2, 30, "中气"), hs(4, 10, "余气")];
const HIDDEN_MAO: [HiddenStem; 1] = [hs(1, 100, "本气")];
const HIDDEN_CHEN: [HiddenStem; 3] = [hs(4, 60, "本气"), hs(1, 30, "中气"), hs(9, 10, "余气")];
const HIDDEN_SI: [HiddenStem; 3] = [hs(2, 60, "本气"), hs(6, 30, "中气"), hs(4, 10, "余气")];
const HIDDEN_WU: [HiddenStem; 2] = [hs(3, 70, "本气"), hs(5, 30, "中气")];
const HIDDEN_WEI: [HiddenStem; 3] = [hs(5, 60, "本气"), hs(3, 30, "中气"), hs(1, 10, "余气")];
const HIDDEN_SHEN: [HiddenStem; 3] = [hs(6, 60, "本气"), hs(8, 30, "中气"), hs(4, 10, "余气")];
const HIDDEN_YOU: [HiddenStem; 1] = [hs(7, 100, "本气")];
const HIDDEN_XU: [HiddenStem; 3] = [hs(4, 60, "本气"), hs(7, 30, "中气"), hs(3, 10, "余气")];
const HIDDEN_HAI: [HiddenStem; 2] = [hs(8, 70, "本气"), hs(0, 30, "中气")];

/// 地支藏干，按本气、中气、余气排列。
pub fn hidden_stems(branch: Branch) -> &'static [HiddenStem] {
    match branch.0 {
        0 => &HIDDEN_ZI,   // 子：癸
        1 => &HIDDEN_CHOU, // 丑：己癸辛
        2 => &HIDDEN_YIN,  // 寅：甲丙戊
        3 => &HIDDEN_MAO,  // 卯：乙
        4 => &HIDDEN_CHEN, // 辰：戊乙癸
        5 => &HIDDEN_SI,   // 巳：丙庚戊
        6 => &HIDDEN_WU,   // 午：丁己
        7 => &HIDDEN_WEI,  // 未：己丁乙
        8 => &HIDDEN_SHEN, // 申：庚壬戊
        9 => &HIDDEN_YOU,  // 酉：辛
        10 => &HIDDEN_XU,  // 戌：戊辛丁
        11 => &HIDDEN_HAI, // 亥：壬甲
        _ => &[],
    }
}

/// 十神。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TenGod {
    BiJian,
    JieCai,
    ShiShen,
    ShangGuan,
    PianCai,
    ZhengCai,
    QiSha,
    ZhengGuan,
    PianYin,
    ZhengYin,
}

impl TenGod {
    pub const ALL: [TenGod; 10] = [
        TenGod::BiJian,
        TenGod::JieCai,
        TenGod::ShiShen,
        TenGod::ShangGuan,
        TenGod::PianCai,
        TenGod::ZhengCai,
        TenGod::QiSha,
        TenGod::ZhengGuan,
        TenGod::PianYin,
        TenGod::ZhengYin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TenGod::BiJian => "比肩",
            TenGod::JieCai => "劫财",
            TenGod::ShiShen => "食神",
            TenGod::ShangGuan => "伤官",
            TenGod::PianCai => "偏财",
            TenGod::ZhengCai => "正财",
            TenGod::QiSha => "七杀",
            TenGod::ZhengGuan => "正官",
            TenGod::PianYin => "偏印",
            TenGod::ZhengYin => "正印",
        }
    }
}

/// 以日干为“我”，求另一天干的十神。
pub fn ten_god(day_stem: Stem, other: Stem) -> TenGod {
    let me = day_stem.wuxing();
    let it = other.wuxing();
    let same = day_stem.yin_yang() == other.yin_yang();

    if me == it {
        if same { TenGod::BiJian } else { TenGod::JieCai }
    } else if me.generates(it) {
        if same {
            TenGod::ShiShen
        } else {
            TenGod::ShangGuan
        }
    } else if me.controls(it) {
        if same {
            TenGod::PianCai
        } else {
            TenGod::ZhengCai
        }
    } else if it.controls(me) {
        if same {
            TenGod::QiSha
        } else {
            TenGod::ZhengGuan
        }
    } else if it.generates(me) {
        if same {
            TenGod::PianYin
        } else {
            TenGod::ZhengYin
        }
    } else {
        // 五行关系穷尽，理论上不可达。
        unreachable!("invalid wuxing relation")
    }
}

pub const LIFE_STAGES: [&str; 12] = [
    "长生", "沐浴", "冠带", "临官", "帝旺", "衰", "病", "死", "墓", "绝", "胎", "养",
];

/// 天干长生所在的地支：阳干顺行，阴干逆行。
fn chang_sheng_branch(stem: Stem) -> u8 {
    match stem.0 {
        0 => 11, // 甲长生在亥
        1 => 6,  // 乙长生在午
        2 => 2,  // 丙长生在寅
        3 => 9,  // 丁长生在酉
        4 => 2,  // 戊长生在寅
        5 => 9,  // 己长生在酉
        6 => 5,  // 庚长生在巳
        7 => 0,  // 辛长生在子
        8 => 8,  // 壬长生在申
        9 => 3,  // 癸长生在卯
        _ => 0,
    }
}

pub fn life_stage_index(day_stem: Stem, branch: Branch) -> usize {
    let start = chang_sheng_branch(day_stem) as i32;
    let b = branch.0 as i32;
    let offset = if day_stem.yin_yang() == YinYang::Yang {
        (b - start).rem_euclid(12)
    } else {
        (start - b).rem_euclid(12)
    };
    offset as usize
}

pub fn life_stage(day_stem: Stem, branch: Branch) -> &'static str {
    LIFE_STAGES[life_stage_index(day_stem, branch)]
}

/// 六十甲子纳音，每两组干支共用一个纳音。
const NAYIN: [&str; 30] = [
    "海中金",
    "炉中火",
    "大林木",
    "路旁土",
    "剑锋金",
    "山头火",
    "涧下水",
    "城头土",
    "白蜡金",
    "杨柳木",
    "泉中水",
    "屋上土",
    "霹雳火",
    "松柏木",
    "长流水",
    "沙中金",
    "山下火",
    "平地木",
    "壁上土",
    "金箔金",
    "覆灯火",
    "天河水",
    "大驿土",
    "钗钏金",
    "桑柘木",
    "大溪水",
    "沙中土",
    "天上火",
    "石榴木",
    "大海水",
];

/// 一组干支（天干地支阴阳属性相同才合法）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GanZhi {
    pub stem: Stem,
    pub branch: Branch,
}

impl GanZhi {
    pub fn new(stem: Stem, branch: Branch) -> Option<Self> {
        if stem.0 % 2 == branch.0 % 2 {
            Some(Self { stem, branch })
        } else {
            None
        }
    }

    /// 0..=59 对应 甲子..癸亥。
    pub fn from_index(index: usize) -> Self {
        let i = index % 60;
        Self {
            stem: Stem((i % 10) as u8),
            branch: Branch((i % 12) as u8),
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let chars: Vec<char> = name.chars().collect();
        if chars.len() != 2 {
            return None;
        }
        let stem = Stem::from_name(&chars[0].to_string())?;
        let branch = Branch::from_name(&chars[1].to_string())?;
        Self::new(stem, branch)
    }

    /// 在六十甲子中的序号。
    pub fn index(self) -> usize {
        (0..60)
            .find(|i| i % 10 == self.stem.0 as usize && i % 12 == self.branch.0 as usize)
            .expect("valid ganzhi must exist in 60 cycle")
    }

    pub fn name(self) -> String {
        format!("{}{}", self.stem.name(), self.branch.name())
    }

    pub fn nayin(self) -> &'static str {
        NAYIN[self.index() / 2]
    }

    /// 旬空（空亡）的两个地支。如甲子旬空戌亥、甲戌旬空申酉。
    pub fn xun_kong(self) -> [Branch; 2] {
        // 旬首地支 = (地支 - 天干) mod 12；该旬之前两位即为空亡。
        let xun_start = (self.branch.0 as i32 - self.stem.0 as i32).rem_euclid(12) as u8;
        [Branch((xun_start + 10) % 12), Branch((xun_start + 11) % 12)]
    }

    /// 是否阳干支（由年干阴阳定顺逆等）。
    pub fn is_yang(self) -> bool {
        self.stem.yin_yang() == YinYang::Yang
    }

    pub fn next(self, offset: i32) -> Self {
        Self::from_index(((self.index() as i32 + offset).rem_euclid(60)) as usize)
    }
}

impl fmt::Display for GanZhi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.stem, self.branch)
    }
}

/// 天干五合，返回合化五行。
pub fn stem_combine(a: Stem, b: Stem) -> Option<WuXing> {
    let (x, y) = if a.0 < b.0 { (a.0, b.0) } else { (b.0, a.0) };
    match (x, y) {
        (0, 5) => Some(WuXing::Earth), // 甲己合土
        (1, 6) => Some(WuXing::Metal), // 乙庚合金
        (2, 7) => Some(WuXing::Water), // 丙辛合水
        (3, 8) => Some(WuXing::Wood),  // 丁壬合木
        (4, 9) => Some(WuXing::Fire),  // 戊癸合火
        _ => None,
    }
}

/// 天干相冲（甲庚、乙辛、丙壬、丁癸）。
pub fn stem_clash(a: Stem, b: Stem) -> bool {
    a.0.abs_diff(b.0) == 6
}

/// 地支六合：子丑、寅亥、卯戌、辰酉、巳申、午未。
pub fn branch_liu_he(a: Branch, b: Branch) -> bool {
    matches!(
        (a.0.min(b.0), a.0.max(b.0)),
        (0, 1) | (2, 11) | (3, 10) | (4, 9) | (5, 8) | (6, 7)
    )
}

/// 地支六冲：子午、丑未、寅申、卯酉、辰戌、巳亥。
pub fn branch_liu_chong(a: Branch, b: Branch) -> bool {
    a.0.abs_diff(b.0) == 6
}

/// 地支六害：子未、丑午、寅巳、卯辰、申亥、酉戌。
pub fn branch_liu_hai(a: Branch, b: Branch) -> bool {
    matches!(
        (a.0.min(b.0), a.0.max(b.0)),
        (0, 7) | (1, 6) | (2, 5) | (3, 4) | (8, 11) | (9, 10)
    )
}

/// 三合局：返回（三支, 合化五行）。
pub const SAN_HE: [([u8; 3], WuXing); 4] = [
    ([8, 0, 4], WuXing::Water), // 申子辰
    ([11, 3, 7], WuXing::Wood), // 亥卯未
    ([2, 6, 10], WuXing::Fire), // 寅午戌
    ([5, 9, 1], WuXing::Metal), // 巳酉丑
];

/// 三会方：返回（三支, 会方五行）。
pub const SAN_HUI: [([u8; 3], WuXing); 4] = [
    ([2, 3, 4], WuXing::Wood),   // 寅卯辰
    ([5, 6, 7], WuXing::Fire),   // 巳午未
    ([8, 9, 10], WuXing::Metal), // 申酉戌
    ([11, 0, 1], WuXing::Water), // 亥子丑
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_branch_basics() {
        assert_eq!(Stem::from_name("甲"), Some(Stem(0)));
        assert_eq!(Branch::from_name("子"), Some(Branch(0)));
        assert_eq!(Stem(0).wuxing(), WuXing::Wood);
        assert_eq!(Stem(0).yin_yang(), YinYang::Yang);
        assert_eq!(Branch(0).wuxing(), WuXing::Water);
        assert_eq!(Branch(5).wuxing(), WuXing::Fire);
    }

    #[test]
    fn ganzhi_cycle_and_nayin() {
        assert_eq!(GanZhi::from_index(0).name(), "甲子");
        assert_eq!(GanZhi::from_index(59).name(), "癸亥");
        assert_eq!(GanZhi::from_name("己卯").unwrap().index(), 15);
        assert_eq!(GanZhi::from_index(0).nayin(), "海中金");
        assert_eq!(GanZhi::from_index(2).nayin(), "炉中火");
        assert_eq!(GanZhi::from_index(59).nayin(), "大海水");
        assert_eq!(GanZhi::from_index(0).nayin(), "海中金");
    }

    #[test]
    fn xun_kong_table() {
        assert_eq!(
            GanZhi::from_name("甲子")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["戌", "亥"]
        );
        assert_eq!(
            GanZhi::from_name("甲戌")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["申", "酉"]
        );
        assert_eq!(
            GanZhi::from_name("甲申")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["午", "未"]
        );
        assert_eq!(
            GanZhi::from_name("甲午")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["辰", "巳"]
        );
        assert_eq!(
            GanZhi::from_name("甲辰")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["寅", "卯"]
        );
        assert_eq!(
            GanZhi::from_name("甲寅")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["子", "丑"]
        );
        assert_eq!(
            GanZhi::from_name("癸亥")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["子", "丑"]
        );
        // 庚辰属甲戌旬，空申酉；癸酉属甲子旬，空戌亥
        assert_eq!(
            GanZhi::from_name("庚辰")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["申", "酉"]
        );
        assert_eq!(
            GanZhi::from_name("癸酉")
                .unwrap()
                .xun_kong()
                .map(Branch::name),
            ["戌", "亥"]
        );
    }

    #[test]
    fn ten_god_table_for_jia() {
        let day = Stem::from_name("甲").unwrap();
        let expected = [
            ("甲", "比肩"),
            ("乙", "劫财"),
            ("丙", "食神"),
            ("丁", "伤官"),
            ("戊", "偏财"),
            ("己", "正财"),
            ("庚", "七杀"),
            ("辛", "正官"),
            ("壬", "偏印"),
            ("癸", "正印"),
        ];
        for (other, god) in expected {
            assert_eq!(ten_god(day, Stem::from_name(other).unwrap()).name(), god);
        }
    }

    #[test]
    fn life_stage_table() {
        let jia = Stem::from_name("甲").unwrap();
        let yi = Stem::from_name("乙").unwrap();
        assert_eq!(life_stage(jia, Branch::from_name("亥").unwrap()), "长生");
        assert_eq!(life_stage(jia, Branch::from_name("卯").unwrap()), "帝旺");
        assert_eq!(life_stage(yi, Branch::from_name("午").unwrap()), "长生");
        assert_eq!(life_stage(yi, Branch::from_name("寅").unwrap()), "帝旺");
        assert_eq!(life_stage(jia, Branch::from_name("未").unwrap()), "墓");
    }

    #[test]
    fn hidden_stems_table() {
        let zi = hidden_stems(Branch::from_name("子").unwrap());
        assert_eq!(zi.len(), 1);
        assert_eq!(zi[0].stem.name(), "癸");
        let yin = hidden_stems(Branch::from_name("寅").unwrap());
        assert_eq!(
            yin.iter().map(|h| h.stem.name()).collect::<Vec<_>>(),
            ["甲", "丙", "戊"]
        );
        let wu = hidden_stems(Branch::from_name("午").unwrap());
        assert_eq!(
            wu.iter().map(|h| h.stem.name()).collect::<Vec<_>>(),
            ["丁", "己"]
        );
    }

    #[test]
    fn combine_clash_helpers() {
        assert_eq!(
            stem_combine(
                Stem::from_name("甲").unwrap(),
                Stem::from_name("己").unwrap()
            ),
            Some(WuXing::Earth)
        );
        assert!(stem_clash(
            Stem::from_name("甲").unwrap(),
            Stem::from_name("庚").unwrap()
        ));
        assert!(branch_liu_he(
            Branch::from_name("子").unwrap(),
            Branch::from_name("丑").unwrap()
        ));
        assert!(branch_liu_chong(
            Branch::from_name("子").unwrap(),
            Branch::from_name("午").unwrap()
        ));
        assert!(branch_liu_hai(
            Branch::from_name("子").unwrap(),
            Branch::from_name("未").unwrap()
        ));
    }
}
