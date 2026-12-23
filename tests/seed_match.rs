//! 用内置批语库对排盘结果做端到端匹配（不依赖数据库）。

use baguabazi::bazi::{self, ChartOptions, Gender};
use baguabazi::{db, interpreter};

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
    assert_eq!(rules.len(), 105, "种子批语库条数应保持 105");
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
