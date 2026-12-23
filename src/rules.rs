//! 批语规则与条件 DSL。
//!
//! 条件 JSON 示例：
//! ```json
//! {"all":[
//!   {"fact":"day_stem","op":"eq","value":"甲"},
//!   {"fact":"ten_gods_visible","op":"contains","value":"正官"}
//! ]}
//! ```
//! 支持 `all` / `any` / `not` 组合，以及一个叶节点 `{fact, op, value}`。
//! 支持的 op：eq、ne、in、not_in、contains、contains_any、contains_all、
//! gte、gt、lte、lt、exists。

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JudgmentRule {
    #[serde(default)]
    pub id: Option<i64>,
    pub code: String,
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub condition: Value,
    pub text: String,
    /// 白话文讲解，便于非专业读者理解原批语。
    #[serde(default)]
    pub explain: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default = "default_source_type")]
    pub source_type: String,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_source_type() -> String {
    "compiled".to_string()
}

fn default_priority() -> i32 {
    100
}

fn default_enabled() -> bool {
    true
}

fn lookup_fact<'a>(facts: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return None;
    }
    let mut current = facts;
    for part in path.split('.') {
        current = current.as_object()?.get(part)?;
    }
    Some(current)
}

fn value_equals(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-9,
            _ => false,
        },
        _ => a == b,
    }
}

fn array_contains(array: &Value, item: &Value) -> bool {
    array
        .as_array()
        .map(|items| items.iter().any(|v| value_equals(v, item)))
        .unwrap_or(false)
}

fn as_f64_pair(actual: &Value, expected: &Value) -> Option<(f64, f64)> {
    Some((actual.as_f64()?, expected.as_f64()?))
}

fn eval_op(actual: Option<&Value>, op: &str, expected: &Value) -> bool {
    if op == "exists" {
        let want = expected.as_bool().unwrap_or(true);
        let exists = actual.map(|v| !v.is_null()).unwrap_or(false);
        return exists == want;
    }

    let Some(actual) = actual else {
        return false;
    };
    if actual.is_null() {
        return false;
    }

    match op {
        "eq" => value_equals(actual, expected),
        "ne" => !value_equals(actual, expected),
        "in" | "not_in" => {
            let Some(items) = expected.as_array() else {
                return false;
            };
            let contained = items.iter().any(|item| value_equals(item, actual));
            if op == "in" { contained } else { !contained }
        }
        "contains" => match actual {
            Value::Array(_) => array_contains(actual, expected),
            Value::String(s) => expected.as_str().map(|e| s.contains(e)).unwrap_or(false),
            _ => false,
        },
        "contains_any" => {
            let Some(expected_items) = expected.as_array() else {
                return false;
            };
            expected_items.iter().any(|item| {
                array_contains(actual, item)
                    || match actual {
                        Value::String(s) => item.as_str().map(|i| s.contains(i)).unwrap_or(false),
                        _ => false,
                    }
            })
        }
        "contains_all" => {
            let Some(expected_items) = expected.as_array() else {
                return false;
            };
            expected_items
                .iter()
                .all(|item| array_contains(actual, item))
        }
        "gte" => as_f64_pair(actual, expected)
            .map(|(a, b)| a >= b)
            .unwrap_or(false),
        "gt" => as_f64_pair(actual, expected)
            .map(|(a, b)| a > b)
            .unwrap_or(false),
        "lte" => as_f64_pair(actual, expected)
            .map(|(a, b)| a <= b)
            .unwrap_or(false),
        "lt" => as_f64_pair(actual, expected)
            .map(|(a, b)| a < b)
            .unwrap_or(false),
        _ => false,
    }
}

const CONDITION_KEYS: [&str; 6] = ["all", "any", "not", "fact", "op", "value"];
const VALID_OPS: [&str; 12] = [
    "eq",
    "ne",
    "in",
    "not_in",
    "contains",
    "contains_any",
    "contains_all",
    "gte",
    "gt",
    "lte",
    "lt",
    "exists",
];

/// 校验条件 DSL 结构；非法条件返回错误，避免拼写错误静默匹配全部。
pub fn validate_condition(condition: &Value) -> Result<()> {
    validate_condition_at(condition, "$")
}

