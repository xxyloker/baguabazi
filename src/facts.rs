//! 把排盘结果压平成键值对，供批语规则 DSL 匹配。

use crate::bazi::Chart;
use crate::ganzhi::{GanZhi, Stem};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub fn build_facts(chart: &Chart) -> Value {
    let mut f = Map::new();
    f.insert(
        "schema_version".to_string(),
        json!(crate::bazi::CHART_SCHEMA_VERSION),
    );
    let gzs = chart.pillars.gan_zhi();
    let day_stem = gzs[2].stem;

    insert_core_facts(&mut f, chart, &gzs, day_stem);
    insert_pattern_yongshen_facts(&mut f, chart);
    insert_true_solar_facts(&mut f, chart);
    insert_sequence_facts(&mut f, chart);
    insert_ten_god_facts(&mut f, chart);
    insert_relation_shensha_facts(&mut f, chart);
    insert_qisha_facts(&mut f, chart);
    insert_pattern_analysis_facts(&mut f, chart);
    insert_wuxing_strength_facts(&mut f, chart);
    insert_xunkong_dayun_facts(&mut f, chart, &gzs);
    Value::Object(f)
}

fn insert_str(f: &mut Map<String, Value>, key: &str, value: &str) {
    f.insert(key.to_string(), json!(value));
}

