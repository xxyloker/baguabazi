//! 批语匹配：把规则库与排盘 facts 做匹配，输出命中的批语。

use crate::rules::{JudgmentRule, eval_condition, render_text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatchedJudgment {
    pub code: String,
    pub category: String,
    pub title: String,
    /// 已渲染占位符的正文。
    pub text: String,
    /// 已渲染占位符的白话讲解（可能为空）。
    pub explain: String,
    pub source: Option<String>,
    pub source_type: String,
    pub priority: i32,
    pub tags: Vec<String>,
    /// 白话主文案（explain 缺省时回退到 text）。
    #[serde(default)]
    pub plain: String,
    /// 命中的事实与条件依据。
    #[serde(default)]
    pub evidence: Vec<String>,
}

impl MatchedJudgment {
    /// 白话模式下的主文案：优先 plain / explain，缺失时回退到原文 text。
    pub fn plain_text(&self) -> &str {
        if !self.plain.trim().is_empty() {
            &self.plain
        } else if !self.explain.trim().is_empty() {
            &self.explain
        } else {
            &self.text
        }
    }
}

/// 匹配所有启用的规则，按优先级降序、分类、编码排序。
pub fn match_rules(rules: &[JudgmentRule], facts: &Value) -> Vec<MatchedJudgment> {
    let mut matched: Vec<MatchedJudgment> = rules
        .iter()
        .filter(|rule| rule.enabled && eval_condition(&rule.condition, facts))
        .map(|rule| {
            let text = render_text(&rule.text, facts);
            let explain = render_text(&rule.explain, facts);
            let plain = if explain.trim().is_empty() {
                text.clone()
            } else {
                explain.clone()
            };
            MatchedJudgment {
                code: rule.code.clone(),
                category: rule.category.clone(),
                title: rule.title.clone(),
                text,
                explain,
                source: rule.source.clone(),
                source_type: rule.source_type.clone(),
                priority: rule.priority,
                tags: rule.tags.clone(),
                plain,
                evidence: condition_evidence(&rule.condition, facts, &rule.code),
            }
        })
        .collect();

    matched.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.code.cmp(&b.code))
    });
    matched
}

fn evidence_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "—".to_string(),
        other => other.to_string(),
    }
}

fn condition_evidence(condition: &Value, facts: &Value, code: &str) -> Vec<String> {
    let mut out = Vec::new();
    collect_condition_evidence(condition, facts, &mut out);
    if out.is_empty() {
        out.push(format!("规则 {code} 的匹配条件已满足"));
    }
    out
}

fn collect_condition_evidence(condition: &Value, facts: &Value, out: &mut Vec<String>) {
    let Value::Object(map) = condition else {
        return;
    };
    if let Some(fact) = map.get("fact").and_then(Value::as_str) {
        let op = map.get("op").and_then(Value::as_str).unwrap_or("eq");
        let expected = map.get("value").cloned().unwrap_or(Value::Null);
        let rendered = crate::rules::lookup_fact(facts, fact)
            .map(evidence_value)
            .unwrap_or_else(|| format!("{op} {}", evidence_value(&expected)));
        out.push(format!("{fact}={rendered}"));
    }
    if let Some(all) = map.get("all").and_then(Value::as_array) {
        for item in all {
            collect_condition_evidence(item, facts, out);
        }
    }
    if let Some(any) = map.get("any").and_then(Value::as_array) {
        for item in any {
            collect_condition_evidence(item, facts, out);
        }
    }
    if let Some(not) = map.get("not") {
        collect_condition_evidence(not, facts, out);
    }
}

/// 按分类分组（保持每组内部的优先级顺序）。
pub fn group_by_category(matched: &[MatchedJudgment]) -> BTreeMap<String, Vec<MatchedJudgment>> {
    let mut grouped: BTreeMap<String, Vec<MatchedJudgment>> = BTreeMap::new();
    for item in matched {
        grouped
            .entry(item.category.clone())
            .or_default()
            .push(item.clone());
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_and_renders() {
        let rules = vec![
            JudgmentRule {
                id: None,
                code: "r1".into(),
                category: "日主".into(),
                title: "甲".into(),
                condition: json!({"fact":"day_stem","op":"eq","value":"甲"}),
                text: "日主{day_stem}".into(),
                explain: "甲木像大树".into(),
                source: Some("test".into()),
                source_type: "compiled".into(),
                priority: 10,
                enabled: true,
                tags: vec![],
            },
            JudgmentRule {
                id: None,
                code: "r2".into(),
                category: "神煞".into(),
                title: "桃花".into(),
                condition: json!({"fact":"shensha","op":"contains","value":"桃花"}),
                text: "带桃花".into(),
                explain: "桃花代表人缘与吸引力".into(),
                source: None,
                source_type: "compiled".into(),
                priority: 20,
                enabled: true,
                tags: vec![],
            },
        ];
        let facts = json!({"day_stem":"甲","shensha":["桃花"]});
        let matched = match_rules(&rules, &facts);
        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0].code, "r2"); // priority 更高
        assert_eq!(matched[1].text, "日主甲");
        assert_eq!(matched[1].explain, "甲木像大树");
    }
}
