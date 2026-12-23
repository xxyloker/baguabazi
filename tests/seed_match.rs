//! 用内置批语库对排盘结果做端到端匹配（不依赖数据库）。

use std::collections::BTreeSet;

use baguabazi::bazi::{self, ChartOptions, Gender};
use baguabazi::{copy_lint, db, interpreter};

#[test]
fn embedded_seed_passes_copy_lint() {
    let rules = db::load_seed_rules().unwrap();
    let issues = baguabazi::copy_lint::lint_rules(&rules);
    assert!(issues.is_empty(), "内置批语文案 lint 未通过：{issues:?}");
}

#[test]
fn embedded_seed_placeholders_reference_known_facts() {
    let chart = bazi::compute_chart_from_str(
        "2000-01-01 00:00",
        Some(Gender::Male),
        &ChartOptions::default(),
    )
    .unwrap();
    let facts = baguabazi::facts::build_facts(&chart);
    let keys: BTreeSet<String> = facts
        .as_object()
        .expect("facts 是对象")
        .keys()
        .cloned()
        .collect();
    for rule in db::load_seed_rules().unwrap() {
        for template in [&rule.text, &rule.explain] {
            for placeholder in copy_lint::extract_placeholders(template) {
                let root = placeholder.split('.').next().unwrap_or("");
                assert!(
                    keys.contains(root),
                    "规则 {} 引用了未知 fact 占位符：{{{placeholder}}}",
                    rule.code
                );
                let rendered = baguabazi::rules::render_text(template, &facts);
                assert!(
                    !rendered.contains('{') && !rendered.contains('}'),
                    "规则 {} 存在未替换占位符：{rendered}",
                    rule.code
                );
            }
        }
    }
}

#[test]
fn embedded_seed_matches_known_chart() {
    let chart = bazi::compute_chart_from_str(
        "2000-01-01 00:00",
        Some(Gender::Male),
        &ChartOptions::default(),
    )
    .unwrap();
    let facts = baguabazi::facts::build_facts(&chart);
    let rules = db::load_seed_rules().unwrap();
    assert_eq!(rules.len(), 124, "种子批语库条数应保持 124");
    assert!(
        rules.iter().all(|rule| !rule.explain.trim().is_empty()),
        "每条批语都应提供白话讲解"
    );

    let matched = interpreter::match_rules(&rules, &facts);
    let codes: Vec<&str> = matched.iter().map(|item| item.code.as_str()).collect();

    for expected in [
        "day_master_wu_classic",
        "day_master_wu_summary",
        "ten_god_piancai",
        "day_branch_zhengyin",
        "shensha_tianyi",
        "missing_metal",
        "dominant_water",
        "strength_weak",
        "relation_branch_liuchong",
        "pattern_zhengcai",
        "pattern_analysis_summary",
        "pattern_risk_bijie_duocai",
        "yongshen_fire",
        "yongshen_earth",
        "tiaohou_fire",
        "day_life_stage_diwang",
    ] {
        assert!(
            codes.contains(&expected),
            "应命中规则 {expected}，实际：{codes:?}"
        );
    }
    assert!(matched.len() > 10);
}

#[test]
fn embedded_seed_matches_2024_chart() {
    let chart = bazi::compute_chart_from_str(
        "2024-02-10 12:00",
        Some(Gender::Female),
        &ChartOptions::default(),
    )
    .unwrap();
    assert_eq!(
        [
            chart.pillars.year.gan_zhi.as_str(),
            chart.pillars.month.gan_zhi.as_str(),
            chart.pillars.day.gan_zhi.as_str(),
            chart.pillars.hour.gan_zhi.as_str(),
        ],
        ["甲辰", "丙寅", "甲辰", "庚午"]
    );
    let facts = baguabazi::facts::build_facts(&chart);
    let rules = db::load_seed_rules().unwrap();
    let matched = interpreter::match_rules(&rules, &facts);
    let codes: Vec<&str> = matched.iter().map(|item| item.code.as_str()).collect();
    assert!(codes.contains(&"day_master_jia_classic"));
    assert!(codes.contains(&"ten_god_shishen"));
    assert!(codes.contains(&"pattern_jianlu"));
}

#[test]
fn qisha_analysis_and_rules_match_golden_charts() {
    let rules = db::load_seed_rules().unwrap();

    // 2000-08-14 12:00：庚辰 甲申 甲辰 庚午，七杀格偏弱，有伤官制杀/印绶化杀候选
    let chart = bazi::compute_chart_from_str(
        "2000-08-14 12:00",
        Some(Gender::Male),
        &ChartOptions::default(),
    )
    .unwrap();
    let analysis = chart.qisha.as_ref().expect("应为七杀格并输出制化分析");
    assert!(
        analysis
            .candidates
            .iter()
            .any(|c| c.method == "伤官制杀" && c.level == "有气")
    );
    let facts = baguabazi::facts::build_facts(&chart);
    let matched = interpreter::match_rules(&rules, &facts);
    let codes: Vec<&str> = matched.iter().map(|item| item.code.as_str()).collect();
    assert!(codes.contains(&"qisha_analysis_summary"));
    assert!(codes.contains(&"qisha_control_shangguan"));
    assert!(codes.contains(&"qisha_kill_heavy"));

    // 1982-03-17 22:02：壬戌 癸卯 己亥 乙亥，七杀格偏弱，无有力制化
    let chart = bazi::compute_chart_from_str(
        "1982-03-17 22:02",
        Some(Gender::Male),
        &ChartOptions::default(),
    )
    .unwrap();
    let analysis = chart.qisha.as_ref().expect("应为七杀格并输出制化分析");
    assert!(analysis.risks.iter().any(|risk| risk.label == "无制无化"));
    let facts = baguabazi::facts::build_facts(&chart);
    let matched = interpreter::match_rules(&rules, &facts);
    let codes: Vec<&str> = matched.iter().map(|item| item.code.as_str()).collect();
    assert!(codes.contains(&"qisha_analysis_summary"));
    assert!(codes.contains(&"qisha_no_control"));
}

#[test]
fn old_record_without_qisha_does_not_trigger_qisha_rules() {
    let chart = bazi::compute_chart_from_str(
        "2000-08-14 12:00",
        Some(Gender::Male),
        &ChartOptions::default(),
    )
    .unwrap();
    let mut value = serde_json::to_value(&chart).unwrap();
    value.as_object_mut().unwrap().remove("qisha");
    let old_chart: bazi::Chart = serde_json::from_value(value).unwrap();
    assert!(old_chart.qisha.is_none());
    let facts = baguabazi::facts::build_facts(&old_chart);
    let rules = db::load_seed_rules().unwrap();
    let matched = interpreter::match_rules(&rules, &facts);
    let codes: Vec<&str> = matched.iter().map(|item| item.code.as_str()).collect();
    assert!(!codes.contains(&"qisha_analysis_summary"));
    assert!(!codes.iter().any(|code| code.starts_with("qisha_")));
}

#[test]
fn non_qisha_chart_has_no_qisha_analysis() {
    let chart =
        bazi::compute_chart_from_str("2000-01-01 00:00", None, &ChartOptions::default()).unwrap();
    assert!(chart.qisha.is_none());
    let facts = baguabazi::facts::build_facts(&chart);
    assert_eq!(facts["qisha_control_methods"], serde_json::json!([]));
    assert_eq!(facts["qisha_has_control"], serde_json::json!(false));
}
