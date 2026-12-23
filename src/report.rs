//! Markdown 报告渲染（用于 CLI 导出）。

use std::fmt::Write;

use crate::bazi::Chart;
use crate::display_mode::DisplayMode;
use crate::interpreter::MatchedJudgment;
use crate::liunian::LiunianInfo;

pub fn chart_to_markdown(chart: &Chart, mode: DisplayMode) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 八字排盘报告\n");
    write_basic(&mut out, chart);
    write_pillars(&mut out, chart);
    write_wuxing(&mut out, chart, mode);
    write_geju(&mut out, chart, mode);
    write_qisha(&mut out, chart, mode);
    write_pattern_analysis(&mut out, chart, mode);
    write_relations(&mut out, chart, mode);
    write_shensha(&mut out, chart, mode);
    write_dayun(&mut out, chart, mode);
    out
}

fn write_basic(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 基本信息\n");
    let gender = chart.input.gender.map(|g| g.name()).unwrap_or("未提供");
    let time_basis = if chart.true_solar.enabled {
        format!(
            "{}（经度 {:.4}°E，校正 {:+.1} 分钟）",
            chart.solar_terms.time_basis,
            chart.true_solar.longitude.unwrap_or(120.0),
            chart.true_solar.offset_minutes
        )
    } else {
        chart.solar_terms.time_basis.clone()
    };
    let _ = writeln!(out, "- 公历：{}", chart.input.datetime);
    let _ = writeln!(out, "- 农历：{}", chart.lunar_date);
    let _ = writeln!(out, "- 性别：{gender}");
    let _ = writeln!(out, "- 换日规则：{}", chart.input.day_boundary.name());
    let _ = writeln!(out, "- 时制：{time_basis}");
    let _ = writeln!(
        out,
        "- 日主：{}{}（{}）",
        chart.day_master.stem, chart.day_master.element, chart.day_master.yin_yang
    );
    let _ = writeln!(out);
}

fn write_pillars(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 四柱\n");
    let _ = writeln!(out, "| 柱 | 干支 | 天干十神 | 藏干 | 纳音 | 长生 | 旬空 |");
    let _ = writeln!(out, "|---|---|---|---|---|---|---|");
    for pillar in chart.pillars.list() {
        let hidden = pillar
            .hidden_stems
            .iter()
            .map(|h| format!("{}({})", h.stem, h.ten_god))
            .collect::<Vec<_>>()
            .join(" ");
        let hidden = if hidden.is_empty() {
            "—".to_string()
        } else {
            hidden
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} |",
            pillar.label,
            pillar.gan_zhi,
            pillar.ten_god,
            hidden,
            pillar.nayin,
            pillar.life_stage,
            pillar.xun_kong.join("")
        );
    }
    let _ = writeln!(out);
}

fn write_wuxing(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let _ = writeln!(out, "## 五行与旺衰\n");
    if !chart.wuxing.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", chart.wuxing.plain);
    }
    if !chart.strength.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", chart.strength.plain);
    }
    if mode == DisplayMode::Pro {
        let scores = ["木", "火", "土", "金", "水"]
            .iter()
            .map(|wx| {
                format!(
                    "{} {:.2}",
                    wx,
                    chart.wuxing.scores.get(*wx).copied().unwrap_or(0.0)
                )
            })
            .collect::<Vec<_>>()
            .join(" ｜ ");
        let _ = writeln!(out, "- 五行力量：{scores}");
        let missing = if chart.wuxing.missing.is_empty() {
            "无".to_string()
        } else {
            chart.wuxing.missing.join("、")
        };
        let _ = writeln!(
            out,
            "- 缺失：{missing}；最旺：{}；最弱：{}；季节：{}",
            chart.wuxing.dominant, chart.wuxing.weakest, chart.wuxing.season
        );
        let _ = writeln!(
            out,
            "- 旺衰：{}（{}，评分 {:.2}）",
            chart.strength.label, chart.strength.method, chart.strength.score
        );
        let _ = writeln!(out, "- 依据：{}", chart.strength.evidence.join("；"));
        for line in &chart.strength.breakdown {
            let _ = writeln!(out, "  - {line}");
        }
        let _ = writeln!(out, "  - {}", chart.strength.note);
    }
    let _ = writeln!(out);
}

