//! 硬性验收项：所有面向用户的分析项都必须同时具备非空的白话与依据。

use baguabazi::bazi::{self, ChartOptions, Gender};
use baguabazi::{db, facts, interpreter, liunian};

fn assert_explainable(label: &str, plain: &str, evidence: &[String]) {
    assert!(!plain.trim().is_empty(), "{label} 缺少非空 plain");
    assert!(!evidence.is_empty(), "{label} 缺少非空 evidence");
    assert!(
        evidence.iter().all(|item| !item.trim().is_empty()),
        "{label} 的 evidence 中存在空项"
    );
}

#[test]
fn all_user_facing_analysis_items_have_plain_and_evidence() {
    let cases = [
        ("2000-08-14 12:00", Some(Gender::Male)),
        ("2000-01-01 00:00", Some(Gender::Male)),
        ("2024-02-10 12:00", Some(Gender::Female)),
        ("1982-03-17 22:02", Some(Gender::Male)),
    ];
    let rules = db::load_seed_rules().unwrap();

    for (datetime, gender) in cases {
        let chart = bazi::compute_chart_from_str(datetime, gender, &ChartOptions::default())
            .unwrap_or_else(|error| panic!("{datetime} 排盘失败：{error:#}"));

        assert_explainable("格局", &chart.pattern.plain, &chart.pattern.evidence);
        assert_explainable("用神", &chart.yongshen.plain, &chart.yongshen.evidence);
        assert_explainable("五行", &chart.wuxing.plain, &chart.wuxing.evidence);
        assert_explainable("旺衰", &chart.strength.plain, &chart.strength.evidence);

        for relation in &chart.relations {
            assert_explainable(
                &format!("关系 {}", relation.kind),
                &relation.plain,
                &relation.evidence,
            );
        }
        for hit in &chart.shensha {
            assert_explainable(&format!("神煞 {}", hit.name), &hit.plain, &hit.evidence);
        }
        if let Some(dayun) = &chart.dayun {
            assert_explainable("大运", &dayun.plain, &dayun.evidence);
            for step in &dayun.steps {
                assert_explainable(
                    &format!("大运 {}", step.gan_zhi),
                    &step.plain,
                    &step.evidence,
                );
            }
        }
        if let Some(qisha) = &chart.qisha {
            assert_explainable("七杀制化", &qisha.plain, &qisha.evidence);
            for candidate in &qisha.candidates {
                assert_explainable(
                    &format!("七杀候选 {}", candidate.method),
                    &candidate.plain,
                    &candidate.evidence,
                );
            }
            for risk in &qisha.risks {
                assert_explainable(
                    &format!("七杀风险 {}", risk.label),
                    &risk.plain,
                    &risk.evidence,
                );
            }
        }
        if let Some(analysis) = &chart.pattern_analysis {
            assert_explainable("格局提示", &analysis.plain, &analysis.evidence);
            for item in analysis.supports.iter().chain(analysis.risks.iter()) {
                assert_explainable(
                    &format!("格局提示项 {}", item.label),
                    &item.plain,
                    &item.evidence,
                );
            }
        }

        let info = liunian::for_year(&chart, 2026).unwrap();
        assert_explainable("流年", &info.plain, &info.evidence);

        let chart_facts = facts::build_facts(&chart);
        let matched = interpreter::match_rules(&rules, &chart_facts);
        assert!(!matched.is_empty(), "{datetime} 未命中任何批语");
        for item in &matched {
            assert!(
                !item.explain.trim().is_empty(),
                "批语 {} 缺少 explain",
                item.code
            );
            assert_explainable(&format!("批语 {}", item.code), &item.plain, &item.evidence);
        }
    }
}