fn validate_condition_at(condition: &Value, path: &str) -> Result<()> {
    let Value::Object(map) = condition else {
        bail!("{path}: 条件必须是 JSON 对象");
    };
    if map.is_empty() {
        bail!("{path}: 条件不能为空对象");
    }
    if map.contains_key("fact") {
        for key in map.keys() {
            if !matches!(key.as_str(), "fact" | "op" | "value") {
                bail!("{path}: 未知条件键 `{key}`");
            }
        }
        let Some(fact) = map.get("fact").and_then(Value::as_str) else {
            bail!("{path}.fact 必须是非空字符串");
        };
        if fact.trim().is_empty() {
            bail!("{path}.fact 不能为空");
        }
        let op = match map.get("op") {
            Some(Value::String(op)) => op.as_str(),
            Some(_) => bail!("{path}.op 必须是字符串"),
            None => "eq",
        };
        if !VALID_OPS.contains(&op) {
            bail!("{path}.op 不支持：`{op}`");
        }
        match op {
            "exists" => {
                if let Some(value) = map.get("value")
                    && !value.is_boolean()
                {
                    bail!("{path}.value 在 `exists` 下必须是布尔值");
                }
            }
            "in" | "not_in" | "contains_any" | "contains_all" => {
                let Some(value) = map.get("value") else {
                    bail!("{path}: `{op}` 缺少 value");
                };
                if !value.is_array() {
                    bail!("{path}.value 在 `{op}` 下必须是数组");
                }
            }
            "gte" | "gt" | "lte" | "lt" => {
                let Some(value) = map.get("value") else {
                    bail!("{path}: `{op}` 缺少 value");
                };
                if !value.is_number() {
                    bail!("{path}.value 在 `{op}` 下必须是数字");
                }
            }
            _ => {
                if !map.contains_key("value") {
                    bail!("{path}: `{op}` 缺少 value");
                }
            }
        }
        return Ok(());
    }

    for key in map.keys() {
        if !matches!(key.as_str(), "all" | "any" | "not") {
            bail!("{path}: 未知条件键 `{key}`（只允许 all/any/not 或 fact）");
        }
    }
    if let Some(all) = map.get("all") {
        let Some(items) = all.as_array() else {
            bail!("{path}.all 必须是数组");
        };
        for (index, item) in items.iter().enumerate() {
            validate_condition_at(item, &format!("{path}.all[{index}]"))?;
        }
    }
    if let Some(any) = map.get("any") {
        let Some(items) = any.as_array() else {
            bail!("{path}.any 必须是数组");
        };
        for (index, item) in items.iter().enumerate() {
            validate_condition_at(item, &format!("{path}.any[{index}]"))?;
        }
    }
    if let Some(not) = map.get("not") {
        validate_condition_at(not, &format!("{path}.not"))?;
    }
    Ok(())
}

/// 校验整批批语规则的条件结构。
pub fn validate_rules(rules: &[JudgmentRule]) -> Result<()> {
    for rule in rules {
        validate_condition(&rule.condition)
            .with_context(|| format!("批语规则 {} 的条件非法", rule.code))?;
    }
    Ok(())
}

/// 按 facts 求值条件。空条件 / null 条件恒为真；未知条件键恒为假。
pub fn eval_condition(condition: &Value, facts: &Value) -> bool {
    match condition {
        Value::Null => true,
        Value::Bool(b) => *b,
        Value::Object(map) => {
            if map.is_empty() {
                return true;
            }
            if map
                .keys()
                .any(|key| !CONDITION_KEYS.contains(&key.as_str()))
            {
                return false;
            }
            if map.contains_key("fact") && !map.get("fact").is_some_and(Value::is_string) {
                return false;
            }
            let mut result = true;

            if let Some(all) = map.get("all") {
                result &= all
                    .as_array()
                    .map(|arr| arr.iter().all(|c| eval_condition(c, facts)))
                    .unwrap_or(false);
            }
            if let Some(any) = map.get("any") {
                result &= any
                    .as_array()
                    .map(|arr| arr.iter().any(|c| eval_condition(c, facts)))
                    .unwrap_or(false);
            }
            if let Some(not) = map.get("not") {
                result &= !eval_condition(not, facts);
            }
            if let Some(fact) = map.get("fact").and_then(Value::as_str) {
                let op = map.get("op").and_then(Value::as_str).unwrap_or("eq");
                let expected = map.get("value").cloned().unwrap_or(Value::Null);
                let actual = lookup_fact(facts, fact);
                result &= eval_op(actual, op, &expected);
            }

            result
        }
        _ => false,
    }
}

