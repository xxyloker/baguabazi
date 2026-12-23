//! 界面各区块的渲染函数。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, IntoElement, div, px, rgb};

use super::GuiResult;
use super::theme::Palette;
use super::widgets::section;
use crate::display_mode::DisplayMode;

pub(super) fn render_result(
    palette: &Palette,
    result: &GuiResult,
    display_mode: DisplayMode,
) -> AnyElement {
    let mut root = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(render_summary(palette, result))
        .child(render_pillars(palette, result))
        .child(render_wuxing(palette, result, display_mode))
        .child(render_geju(palette, result, display_mode));
    if result.chart.qisha.is_some() {
        root = root.child(render_qisha(palette, result, display_mode));
    }
    if result.chart.pattern_analysis.is_some() {
        root = root.child(render_pattern_analysis(palette, result, display_mode));
    }
    root.child(render_relations(palette, result, display_mode))
        .child(render_shensha(palette, result, display_mode))
        .child(render_dayun(palette, result, display_mode))
        .child(render_judgments(palette, result, display_mode))
        .into_any_element()
}

fn render_summary(palette: &Palette, result: &GuiResult) -> AnyElement {
    let chart = &result.chart;
    let gz = [
        &chart.pillars.year,
        &chart.pillars.month,
        &chart.pillars.day,
        &chart.pillars.hour,
    ]
    .iter()
    .map(|p| p.gan_zhi.clone())
    .collect::<Vec<_>>()
    .join(" ");
    let gender = chart.input.gender.map(|g| g.name()).unwrap_or("未提供");
    let time_basis = if chart.true_solar.enabled {
        format!(
            "{}（{}；经度 {:.4}°E；校正 {:+.1} 分钟）",
            chart.solar_terms.time_basis,
            chart.true_solar.corrected_datetime,
            chart.true_solar.longitude.unwrap_or(120.0),
            chart.true_solar.offset_minutes
        )
    } else {
        format!("{}（未启用真太阳时）", chart.solar_terms.time_basis)
    };
    let items = [
        ("公历", format!("{}（北京时间）", chart.input.datetime)),
        ("农历", chart.lunar_date.clone()),
        ("性别", gender.to_string()),
        ("时制", time_basis),
        ("四柱", gz),
        (
            "日主",
            format!(
                "{}{}（{}）",
                chart.day_master.stem, chart.day_master.element, chart.day_master.yin_yang
            ),
        ),
        (
            "节气",
            format!(
                "上一节 {} {} · 下一节 {} {}",
                chart.solar_terms.prev_jie.name,
                chart.solar_terms.prev_jie.datetime,
                chart.solar_terms.next_jie.name,
                chart.solar_terms.next_jie.datetime
            ),
        ),
    ];
    let children = items.into_iter().map(|(label, value)| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(label.to_string()),
            )
            .child(div().child(value))
    });
    section(
        palette,
        "基本信息",
        div().flex().flex_wrap().gap_4().children(children),
    )
}

fn render_pillars(palette: &Palette, result: &GuiResult) -> AnyElement {
    let chart = &result.chart;
    let cards = [
        &chart.pillars.year,
        &chart.pillars.month,
        &chart.pillars.day,
        &chart.pillars.hour,
    ]
    .into_iter()
    .map(|pillar| {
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
        div()
            .flex()
            .flex_1()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.card_bg))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(pillar.label.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .text_size(px(34.))
                    .child(
                        div()
                            .text_color(palette.wx(&pillar.stem_element))
                            .child(pillar.stem.clone()),
                    )
                    .child(
                        div()
                            .text_color(palette.wx(&pillar.branch_element))
                            .child(pillar.branch.clone()),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .child(format!("天干十神：{}", pillar.ten_god)),
            )
            .child(div().text_sm().child(format!("藏干：{}", hidden)))
            .child(div().text_sm().child(format!("纳音：{}", pillar.nayin)))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "长生 {} · 旬空 {}",
                        pillar.life_stage,
                        pillar.xun_kong.join("")
                    )),
            )
    });
    section(palette, "四柱", div().flex().gap_3().children(cards))
}

