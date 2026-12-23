//! 终端文本渲染。

use crate::bazi::Chart;
use crate::ganzhi::WuXing;
use crate::interpreter::{MatchedJudgment, group_by_category};
use std::collections::BTreeMap;
use std::fmt::Write;

fn display_width(s: &str) -> usize {
    s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

fn pad_right(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(width - w))
    }
}

pub fn chart_to_text(chart: &Chart) -> String {
    let mut out = String::new();
    write_header(&mut out, chart);
    write_pillars(&mut out, chart);
    write_day_master(&mut out, chart);
    write_geju_yongshen(&mut out, chart);
    write_qisha(&mut out, chart);
    write_pattern_analysis(&mut out, chart);
    write_wuxing_strength(&mut out, chart);
    write_relations(&mut out, chart);
    write_shensha(&mut out, chart);
    write_solar_terms(&mut out, chart);
    write_dayun(&mut out, chart);
    out
}

fn join_or_dash(items: &[String]) -> String {
    if items.is_empty() {
        "—".to_string()
    } else {
        items.join("、")
    }
}

fn write_header(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "出生时间：{}（北京时间）", chart.input.datetime);
    match chart.input.gender {
        Some(g) => {
            let _ = writeln!(out, "性别：{}", g.name());
        }
        None => {
            let _ = writeln!(out, "性别：未提供（不排大运）");
        }
    }
    let _ = writeln!(out, "换日规则：{}", chart.input.day_boundary.name());
    if chart.true_solar.enabled {
        let _ = writeln!(
            out,
            "时制：真太阳时（经度 {:.4}°E；总校正 {:+.1} 分钟，其中均时差 {:+.1} 分钟；校正后 {}）",
            chart.true_solar.longitude.unwrap_or(120.0),
            chart.true_solar.offset_minutes,
            chart.true_solar.equation_of_time_minutes,
            chart.true_solar.corrected_datetime
        );
    } else {
        let _ = writeln!(out, "时制：北京时间（未启用真太阳时校正）");
    }
    let _ = writeln!(out, "农历：{}", chart.lunar_date);
    let _ = writeln!(out);
}

