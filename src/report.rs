//! Markdown 报告渲染（用于 CLI 导出）。

use std::fmt::Write;

use crate::bazi::Chart;
use crate::interpreter::MatchedJudgment;
use crate::liunian::LiunianInfo;

pub fn chart_to_markdown(chart: &Chart) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 八字排盘报告\n");
    write_basic(&mut out, chart);
    write_pillars(&mut out, chart);
    write_wuxing(&mut out, chart);
    write_geju(&mut out, chart);
    write_qisha(&mut out, chart);
    write_pattern_analysis(&mut out, chart);
    write_relations(&mut out, chart);
    write_shensha(&mut out, chart);
    write_dayun(&mut out, chart);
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

fn write_wuxing(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 五行与旺衰\n");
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
    for line in &chart.strength.breakdown {
        let _ = writeln!(out, "  - {line}");
    }
    let _ = writeln!(out, "  - {}", chart.strength.note);
    let _ = writeln!(out);
}

fn write_geju(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 格局与用神（参考）\n");
    let _ = writeln!(
        out,
        "- 格局：{}（{}）",
        chart.pattern.name, chart.pattern.ten_god
    );
    let _ = writeln!(out, "- 依据：{}", chart.pattern.basis);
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
    let _ = writeln!(out);
}

fn write_qisha(out: &mut String, chart: &Chart) {
    let Some(qisha) = &chart.qisha else {
        return;
    };
    let _ = writeln!(out, "## 七杀制化（参考）\n");
    let _ = writeln!(out, "- 七杀位置：{}", qisha.qisha_positions.join("、"));
    let _ = writeln!(
        out,
        "- 透干：{}；官杀混杂：{}",
        if qisha.transparent { "是" } else { "否" },
        if qisha.official_mixed { "是" } else { "否" }
    );
    for candidate in &qisha.candidates {
        let _ = writeln!(
            out,
            "- 候选 {}（{}）：{}",
            candidate.method,
            candidate.level,
            candidate.evidence.join("；")
        );
    }
    for risk in &qisha.risks {
        let _ = writeln!(out, "- 风险 {}：{}", risk.label, risk.evidence.join("；"));
    }
    let _ = writeln!(out, "- 摘要：{}", qisha.summary);
    let _ = writeln!(out);
}

fn write_pattern_analysis(out: &mut String, chart: &Chart) {
    let Some(analysis) = &chart.pattern_analysis else {
        return;
    };
    let _ = writeln!(out, "## 格局成破提示（参考）\n");
    let _ = writeln!(out, "- {}", analysis.summary);
    for item in analysis.supports.iter().chain(analysis.risks.iter()) {
        let _ = writeln!(
            out,
            "- {}：{}",
            item.label,
            if item.evidence.is_empty() {
                item.note.clone().unwrap_or_default()
            } else {
                item.evidence.join("；")
            }
        );
    }
    let _ = writeln!(out);
}

fn write_relations(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 刑冲合害\n");
    if chart.relations.is_empty() {
        let _ = writeln!(out, "- 无\n");
        return;
    }
    for relation in &chart.relations {
        let _ = writeln!(out, "- {}：{}", relation.kind, relation.detail);
    }
    let _ = writeln!(out);
}

fn write_shensha(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 神煞\n");
    if chart.shensha.is_empty() {
        let _ = writeln!(out, "- 无\n");
        return;
    }
    for hit in &chart.shensha {
        let _ = writeln!(
            out,
            "- {}：{}{}（{}）",
            hit.name, hit.target, hit.value, hit.basis
        );
    }
    let _ = writeln!(out);
}

fn write_dayun(out: &mut String, chart: &Chart) {
    let _ = writeln!(out, "## 大运\n");
    let Some(dayun) = &chart.dayun else {
        let _ = writeln!(out, "- 未提供性别，未排大运\n");
        return;
    };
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
    let _ = writeln!(out, "- 依据：{}\n", dayun.basis);
    let _ = writeln!(out, "| 大运 | 年龄 | 年份 | 日期 | 十神 | 纳音 |");
    let _ = writeln!(out, "|---|---|---|---|---|---|");
    for step in &dayun.steps {
        let _ = writeln!(
            out,
            "| {} | {}-{} | {}-{} | {}~{} | {} | {} |",
            step.gan_zhi,
            step.start_age,
            step.end_age,
            step.start_year,
            step.end_year,
            step.start_date,
            step.end_date,
            step.stem_ten_god,
            step.nayin
        );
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

pub fn judgments_to_markdown(matched: &[MatchedJudgment]) -> String {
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
        let _ = writeln!(out, "- **{}**（{}）", item.title, item.code);
        let _ = writeln!(out, "  {}", item.text);
        if !item.explain.is_empty() {
            let _ = writeln!(out, "  白话：{}", item.explain);
        }
        if let Some(source) = &item.source {
            let _ = writeln!(out, "  出处：{}（{}）", source, item.source_type);
        }
    }
    out
}

pub fn liunian_to_markdown(info: &LiunianInfo) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "## 流年（{}）\n", info.year);
    let _ = writeln!(
        out,
        "- 流年干支：{}；约 {} 岁；所在大运：{}{}",
        info.gan_zhi,
        info.age_approx,
        info.dayun_gan_zhi.as_deref().unwrap_or("—"),
        info.dayun_range
            .as_ref()
            .map(|range| format!("（{range}）"))
            .unwrap_or_default()
    );
    let _ = writeln!(
        out,
        "- 与日柱关系：{}",
        if info.relations.is_empty() {
            "无明显冲合".to_string()
        } else {
            info.relations.join("、")
        }
    );
    let _ = writeln!(out, "- 说明：{}\n", info.note);
    out
}