fn wuxing_bar(
    palette: &Palette,
    wx: &'static str,
    score: f64,
    count: u32,
    max_score: f64,
) -> AnyElement {
    let ratio = if max_score > 0.0 {
        (score / max_score).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let bar_width = px((220.0 * ratio).max(2.0));
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(24.))
                .text_color(palette.wx(wx))
                .child(wx.to_string()),
        )
        .child(
            div()
                .w(px(224.))
                .h(px(10.))
                .rounded_md()
                .bg(rgb(palette.bar_track))
                .child(
                    div()
                        .w(bar_width)
                        .h(px(10.))
                        .rounded_md()
                        .bg(palette.wx(wx)),
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child(format!("{:.2} 分 · {} 次", score, count)),
        )
        .into_any_element()
}

fn render_wuxing(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let chart = &result.chart;
    let elements = ["木", "火", "土", "金", "水"];
    let max_score = elements
        .iter()
        .map(|wx| chart.wuxing.scores.get(*wx).copied().unwrap_or(0.0))
        .fold(1.0_f64, f64::max);

    let bars = elements.into_iter().map(|wx| {
        let score = chart.wuxing.scores.get(wx).copied().unwrap_or(0.0);
        let count = chart.wuxing.counts.get(wx).copied().unwrap_or(0);
        wuxing_bar(palette, wx, score, count, max_score)
    });

    let mut wuxing = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(chart.wuxing.plain.clone()))
        .children(bars);
    if mode == DisplayMode::Pro {
        let missing = if chart.wuxing.missing.is_empty() {
            "无".to_string()
        } else {
            chart.wuxing.missing.join("、")
        };
        wuxing = wuxing
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "缺失五行：{} ｜ 最旺：{} ｜ 最弱：{} ｜ 季节：{}",
                        missing, chart.wuxing.dominant, chart.wuxing.weakest, chart.wuxing.season
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(chart.wuxing.note.clone()),
            );
    }

    let strength = &chart.strength;
    let mut strength_view = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().child(strength.plain.clone()));
    if mode == DisplayMode::Pro {
        strength_view = strength_view
            .child(div().child(format!(
                "旺衰：{}（{}，评分 {:.2}）",
                strength.label, strength.method, strength.score
            )))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(strength.breakdown.join(" ｜ ")),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(strength.note.clone()),
            );
    }

    section(
        palette,
        "五行与旺衰",
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(wuxing)
            .child(strength_view),
    )
}

fn render_geju(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let chart = &result.chart;
    let join_or_dash = |items: &[String]| {
        if items.is_empty() {
            "—".to_string()
        } else {
            items.join("、")
        }
    };
    let mut pattern = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(format!("格局：{}（参考）", chart.pattern.name))
        .child(div().text_sm().child(chart.pattern.plain.clone()));
    if mode == DisplayMode::Pro {
        pattern = pattern
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "十神：{} ｜ {} ｜ 依据：{}",
                        chart.pattern.ten_god,
                        chart.pattern.method,
                        join_or_dash(&chart.pattern.evidence)
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(chart.pattern.note.clone()),
            );
    }
    let mut yongshen = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(chart.yongshen.plain.clone()));
    if mode == DisplayMode::Pro {
        yongshen = yongshen
            .child(format!(
                "喜用参考：{} ｜ 忌神参考：{}",
                join_or_dash(&chart.yongshen.favorable_elements),
                join_or_dash(&chart.yongshen.unfavorable_elements)
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "主用候选：{} ｜ 调候：{} ｜ 依据：{}",
                        chart.yongshen.primary_element.as_deref().unwrap_or("—"),
                        chart.yongshen.tiaohou_element.as_deref().unwrap_or("—"),
                        join_or_dash(&chart.yongshen.evidence)
                    )),
            )
            .child(div().text_sm().child(chart.yongshen.reasoning.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(chart.yongshen.note.clone()),
            );
    }
    section(
        palette,
        "格局与用神（参考）",
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(pattern)
            .child(yongshen),
    )
}