fn unique_strings(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn insert_core_facts(f: &mut Map<String, Value>, chart: &Chart, gzs: &[GanZhi; 4], day_stem: Stem) {
    insert_str(f, "datetime", &chart.input.datetime);
    insert_str(f, "lunar_date", &chart.lunar_date);
    insert_str(f, "day_boundary", chart.input.day_boundary.name());
    insert_str(f, "day_stem", day_stem.name());
    insert_str(f, "day_branch", gzs[2].branch.name());
    insert_str(f, "day_gan_zhi", &chart.pillars.day.gan_zhi);
    insert_str(f, "day_master_element", chart.day_master.element.as_str());
    insert_str(f, "day_master_yin_yang", chart.day_master.yin_yang.as_str());
    insert_str(f, "year_stem", gzs[0].stem.name());
    insert_str(f, "year_branch", gzs[0].branch.name());
    insert_str(f, "year_gan_zhi", &chart.pillars.year.gan_zhi);
    insert_str(f, "month_stem", gzs[1].stem.name());
    insert_str(f, "month_branch", gzs[1].branch.name());
    insert_str(f, "month_gan_zhi", &chart.pillars.month.gan_zhi);
    insert_str(f, "month_branch_element", gzs[1].branch.wuxing().name());
    insert_str(f, "hour_stem", gzs[3].stem.name());
    insert_str(f, "hour_branch", gzs[3].branch.name());
    insert_str(f, "hour_gan_zhi", &chart.pillars.hour.gan_zhi);
    insert_str(f, "year_ten_god", &chart.pillars.year.ten_god);
    insert_str(f, "month_ten_god", &chart.pillars.month.ten_god);
    insert_str(f, "hour_ten_god", &chart.pillars.hour.ten_god);
    insert_str(f, "season", &chart.wuxing.season);
    insert_str(f, "dominant_element", &chart.wuxing.dominant);
    insert_str(f, "weakest_element", &chart.wuxing.weakest);
    insert_str(f, "day_master_strength", &chart.strength.label);
    insert_str(f, "pattern", &chart.pattern.name);
    insert_str(f, "pattern_ten_god", &chart.pattern.ten_god);
    insert_str(f, "pattern_basis", &chart.pattern.basis);
    insert_str(f, "day_life_stage", &chart.pillars.day.life_stage);
    match chart.input.gender {
        Some(g) => {
            f.insert("gender".to_string(), json!(g.name()));
        }
        None => {
            f.insert("gender".to_string(), Value::Null);
        }
    }
}

fn insert_pattern_yongshen_facts(f: &mut Map<String, Value>, chart: &Chart) {
    f.insert(
        "pattern_transparent".to_string(),
        json!(chart.pattern.transparent),
    );
    f.insert(
        "favorable_elements".to_string(),
        json!(chart.yongshen.favorable_elements),
    );
    f.insert(
        "unfavorable_elements".to_string(),
        json!(chart.yongshen.unfavorable_elements),
    );
    f.insert(
        "primary_favorable_element".to_string(),
        match &chart.yongshen.primary_element {
            Some(value) => json!(value),
            None => Value::Null,
        },
    );
    f.insert(
        "tiaohou_element".to_string(),
        match &chart.yongshen.tiaohou_element {
            Some(value) => json!(value),
            None => Value::Null,
        },
    );
}

fn insert_true_solar_facts(f: &mut Map<String, Value>, chart: &Chart) {
    f.insert(
        "true_solar_enabled".to_string(),
        json!(chart.true_solar.enabled),
    );
    f.insert(
        "longitude".to_string(),
        match chart.true_solar.longitude {
            Some(value) => json!(value),
            None => Value::Null,
        },
    );
    f.insert(
        "true_solar_datetime".to_string(),
        if chart.true_solar.enabled {
            json!(chart.true_solar.corrected_datetime)
        } else {
            Value::Null
        },
    );
    f.insert(
        "true_solar_offset_minutes".to_string(),
        json!(chart.true_solar.offset_minutes),
    );
    f.insert(
        "time_basis".to_string(),
        json!(chart.solar_terms.time_basis),
    );
}

fn insert_sequence_facts(f: &mut Map<String, Value>, chart: &Chart) {
    let pillars = chart.pillars.list();
    f.insert(
        "stems".to_string(),
        json!(pillars.iter().map(|p| p.stem.as_str()).collect::<Vec<_>>()),
    );
    f.insert(
        "branches".to_string(),
        json!(
            pillars
                .iter()
                .map(|p| p.branch.as_str())
                .collect::<Vec<_>>()
        ),
    );
    f.insert(
        "nayin".to_string(),
        json!(pillars.iter().map(|p| p.nayin.as_str()).collect::<Vec<_>>()),
    );
}

fn insert_ten_god_facts(f: &mut Map<String, Value>, chart: &Chart) {
    let pillars = chart.pillars.list();
    let visible: Vec<String> = [
        &chart.pillars.year,
        &chart.pillars.month,
        &chart.pillars.hour,
    ]
    .into_iter()
    .map(|p| p.ten_god.clone())
    .collect();
    let hidden: Vec<String> = pillars
        .iter()
        .flat_map(|p| p.hidden_stems.iter().map(|h| h.ten_god.clone()))
        .collect();
    let all = unique_strings(visible.iter().chain(hidden.iter()).cloned());
    let day_branch_gods: Vec<String> = chart
        .pillars
        .day
        .hidden_stems
        .iter()
        .map(|h| h.ten_god.clone())
        .collect();

    f.insert("ten_gods_visible".to_string(), json!(visible));
    f.insert("ten_gods_hidden".to_string(), json!(hidden));
    f.insert("ten_gods_all".to_string(), json!(all));
    f.insert("day_branch_ten_gods".to_string(), json!(day_branch_gods));
}

fn insert_relation_shensha_facts(f: &mut Map<String, Value>, chart: &Chart) {
    let shensha_names = unique_strings(chart.shensha.iter().map(|s| s.name.clone()));
    f.insert("shensha".to_string(), json!(shensha_names));

    let relation_kinds = unique_strings(chart.relations.iter().map(|r| r.kind.clone()));
    f.insert("relations".to_string(), json!(relation_kinds));
    f.insert(
        "relation_details".to_string(),
        json!(
            chart
                .relations
                .iter()
                .map(|r| r.detail.clone())
                .collect::<Vec<_>>()
        ),
    );
}

fn insert_qisha_facts(f: &mut Map<String, Value>, chart: &Chart) {
    let Some(qisha) = &chart.qisha else {
        f.insert("qisha_control_methods".to_string(), json!([]));
        f.insert("qisha_has_control".to_string(), json!(false));
        f.insert("qisha_risks".to_string(), json!([]));
        f.insert("qisha_official_mixed".to_string(), json!(false));
        f.insert("qisha_transparent".to_string(), json!(false));
        f.insert("qisha_positions".to_string(), json!([]));
        f.insert("qisha_summary".to_string(), json!(""));
        return;
    };
    let methods: Vec<String> = qisha
        .candidates
        .iter()
        .map(|candidate| candidate.method.clone())
        .collect();
    let has_control = qisha
        .candidates
        .iter()
        .any(|candidate| matches!(candidate.level.as_str(), "有力" | "有气"));
    let risks: Vec<String> = qisha.risks.iter().map(|item| item.label.clone()).collect();
    f.insert("qisha_control_methods".to_string(), json!(methods));
    f.insert("qisha_has_control".to_string(), json!(has_control));
    f.insert("qisha_risks".to_string(), json!(risks));
    f.insert(
        "qisha_official_mixed".to_string(),
        json!(qisha.official_mixed),
    );
    f.insert("qisha_transparent".to_string(), json!(qisha.transparent));
    f.insert("qisha_positions".to_string(), json!(qisha.qisha_positions));
    f.insert("qisha_summary".to_string(), json!(qisha.summary));
}

fn insert_pattern_analysis_facts(f: &mut Map<String, Value>, chart: &Chart) {
    let Some(analysis) = &chart.pattern_analysis else {
        f.insert("pattern_analysis_supports".to_string(), json!([]));
        f.insert("pattern_analysis_candidates".to_string(), json!([]));
        f.insert("pattern_analysis_candidate_text".to_string(), json!(""));
        f.insert("pattern_analysis_risks".to_string(), json!([]));
        f.insert("pattern_analysis_summary".to_string(), json!(""));
        return;
    };
    let supports: Vec<String> = analysis
        .supports
        .iter()
        .map(|item| item.label.clone())
        .collect();
    let risks: Vec<String> = analysis
        .risks
        .iter()
        .map(|item| item.label.clone())
        .collect();
    let candidates: Vec<String> = analysis
        .supports
        .iter()
        .map(|item| format!("{}({})", item.label, item.level))
        .collect();
    f.insert("pattern_analysis_supports".to_string(), json!(supports));
    f.insert("pattern_analysis_candidates".to_string(), json!(candidates));
    f.insert(
        "pattern_analysis_candidate_text".to_string(),
        json!(candidates.join("、")),
    );
    f.insert("pattern_analysis_risks".to_string(), json!(risks));
    f.insert(
        "pattern_analysis_summary".to_string(),
        json!(analysis.summary),
    );
}

fn insert_wuxing_strength_facts(f: &mut Map<String, Value>, chart: &Chart) {
    f.insert("missing_elements".to_string(), json!(chart.wuxing.missing));
    f.insert(
        "five_elements_scores".to_string(),
        serde_json::to_value(&chart.wuxing.scores).unwrap_or_default(),
    );
    f.insert(
        "five_elements_counts".to_string(),
        serde_json::to_value(&chart.wuxing.counts).unwrap_or_default(),
    );

    f.insert(
        "day_master_strength_score".to_string(),
        json!(chart.strength.score),
    );
    f.insert(
        "day_master_de_ling".to_string(),
        json!(chart.strength.de_ling),
    );
    f.insert("day_master_roots".to_string(), json!(chart.strength.roots));
    f.insert(
        "day_master_supports".to_string(),
        json!(chart.strength.supports),
    );
    insert_str(f, "strength_method", &chart.strength.method);
    f.insert("strength_de_di".to_string(), json!(chart.strength.de_di));
    f.insert("strength_de_shi".to_string(), json!(chart.strength.de_shi));
    f.insert(
        "strength_breakdown".to_string(),
        json!(chart.strength.breakdown),
    );
}

fn insert_xunkong_dayun_facts(f: &mut Map<String, Value>, chart: &Chart, gzs: &[GanZhi; 4]) {
    let empty_branches: Vec<String> = gzs[2]
        .xun_kong()
        .iter()
        .map(|b| b.name().to_string())
        .collect();
    f.insert("empty_branches".to_string(), json!(empty_branches));
    let empty_hits = unique_strings(
        chart
            .shensha
            .iter()
            .filter(|s| s.name == "空亡")
            .map(|s| format!("{}({})", s.target, s.value)),
    );
    f.insert("empty_hits".to_string(), json!(empty_hits));

    match &chart.dayun {
        Some(d) => {
            f.insert("dayun_direction".to_string(), json!(d.direction));
            f.insert(
                "dayun_pillars".to_string(),
                json!(
                    d.steps
                        .iter()
                        .map(|s| s.gan_zhi.clone())
                        .collect::<Vec<_>>()
                ),
            );
        }
        None => {
            f.insert("dayun_direction".to_string(), Value::Null);
            f.insert("dayun_pillars".to_string(), json!([]));
        }
    }
}
