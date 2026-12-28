//! 批语文案 lint：检查白话讲解缺失、绝对化 / 恐吓词、字数与术语密度。

use crate::rules::JudgmentRule;

const FORBIDDEN_WORDS: [&str; 16] = [
    "必有",
    "必定",
    "必然",
    "注定",
    "血光",
    "短命",
    "夭折",
    "克死",
    "克夫",
    "克妻",
    "必离婚",
    "必死",
    "大凶",
    "凶多吉少",
    "在劫难逃",
    "绝对会",
];

const TRADITIONAL_TERMS: [&str; 14] = [
    "七杀", "正官", "偏印", "正印", "食神", "伤官", "比肩", "劫财", "正财", "偏财", "用神", "格局",
    "流年", "大运",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintSeverity {
    Warning,
    Error,
}

impl LintSeverity {
    pub fn name(self) -> &'static str {
        match self {
            LintSeverity::Warning => "警告",
            LintSeverity::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintIssue {
    pub rule_code: String,
    pub severity: LintSeverity,
    pub message: String,
}

impl LintIssue {
    pub fn is_error(&self) -> bool {
        self.severity == LintSeverity::Error
    }
}

/// 按“白话优先”规范检查一批规则：错误项必须修，警告项建议人工复核。
pub fn lint_rules(rules: &[JudgmentRule]) -> Vec<LintIssue> {
    let mut issues = Vec::new();
    for rule in rules {
        lint_rule(rule, &mut issues);
    }
    issues
}

/// 提取模板中的 `{fact}` 占位符（不校验是否存在）。
pub fn extract_placeholders(template: &str) -> Vec<String> {
    let chars: Vec<char> = template.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{'
            && let Some(rel_end) = chars[i + 1..].iter().position(|c| *c == '}')
        {
            let end = i + 1 + rel_end;
            let name: String = chars[i + 1..end].iter().collect();
            out.push(name.trim().to_string());
            i = end + 1;
            continue;
        }
        i += 1;
    }
    out
}

fn check_placeholders(rule: &JudgmentRule, issues: &mut Vec<LintIssue>) {
    for (field, template) in [("text", &rule.text), ("explain", &rule.explain)] {
        let chars: Vec<char> = template.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '{' => {
                    let Some(rel_end) = chars[i + 1..].iter().position(|c| *c == '}') else {
                        issues.push(LintIssue {
                            rule_code: rule.code.clone(),
                            severity: LintSeverity::Error,
                            message: format!("{field} 中的占位符缺少右花括号"),
                        });
                        break;
                    };
                    let end = i + 1 + rel_end;
                    let name: String = chars[i + 1..end].iter().collect();
                    let name = name.trim();
                    if name.is_empty()
                        || name.contains('{')
                        || name.chars().any(char::is_whitespace)
                    {
                        issues.push(LintIssue {
                            rule_code: rule.code.clone(),
                            severity: LintSeverity::Error,
                            message: format!("{field} 中的占位符格式非法：{{{name}}}"),
                        });
                    }
                    i = end + 1;
                }
                '}' => {
                    issues.push(LintIssue {
                        rule_code: rule.code.clone(),
                        severity: LintSeverity::Error,
                        message: format!("{field} 中存在多余的右花括号"),
                    });
                    i += 1;
                }
                _ => i += 1,
            }
        }
    }
}

fn lint_rule(rule: &JudgmentRule, issues: &mut Vec<LintIssue>) {
    if rule.text.trim().is_empty() {
        issues.push(LintIssue {
            rule_code: rule.code.clone(),
            severity: LintSeverity::Error,
            message: "缺少正文（text）".to_string(),
        });
    }
    check_placeholders(rule, issues);
    let explain = rule.explain.trim();
    if explain.is_empty() {
        issues.push(LintIssue {
            rule_code: rule.code.clone(),
            severity: LintSeverity::Error,
            message: "缺少白话讲解（explain）".to_string(),
        });
        return;
    }

    for word in FORBIDDEN_WORDS {
        if explain.contains(word) || rule.text.contains(word) {
            issues.push(LintIssue {
                rule_code: rule.code.clone(),
                severity: LintSeverity::Error,
                message: format!("含绝对化 / 恐吓词：{word}"),
            });
        }
    }

    let length = explain.chars().count();
    if !(30..=200).contains(&length) {
        issues.push(LintIssue {
            rule_code: rule.code.clone(),
            severity: LintSeverity::Warning,
            message: format!("白话讲解字数 {length}（偏离建议的 60–120 字较大）"),
        });
    }

    let term_hits: usize = TRADITIONAL_TERMS
        .iter()
        .map(|term| explain.matches(term).count())
        .sum();
    if term_hits > 3 {
        issues.push(LintIssue {
            rule_code: rule.code.clone(),
            severity: LintSeverity::Warning,
            message: format!("白话讲解术语偏多（{term_hits} 处），建议再白话一些"),
        });
    }
}

/// 返回错误级 lint 数量，供 CI 与 `db validate-rules` 判断是否阻断。
pub fn error_count(issues: &[LintIssue]) -> usize {
    issues.iter().filter(|issue| issue.is_error()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(code: &str, text: &str, explain: &str) -> JudgmentRule {
        JudgmentRule {
            id: None,
            code: code.to_string(),
            category: "格局".to_string(),
            title: "测试".to_string(),
            condition: serde_json::json!({"fact":"day_stem","op":"eq","value":"甲"}),
            text: text.to_string(),
            explain: explain.to_string(),
            source: None,
            source_type: "compiled".to_string(),
            priority: 10,
            enabled: true,
            tags: vec![],
        }
    }

    #[test]
    fn flags_missing_explain_and_forbidden_words() {
        let rules = vec![
            rule("missing", "原文", ""),
            rule("scary", "原文", "这种情况必然会有血光之灾，需要立刻化解。"),
        ];
        let issues = lint_rules(&rules);
        assert!(
            issues
                .iter()
                .any(|i| i.rule_code == "missing" && i.is_error())
        );
        assert!(
            issues
                .iter()
                .any(|i| i.rule_code == "scary" && i.message.contains("必然"))
        );
        assert!(error_count(&issues) >= 2);
    }

    #[test]
    fn warns_on_short_explain_and_term_density() {
        let rules = vec![rule(
            "dense",
            "原文",
            "七杀、正官、偏印、正印、食神、伤官同时出现，需要结合全局看。",
        )];
        let issues = lint_rules(&rules);
        assert!(
            issues
                .iter()
                .any(|i| i.message.contains("术语偏多") && !i.is_error())
        );
        assert_eq!(error_count(&issues), 0);
    }

    #[test]
    fn flags_empty_text_and_bad_placeholders() {
        let rules = vec![
            rule(
                "empty-text",
                "",
                "这里是一段完整可读的白话说明，用来测试空正文会被拦截。",
            ),
            rule(
                "bad-placeholder",
                "原文",
                "这里引用了{day_stem}和{不完整，需要检查。",
            ),
        ];
        let issues = lint_rules(&rules);
        assert!(
            issues
                .iter()
                .any(|i| i.rule_code == "empty-text" && i.is_error())
        );
        assert!(
            issues
                .iter()
                .any(|i| i.rule_code == "bad-placeholder" && i.is_error())
        );
        assert_eq!(
            extract_placeholders("日主{day_stem}，五行{five_elements_scores.木}"),
            vec![
                "day_stem".to_string(),
                "five_elements_scores.木".to_string()
            ]
        );
    }

    #[test]
    fn clean_rule_has_no_issues() {
        let rules = vec![rule(
            "clean",
            "原文",
            "这类组合通常表示你做事有主见、愿意承担压力，适合把精力放在可以积累成果的方向上。",
        )];
        assert!(lint_rules(&rules).is_empty());
    }
}