fn render_qisha(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let Some(qisha) = &result.chart.qisha else {
        return section(
            palette,
            "七杀制化（参考）",
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child("非七杀格，无此分析。"),
        );
    };
    let candidates = qisha.candidates.iter().map(|candidate| {
        let mut text = format!(
            "{}（{}）：{}",
            candidate.method, candidate.level, candidate.plain
        );
        if mode == DisplayMode::Pro {
            if !candidate.evidence.is_empty() {
                text.push_str(&format!("：{}", candidate.evidence.join("；")));
            }
            if let Some(note) = &candidate.note {
                text.push_str(&format!("（{note}）"));
            }
        }
        div().text_sm().child(text)
    });
    let risks = qisha.risks.iter().map(|item| {
        let detail = if mode == DisplayMode::Pro && !item.evidence.is_empty() {
            format!(
                "{}：{}（依据：{}）",
                item.label,
                item.plain,
                item.evidence.join("；")
            )
        } else {
            format!("{}：{}", item.label, item.plain)
        };
        div().text_sm().child(detail)
    });
    let mut body = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().child(qisha.plain.clone()));
    if mode == DisplayMode::Pro {
        body = body
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "七杀位置：{} ｜ 透干：{} ｜ 官杀混杂：{}",
                        qisha.qisha_positions.join("、"),
                        if qisha.transparent { "是" } else { "否" },
                        if qisha.official_mixed { "是" } else { "否" }
                    )),
            )
            .child(div().text_sm().child(qisha.summary.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(qisha.note.clone()),
            );
    }
    body = body
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child("制化候选：")
                .children(candidates),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child("风险提示：")
                .children(risks),
        );
    section(palette, "七杀制化（参考）", body)
}

fn render_pattern_analysis(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let Some(analysis) = &result.chart.pattern_analysis else {
        return section(
            palette,
            "格局成破提示（参考）",
            div().text_sm().text_color(rgb(palette.muted)).child("无"),
        );
    };
    let lines = analysis
        .supports
        .iter()
        .map(|item| {
            let level = if item.level.is_empty() {
                String::new()
            } else {
                format!("（{}）", item.level)
            };
            let mut text = format!("有利·{}{}：{}", item.label, level, item.plain);
            if mode == DisplayMode::Pro {
                if !item.evidence.is_empty() {
                    text.push_str(&format!("（依据：{}）", item.evidence.join("；")));
                }
                if let Some(note) = &item.note {
                    text.push_str(&format!("（{note}）"));
                }
            }
            div().text_sm().child(text)
        })
        .chain(analysis.risks.iter().map(|item| {
            let mut text = format!("风险·{}：{}", item.label, item.plain);
            if mode == DisplayMode::Pro {
                if !item.evidence.is_empty() {
                    text.push_str(&format!("（依据：{}）", item.evidence.join("；")));
                }
                if let Some(note) = &item.note {
                    text.push_str(&format!("（{note}）"));
                }
            }
            div().text_sm().child(text)
        }));
    let mut body = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(analysis.plain.clone()));
    if mode == DisplayMode::Pro {
        body = body
            .child(div().text_sm().child(analysis.summary.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!("依据：{}", analysis.evidence.join("；"))),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(analysis.note.clone()),
            );
    }
    section(palette, "格局成破提示（参考）", body.children(lines))
}

fn render_relations(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let relations = &result.chart.relations;
    if relations.is_empty() {
        return section(
            palette,
            "刑冲合害",
            div().text_sm().text_color(rgb(palette.muted)).child("无"),
        );
    }
    let items = relations.iter().map(|relation| {
        let mut text = format!("{}：{}", relation.kind, relation.plain);
        if mode == DisplayMode::Pro {
            text.push_str(&format!("（依据：{}）", relation.evidence.join("；")));
        }
        div().text_sm().child(text)
    });
    section(
        palette,
        "刑冲合害",
        div().flex().flex_col().gap_1().children(items),
    )
}

fn render_shensha(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let hits = &result.chart.shensha;
    if hits.is_empty() {
        return section(
            palette,
            "神煞",
            div().text_sm().text_color(rgb(palette.muted)).child("无"),
        );
    }
    let mut grouped: Vec<(String, String, Vec<String>)> = Vec::new();
    for hit in hits {
        if let Some((_, _, items)) = grouped.iter_mut().find(|(name, _, _)| *name == hit.name) {
            items.extend(hit.evidence.iter().cloned());
        } else {
            grouped.push((hit.name.clone(), hit.plain.clone(), hit.evidence.clone()));
        }
    }
    let chips = grouped.into_iter().map(|(name, plain, evidence)| {
        let mut text = format!("{}：{}", name, plain);
        if mode == DisplayMode::Pro && !evidence.is_empty() {
            text.push_str(&format!("（依据：{}）", evidence.join("；")));
        }
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(palette.chip_bg))
            .text_color(rgb(palette.chip_fg))
            .text_sm()
            .child(text)
    });
    section(
        palette,
        "神煞",
        div().flex().flex_wrap().gap_2().children(chips),
    )
}