fn write_geju(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let _ = writeln!(out, "## 格局与用神（参考）\n");
    let _ = writeln!(out, "- 格局：{}", chart.pattern.name);
    if !chart.pattern.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", chart.pattern.plain);
    }
    if !chart.yongshen.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", chart.yongshen.plain);
    }
    if mode == DisplayMode::Pro {
        let _ = writeln!(
            out,
            "- 格局十神：{}；方法：{}",
            chart.pattern.ten_god, chart.pattern.method
        );
        let _ = writeln!(out, "- 格局依据：{}", chart.pattern.evidence.join("；"));
        let _ = writeln!(out, "- 说明：{}", chart.pattern.note);
        let _ = writeln!(
            out,
            "- 喜用参考：{}；忌神参考：{}；主用候选：{}；调候：{}",
            list_or_dash(&chart.yongshen.favorable_elements),
            list_or_dash(&chart.yongshen.unfavorable_elements),
            chart.yongshen.primary_element.as_deref().unwrap_or("—"),
            chart.yongshen.tiaohou_element.as_deref().unwrap_or("—")
        );
        let _ = writeln!(out, "- 推导：{}", chart.yongshen.reasoning);
        let _ = writeln!(out, "- 用神依据：{}", chart.yongshen.evidence.join("；"));
    }
    let _ = writeln!(out);
}

fn write_qisha(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let Some(qisha) = &chart.qisha else {
        return;
    };
    let _ = writeln!(out, "## 七杀制化（参考）\n");
    if !qisha.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", qisha.plain);
    }
    if mode == DisplayMode::Pro {
        let _ = writeln!(out, "- 七杀位置：{}", qisha.qisha_positions.join("、"));
        let _ = writeln!(
            out,
            "- 透干：{}；官杀混杂：{}",
            if qisha.transparent { "是" } else { "否" },
            if qisha.official_mixed { "是" } else { "否" }
        );
        let _ = writeln!(out, "- 摘要：{}", qisha.summary);
        let _ = writeln!(out, "- 说明：{}", qisha.note);
    }
    for candidate in &qisha.candidates {
        let _ = writeln!(
            out,
            "- 候选 {}（{}）：{}",
            candidate.method, candidate.level, candidate.plain
        );
        if mode == DisplayMode::Pro {
            let _ = writeln!(out, "  - 依据：{}", candidate.evidence.join("；"));
        }
    }
    for risk in &qisha.risks {
        let _ = writeln!(out, "- 风险 {}：{}", risk.label, risk.plain);
        if mode == DisplayMode::Pro {
            let _ = writeln!(out, "  - 依据：{}", risk.evidence.join("；"));
        }
    }
    let _ = writeln!(out);
}

fn write_pattern_analysis(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let Some(analysis) = &chart.pattern_analysis else {
        return;
    };
    let _ = writeln!(out, "## 格局成破提示（参考）\n");
    if !analysis.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", analysis.plain);
    }
    if mode == DisplayMode::Pro {
        let _ = writeln!(out, "- 摘要：{}", analysis.summary);
        let _ = writeln!(out, "- 依据：{}", analysis.evidence.join("；"));
        let _ = writeln!(out, "- 说明：{}", analysis.note);
    }
    for item in analysis.supports.iter().chain(analysis.risks.iter()) {
        let level = if item.level.is_empty() {
            String::new()
        } else {
            format!("（{}）", item.level)
        };
        let _ = writeln!(out, "- {}{}：{}", item.label, level, item.plain);
        if mode == DisplayMode::Pro {
            let _ = writeln!(out, "  - 依据：{}", item.evidence.join("；"));
            if let Some(note) = &item.note {
                let _ = writeln!(out, "  - 注意：{note}");
            }
        }
    }
    let _ = writeln!(out);
}

fn write_relations(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let _ = writeln!(out, "## 刑冲合害\n");
    if chart.relations.is_empty() {
        let _ = writeln!(out, "- 无\n");
        return;
    }
    for relation in &chart.relations {
        let _ = writeln!(out, "- {}：{}", relation.kind, relation.plain);
        if mode == DisplayMode::Pro {
            let _ = writeln!(out, "  - 依据：{}", relation.evidence.join("；"));
        }
    }
    let _ = writeln!(out);
}