fn scalar_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// 把文本中的 `{fact_key}` 替换成 facts 中的值（找不到时原样保留）。
pub fn render_text(template: &str, facts: &Value) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::with_capacity(template.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{'
            && let Some(rel_end) = chars[i + 1..].iter().position(|c| *c == '}')
        {
            let end = i + 1 + rel_end;
            let path: String = chars[i + 1..end].iter().collect();
            if let Some(value) = lookup_fact(facts, path.trim())
                && !value.is_null()
            {
                out.push_str(&scalar_to_string(value));
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn facts() -> Value {
        json!({
            "day_stem": "甲",
            "ten_gods_visible": ["正官", "食神"],
            "shensha": ["天乙贵人", "桃花"],
            "missing_elements": [],
            "five_elements_scores": {"木": 2.5, "金": 0.5},
            "gender": null,
            "day_master_strength": "偏旺"
        })
    }

    #[test]
    fn leaf_and_combinators() {
        let f = facts();
        assert!(eval_condition(
            &json!({"fact":"day_stem","op":"eq","value":"甲"}),
            &f
        ));
        assert!(!eval_condition(
            &json!({"fact":"day_stem","op":"eq","value":"乙"}),
            &f
        ));
        assert!(eval_condition(
            &json!({"fact":"day_stem","op":"in","value":["甲","乙"]}),
            &f
        ));
        assert!(eval_condition(
            &json!({"fact":"ten_gods_visible","op":"contains","value":"正官"}),
            &f
        ));
        assert!(eval_condition(
            &json!({"fact":"ten_gods_visible","op":"contains_all","value":["正官","食神"]}),
            &f
        ));
        assert!(eval_condition(
            &json!({"fact":"five_elements_scores.木","op":"gte","value":2.0}),
            &f
        ));
        assert!(eval_condition(
            &json!({"all":[
                {"fact":"day_stem","op":"eq","value":"甲"},
                {"fact":"shensha","op":"contains","value":"桃花"}
            ]}),
            &f
        ));
        assert!(eval_condition(
            &json!({"any":[
                {"fact":"day_stem","op":"eq","value":"乙"},
                {"fact":"day_master_strength","op":"eq","value":"偏旺"}
            ]}),
            &f
        ));
        assert!(eval_condition(
            &json!({"not":{"fact":"day_stem","op":"eq","value":"乙"}}),
            &f
        ));
        assert!(eval_condition(
            &json!({"fact":"gender","op":"exists","value":false}),
            &f
        ));
    }

    #[test]
    fn validates_and_rejects_bad_conditions() {
        let f = facts();
        assert!(
            validate_condition(&json!({
                "all": [
                    {"fact":"day_stem","op":"eq","value":"甲"},
                    {"not":{"fact":"gender","op":"exists","value":true}}
                ]
            }))
            .is_ok()
        );
        assert!(validate_condition(&json!({"alll": []})).is_err());
        assert!(validate_condition(&json!({"fact":"day_stem","op":"bad","value":"甲"})).is_err());
        assert!(
            validate_condition(&json!({"fact":"shensha","op":"not_in","value":"桃花"})).is_err()
        );
        assert!(!eval_condition(&json!({"alll": []}), &f));
        assert!(!eval_condition(
            &json!({"fact":"shensha","op":"not_in","value":"桃花"}),
            &f
        ));
    }

    #[test]
    fn render_placeholders() {
        let f = facts();
        assert_eq!(
            render_text("日主{day_stem}，五行木分{five_elements_scores.木}", &f),
            "日主甲，五行木分2.5"
        );
        assert_eq!(render_text("未知{no_such_key}", &f), "未知{no_such_key}");
    }
}