fn render_dayun(palette: &Palette, result: &GuiResult, mode: DisplayMode) -> AnyElement {
    let Some(dayun) = &result.chart.dayun else {
        return section(
            palette,
            "大运",
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child("未提供性别，未排大运。"),
        );
    };

    let mut meta = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().child(dayun.plain.clone()));
    if mode == DisplayMode::Pro {
        meta = meta
            .child(div().text_sm().child(format!(
                "方向：{} ｜ 起运：{} 岁 {} 个月 {} 天（{}，{} 年）",
                dayun.direction,
                dayun.start_age_years,
                dayun.start_age_months,
                dayun.start_age_days,
                if dayun.start_date.is_empty() {
                    "—"
                } else {
                    dayun.start_date.as_str()
                },
                dayun.start_year
            )))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!("依据：{}", dayun.evidence.join("；"))),
            );
    }

    let steps = dayun.steps.iter().map(|step| {
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(165.))
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.card_bg))
            .child(div().text_size(px(22.)).child(step.gan_zhi.clone()))
            .child(div().text_sm().child(step.plain.clone()));
        if mode == DisplayMode::Pro {
            card = card
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(format!(
                            "{}-{} 岁 · {}-{}",
                            step.start_age, step.end_age, step.start_year, step.end_year
                        ))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(palette.muted))
                                .child(format!("{} ~ {}", step.start_date, step.end_date)),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .child(format!("十神：{}", step.stem_ten_god)),
                )
                .child(
                    div()
                        .text_sm()
                        .child(format!("藏干：{}", step.hidden_ten_gods.join("、"))),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(format!("纳音：{}", step.nayin)),
                );
        }
        card
    });

    section(
        palette,
        "大运",
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(meta)
            .child(div().flex().flex_wrap().gap_2().children(steps)),
    )
}

fn render_judgments(
    palette: &Palette,
    result: &GuiResult,
    display_mode: DisplayMode,
) -> AnyElement {
    if result.judgments.is_empty() {
        return section(
            palette,
            "批语",
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child("未命中任何批语规则。"),
        );
    }
    let mut children: Vec<AnyElement> = Vec::new();
    let mut current_category = String::new();
    for item in &result.judgments {
        if item.category != current_category {
            current_category = item.category.clone();
            children.push(
                div()
                    .mt_2()
                    .text_sm()
                    .text_color(rgb(palette.accent))
                    .child(format!("[{}]", item.category))
                    .into_any_element(),
            );
        }
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .mb_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.line))
            .bg(rgb(palette.card_bg));
        match display_mode {
            DisplayMode::Plain => {
                card = card.child(item.title.clone()).child(
                    div()
                        .mt_1()
                        .p_2()
                        .rounded_md()
                        .bg(rgb(palette.bg))
                        .text_sm()
                        .text_color(rgb(palette.ink))
                        .child(item.plain_text().to_string()),
                );
                if let Some(source) = &item.source {
                    card = card.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(format!("—— {}（{}）", source, item.source_type)),
                    );
                }
            }
            DisplayMode::Pro => {
                card = card
                    .child(format!("{}（{}）", item.title, item.code))
                    .child(div().text_sm().child(item.text.clone()));
                if !item.explain.is_empty() {
                    card = card.child(
                        div()
                            .mt_1()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(palette.bg))
                            .text_sm()
                            .text_color(rgb(palette.ink))
                            .child(format!("白话讲解：{}", item.explain)),
                    );
                }
                if let Some(source) = &item.source {
                    card = card.child(div().text_sm().text_color(rgb(palette.muted)).child(
                        format!(
                            "—— {}（{} · 优先级 {}）",
                            source, item.source_type, item.priority
                        ),
                    ));
                }
            }
        }
        children.push(card.into_any_element());
    }
    section(
        palette,
        "批语",
        div().flex().flex_col().gap_1().children(children),
    )
}
