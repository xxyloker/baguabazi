//! 十神匹配与证据格式化公共逻辑。
//!
//! 七杀格分析与通用格局提示都需要按十神收集“透干 + 藏干”命中，
//! 并按根气与藏干权重给出 有力 / 有气 / 微弱 / 无 档位；此处统一实现，避免两处漂移。

use crate::ganzhi::*;

pub(crate) const PILLAR_NAMES: [&str; 4] = ["年", "月", "日", "时"];
pub(crate) const WEIGHT_THRESHOLD: u32 = 60;

#[derive(Clone, Debug, Default)]
pub(crate) struct Matches {
    pub(crate) visible: Vec<(usize, Stem)>,
    pub(crate) hidden: Vec<(usize, Branch, HiddenStem)>,
}

impl Matches {
    pub(crate) fn any(&self) -> bool {
        !self.visible.is_empty() || !self.hidden.is_empty()
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self.any()
    }

    pub(crate) fn transparent(&self) -> bool {
        !self.visible.is_empty()
    }

    pub(crate) fn hidden_weight(&self) -> u32 {
        self.hidden
            .iter()
            .map(|(_, _, hidden)| hidden.weight as u32)
            .sum()
    }

    pub(crate) fn has_main_root(&self) -> bool {
        self.hidden
            .iter()
            .any(|(_, _, hidden)| hidden.role == "本气")
    }

    pub(crate) fn level(&self) -> &'static str {
        level_for(
            self.transparent(),
            self.has_main_root(),
            self.hidden_weight(),
        )
    }

    pub(crate) fn evidence(&self, day_stem: Stem) -> Vec<String> {
        let mut out = Vec::new();
        for (index, stem) in &self.visible {
            out.push(format!(
                "{}干{}({})",
                PILLAR_NAMES[*index],
                stem,
                ten_god(day_stem, *stem).name()
            ));
        }
        for (index, branch, hidden) in &self.hidden {
            out.push(format!(
                "{}支{}{}藏{}({})",
                PILLAR_NAMES[*index],
                branch,
                hidden.role,
                hidden.stem,
                ten_god(day_stem, hidden.stem).name()
            ));
        }
        out
    }
}

fn level_for(transparent: bool, has_main_root: bool, hidden_weight: u32) -> &'static str {
    if transparent && (has_main_root || hidden_weight >= WEIGHT_THRESHOLD) {
        "有力"
    } else if transparent || hidden_weight >= WEIGHT_THRESHOLD {
        "有气"
    } else if hidden_weight > 0 {
        "微弱"
    } else {
        "无"
    }
}

/// 按十神谓词收集四柱命中：年/月/时干计入透干，所有地支藏干计入 hidden。
pub(crate) fn hits<F>(gzs: &[GanZhi; 4], day_stem: Stem, predicate: F) -> Matches
where
    F: Fn(TenGod) -> bool,
{
    let mut result = Matches::default();
    for (index, gz) in gzs.iter().enumerate() {
        if index != 2 && predicate(ten_god(day_stem, gz.stem)) {
            result.visible.push((index, gz.stem));
        }
        for hidden in hidden_stems(gz.branch) {
            if predicate(ten_god(day_stem, hidden.stem)) {
                result.hidden.push((index, gz.branch, *hidden));
            }
        }
    }
    result
}