fn write_pillars(out: &mut String, chart: &Chart) {
    let pillars = chart.pillars.list();
    let _ = writeln!(out, "== 四柱 ==");
    let _ = writeln!(
        out,
        "四柱：{}",
        pillars
            .iter()
            .map(|p| p.gan_zhi.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    for p in pillars {
        let hidden: Vec<String> = p
            .hidden_stems
            .iter()
            .map(|h| format!("{}({})", h.stem, h.ten_god))
            .collect();
        let _ = writeln!(
            out,
            "{}{}  天干{}({})  地支{}  藏干 {}  纳音{}  长生{}  旬空{}",
            pad_right(&p.label, 6),
            p.gan_zhi,
            p.stem,
            p.ten_god,
            p.branch,
            if hidden.is_empty() {
                "-".to_string()
            } else {
                hidden.join(" ")
            },
            p.nayin,
            p.life_stage,
            p.xun_kong.join("")
        );
    }
    let _ = writeln!(out);
}

fn write_day_master(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 日主 ==");
    let _ = writeln!(
        out,
        "{}（{}{}）",
        chart.day_master.stem, chart.day_master.yin_yang, chart.day_master.element
    );
    let _ = writeln!(out);
}

fn write_geju_yongshen(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 格局与用神（参考） ==");
    let _ = writeln!(
        out,
        "格局：{}（{}；{}）",
        chart.pattern.name, chart.pattern.ten_god, chart.pattern.method
    );
    let _ = writeln!(out, "依据：{}", chart.pattern.basis);
    let _ = writeln!(out, "说明：{}", chart.pattern.note);
    let _ = writeln!(
        out,
        "喜用参考：{} | 忌神参考：{} | 主用候选：{} | 调候：{}",
        join_or_dash(&chart.yongshen.favorable_elements),
        join_or_dash(&chart.yongshen.unfavorable_elements),
        chart.yongshen.primary_element.as_deref().unwrap_or("—"),
        chart.yongshen.tiaohou_element.as_deref().unwrap_or("—")
    );
    let _ = writeln!(out, "推导：{}", chart.yongshen.reasoning);
    let _ = writeln!(out, "说明：{}", chart.yongshen.note);
    let _ = writeln!(out);
}

fn write_qisha(out: &mut String, chart: &Chart) {
    let Some(qisha) = &chart.qisha else {
        return;
    };
    let _ = writeln!(out, "== 七杀制化（参考） ==");
    let _ = writeln!(out, "七杀位置：{}", join_or_dash(&qisha.qisha_positions));
    let _ = writeln!(
        out,
        "透干：{} | 官杀混杂：{}",
        if qisha.transparent { "是" } else { "否" },
        if qisha.official_mixed { "是" } else { "否" }
    );
    if qisha.candidates.is_empty() {
        let _ = writeln!(out, "制化候选：（无）");
    } else {
        let _ = writeln!(out, "制化候选：");
        for candidate in &qisha.candidates {
            let _ = writeln!(
                out,
                "  - {}（{}）：{}",
                candidate.method,
                candidate.level,
                candidate.evidence.join("；")
            );
            if let Some(note) = &candidate.note {
                let _ = writeln!(out, "    注意：{note}");
            }
        }
    }
    if qisha.risks.is_empty() {
        let _ = writeln!(out, "风险提示：（无明显提示）");
    } else {
        let _ = writeln!(out, "风险提示：");
        for item in &qisha.risks {
            let _ = writeln!(out, "  - {}：{}", item.label, item.evidence.join("；"));
        }
    }
    let _ = writeln!(out, "摘要：{}", qisha.summary);
    let _ = writeln!(out, "说明：{}", qisha.note);
    let _ = writeln!(out);
}

fn write_pattern_analysis(out: &mut String, chart: &Chart) {
    let Some(analysis) = &chart.pattern_analysis else {
        return;
    };
    let _ = writeln!(out, "== 格局成破提示（参考） ==");
    let _ = writeln!(out, "{}", analysis.summary);
    let _ = writeln!(out, "有利提示：");
    if analysis.supports.is_empty() {
        let _ = writeln!(out, "  （无）");
    } else {
        for item in &analysis.supports {
            let _ = writeln!(out, "  - {}：{}", item.label, item.evidence.join("；"));
            if let Some(note) = &item.note {
                let _ = writeln!(out, "    注意：{note}");
            }
        }
    }
    let _ = writeln!(out, "风险提示：");
    if analysis.risks.is_empty() {
        let _ = writeln!(out, "  （无）");
    } else {
        for item in &analysis.risks {
            let _ = writeln!(out, "  - {}：{}", item.label, item.evidence.join("；"));
            if let Some(note) = &item.note {
                let _ = writeln!(out, "    注意：{note}");
            }
        }
    }
    let _ = writeln!(out, "说明：{}", analysis.note);
    let _ = writeln!(out);
}

fn write_wuxing_strength(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 五行 ==");
    let mut score_parts = Vec::new();
    let mut count_parts = Vec::new();
    for wx in WuXing::ALL {
        let name = wx.name();
        let score = chart.wuxing.scores.get(name).copied().unwrap_or(0.0);
        let count = chart.wuxing.counts.get(name).copied().unwrap_or(0);
        score_parts.push(format!("{name} {score:.2}"));
        count_parts.push(format!("{name} {count}"));
    }
    let _ = writeln!(out, "力量：{}", score_parts.join(" | "));
    let _ = writeln!(out, "次数：{}", count_parts.join(" | "));
    let missing = if chart.wuxing.missing.is_empty() {
        "无".to_string()
    } else {
        chart.wuxing.missing.join("、")
    };
    let _ = writeln!(
        out,
        "缺失：{} | 最旺：{} | 最弱：{} | 季节：{}",
        missing, chart.wuxing.dominant, chart.wuxing.weakest, chart.wuxing.season
    );
    let _ = writeln!(out, "说明：{}", chart.wuxing.note);
    let _ = writeln!(out);

    let _ = writeln!(out, "== 旺衰粗评 ==");
    let _ = writeln!(
        out,
        "{}（评分 {:.2}；得令：{}；有根支：{}；天干帮扶：{}）",
        chart.strength.label,
        chart.strength.score,
        if chart.strength.de_ling { "是" } else { "否" },
        chart.strength.roots,
        chart.strength.supports
    );
    let _ = writeln!(out, "说明：{}", chart.strength.note);
    let _ = writeln!(out);
}

fn write_relations(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 刑冲合害 ==");
    if chart.relations.is_empty() {
        let _ = writeln!(out, "（无）");
    } else {
        for rel in &chart.relations {
            let _ = writeln!(out, "- {}：{}", rel.kind, rel.detail);
        }
    }
    let _ = writeln!(out);
}

fn write_shensha(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 神煞 ==");
    if chart.shensha.is_empty() {
        let _ = writeln!(out, "（无）");
    } else {
        let mut grouped: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for hit in &chart.shensha {
            grouped
                .entry(hit.name.as_str())
                .or_default()
                .push(format!("{}{}（{}）", hit.target, hit.value, hit.basis));
        }
        for (name, items) in grouped {
            let _ = writeln!(out, "{}：{}", name, items.join("、"));
        }
    }
    let _ = writeln!(out);
}

fn write_solar_terms(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 节气（{}） ==", chart.solar_terms.time_basis);
    let _ = writeln!(
        out,
        "上一节：{} {}",
        chart.solar_terms.prev_jie.name, chart.solar_terms.prev_jie.datetime
    );
    let _ = writeln!(
        out,
        "下一节：{} {}",
        chart.solar_terms.next_jie.name, chart.solar_terms.next_jie.datetime
    );
    let _ = writeln!(out, "本年立春：{}", chart.solar_terms.lichun.datetime);
    let _ = writeln!(out);
}

pub fn liunian_to_text(info: &crate::liunian::LiunianInfo) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "== 流年（{}） ==", info.year);
    let _ = writeln!(
        out,
        "流年干支：{} | 约 {} 岁 | 所在大运：{}{}",
        info.gan_zhi,
        info.age_approx,
        info.dayun_gan_zhi.as_deref().unwrap_or("—"),
        info.dayun_range
            .as_ref()
            .map(|range| format!("（{range}）"))
            .unwrap_or_default()
    );
    if info.relations.is_empty() {
        let _ = writeln!(out, "与日柱关系：无明显冲合");
    } else {
        let _ = writeln!(out, "与日柱关系：{}", info.relations.join("、"));
    }
    let _ = writeln!(out, "说明：{}", info.note);
    let _ = writeln!(out);
    out
}