fn write_shensha(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let _ = writeln!(out, "## 神煞\n");
    if chart.shensha.is_empty() {
        let _ = writeln!(out, "- 无\n");
        return;
    }
    let mut seen = std::collections::BTreeSet::new();
    for hit in &chart.shensha {
        if seen.insert(hit.name.as_str()) {
            let _ = writeln!(out, "- {}：{}", hit.name, hit.plain);
        }
        if mode == DisplayMode::Pro {
            let _ = writeln!(
                out,
                "  - 依据：{}{}（{}）",
                hit.target, hit.value, hit.basis
            );
        }
    }
    let _ = writeln!(out);
}

fn write_dayun(out: &mut String, chart: &Chart, mode: DisplayMode) {
    let _ = writeln!(out, "## 大运\n");
    let Some(dayun) = &chart.dayun else {
        let _ = writeln!(out, "- 未提供性别，未排大运\n");
        return;
    };
    if !dayun.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", dayun.plain);
    }
    if mode == DisplayMode::Pro {
        let _ = writeln!(
            out,
            "- 方向：{}；起运：{}岁{}个月{}天；起运日期：{}",
            dayun.direction,
            dayun.start_age_years,
            dayun.start_age_months,
            dayun.start_age_days,
            if dayun.start_date.is_empty() {
                dayun.start_year.to_string()
            } else {
                dayun.start_date.clone()
            }
        );
        let _ = writeln!(
            out,
            "- 依据：{}，{}\n",
            dayun.basis,
            dayun.evidence.join("；")
        );
    }
    for step in &dayun.steps {
        let _ = writeln!(
            out,
            "- {}（{}-{}岁）：{}",
            step.gan_zhi, step.start_age, step.end_age, step.plain
        );
        if mode == DisplayMode::Pro {
            let _ = writeln!(
                out,
                "  - {}-{} | {}~{} | 天干十神：{} | 藏干十神：{} | 纳音：{} | 依据：{}",
                step.start_year,
                step.end_year,
                step.start_date,
                step.end_date,
                step.stem_ten_god,
                step.hidden_ten_gods.join("、"),
                step.nayin,
                step.evidence.join("；")
            );
        }
    }
    let _ = writeln!(out);
}

fn list_or_dash(items: &[String]) -> String {
    if items.is_empty() {
        "—".to_string()
    } else {
        items.join("、")
    }
}

pub fn judgments_to_markdown(matched: &[MatchedJudgment], mode: DisplayMode) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "## 批语（{} 条）\n", matched.len());
    if matched.is_empty() {
        let _ = writeln!(out, "未命中任何批语规则。\n");
        return out;
    }
    let mut current = "";
    for item in matched {
        if item.category != current {
            current = item.category.as_str();
            let _ = writeln!(out, "\n### {}\n", item.category);
        }
        match mode {
            DisplayMode::Plain => {
                let _ = writeln!(out, "- **{}**", item.title);
                let _ = writeln!(out, "  {}", item.plain_text());
                if let Some(source) = &item.source {
                    let _ = writeln!(out, "  出处：{}（{}）", source, item.source_type);
                }
            }
            DisplayMode::Pro => {
                let _ = writeln!(out, "- **{}**（{}）", item.title, item.code);
                let _ = writeln!(out, "  {}", item.text);
                if !item.explain.is_empty() {
                    let _ = writeln!(out, "  白话：{}", item.explain);
                }
                if let Some(source) = &item.source {
                    let _ = writeln!(out, "  出处：{}（{}）", source, item.source_type);
                }
            }
        }
    }
    out
}