fn write_dayun(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "== 大运 ==");
    match &chart.dayun {
        None => {
            let _ = writeln!(out, "（未提供性别，未排大运）");
        }
        Some(dayun) => {
            let _ = writeln!(
                out,
                "方向：{} | 起运：{}岁{}个月{}天 | 起运日期：{}（{}年）",
                dayun.direction,
                dayun.start_age_years,
                dayun.start_age_months,
                dayun.start_age_days,
                if dayun.start_date.is_empty() {
                    dayun.start_year.to_string()
                } else {
                    dayun.start_date.clone()
                },
                dayun.start_year
            );
            let _ = writeln!(out, "依据：{}", dayun.basis);
            for step in &dayun.steps {
                let _ = writeln!(
                    out,
                    "  {}  {}-{}岁  {}-{}  {}~{}  天干十神：{}  藏干十神：{}  纳音：{}",
                    step.gan_zhi,
                    step.start_age,
                    step.end_age,
                    step.start_year,
                    step.end_year,
                    step.start_date,
                    step.end_date,
                    step.stem_ten_god,
                    step.hidden_ten_gods.join("、"),
                    step.nayin
                );
            }
        }
    }
}

pub fn judgments_to_text(matched: &[MatchedJudgment]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "== 批语（{} 条）==", matched.len());
    if matched.is_empty() {
        let _ = writeln!(out, "（无命中）");
        return out;
    }

    let mut groups = group_by_category(matched);
    let mut categories: Vec<(String, i32)> = groups
        .iter()
        .map(|(category, items)| {
            (
                category.clone(),
                items.iter().map(|i| i.priority).max().unwrap_or(0),
            )
        })
        .collect();
    categories.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    for (category, _) in categories {
        let items = groups.remove(&category).unwrap_or_default();
        let _ = writeln!(out, "\n[{}]", category);
        for item in items {
            let _ = writeln!(out, "◆ {}（{}）", item.title, item.code);
            let _ = writeln!(out, "  {}", item.text);
            if !item.explain.is_empty() {
                let _ = writeln!(out, "  白话：{}", item.explain);
            }
            if let Some(source) = &item.source {
                let _ = writeln!(
                    out,
                    "  —— {}（{} · 优先级 {}）",
                    source, item.source_type, item.priority
                );
            }
        }
    }
    out
}