pub fn liunian_to_markdown(info: &LiunianInfo, mode: DisplayMode) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "## 流年（{}）\n", info.year);
    if !info.plain.is_empty() {
        let _ = writeln!(out, "- 白话：{}", info.plain);
    }
    if mode == DisplayMode::Pro {
        let _ = writeln!(
            out,
            "- 流年干支：{}（{}）；参考日：{}；约 {} 岁；所在大运：{}{}",
            info.gan_zhi,
            info.year_ten_god,
            info.reference_date,
            info.age_approx,
            info.dayun_gan_zhi.as_deref().unwrap_or("—"),
            info.dayun_range
                .as_ref()
                .map(|range| format!("（{range}）"))
                .unwrap_or_default()
        );
        if let Some(ten_god) = &info.dayun_ten_god {
            let _ = writeln!(out, "- 大运十神：{ten_god}");
        }
        let _ = writeln!(out, "- 依据：{}", info.evidence.join("；"));
        let _ = writeln!(out, "- 说明：{}", info.note);
    }
    let _ = writeln!(out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bazi::{self, ChartOptions, Gender};

    #[test]
    fn chart_markdown_contains_core_sections() {
        let chart = bazi::compute_chart_from_str(
            "2000-08-14 12:00",
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let markdown = chart_to_markdown(&chart, DisplayMode::Plain);
        for section in [
            "# 八字排盘报告",
            "## 四柱",
            "## 五行与旺衰",
            "## 格局与用神（参考）",
            "## 七杀制化（参考）",
            "## 大运",
        ] {
            assert!(markdown.contains(section), "缺少章节：{section}");
        }
        assert!(markdown.contains("七杀制化"));
        assert!(markdown.contains("2008-09-03"));
    }

    #[test]
    fn chart_markdown_renders_pattern_analysis_when_present() {
        let chart = bazi::compute_chart_from_str(
            "2000-01-01 00:00",
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let markdown = chart_to_markdown(&chart, DisplayMode::Plain);
        assert!(markdown.contains("## 格局成破提示（参考）"));
        assert!(markdown.contains("正财格"));
        assert!(!markdown.contains("## 七杀制化（参考）"));
    }

    #[test]
    fn judgments_markdown_groups_and_renders_explain() {
        let matched = vec![
            MatchedJudgment {
                code: "r1".into(),
                category: "格局".into(),
                title: "正财格".into(),
                text: "取正财格".into(),
                explain: "正财代表稳定收入".into(),
                source: None,
                source_type: "compiled".into(),
                priority: 10,
                tags: vec![],
                plain: "正财代表稳定收入".into(),
                evidence: vec!["pattern=正财格".into()],
            },
            MatchedJudgment {
                code: "r2".into(),
                category: "日主".into(),
                title: "甲木".into(),
                text: "甲木日主".into(),
                explain: String::new(),
                source: Some("滴天髓".into()),
                source_type: "classic".into(),
                priority: 5,
                tags: vec![],
                plain: "甲木日主".into(),
                evidence: vec!["day_stem=甲".into()],
            },
        ];
        let plain = judgments_to_markdown(&matched, DisplayMode::Plain);
        assert!(plain.contains("## 批语（2 条）"));
        assert!(plain.contains("### 格局"));
        assert!(plain.contains("### 日主"));
        assert!(plain.contains("正财代表稳定收入"));
        assert!(!plain.contains("取正财格"));
        assert!(plain.contains("甲木日主"));
        assert!(plain.contains("出处：滴天髓（classic）"));
        assert!(!plain.contains("r1"));

        let pro = judgments_to_markdown(&matched, DisplayMode::Pro);
        assert!(pro.contains("取正财格"));
        assert!(pro.contains("白话：正财代表稳定收入"));
        assert!(pro.contains("r1"));
        assert!(judgments_to_markdown(&[], DisplayMode::Plain).contains("未命中任何批语规则"));
    }

    #[test]
    fn liunian_markdown_renders_reference_and_relations() {
        let chart = bazi::compute_chart_from_str(
            "2000-01-01 00:00",
            Some(Gender::Male),
            &ChartOptions::default(),
        )
        .unwrap();
        let info = crate::liunian::for_year(&chart, 2020).unwrap();
        let plain = liunian_to_markdown(&info, DisplayMode::Plain);
        assert!(plain.contains("## 流年（2020）"));
        assert!(plain.contains("白话："));
        assert!(!plain.contains("参考日：2020-02-04"));

        let pro = liunian_to_markdown(&info, DisplayMode::Pro);
        assert!(pro.contains("参考日：2020-02-04"));
        assert!(pro.contains("所在大运：甲戌"));
        assert!(pro.contains("大运十神：七杀"));
    }
}
