//! 批语显示模式：默认白话模式，专业模式保留原文、术语与出处细节。

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DisplayMode {
    /// 默认：优先展示白话讲解，原文与术语收进专业模式。
    #[default]
    Plain,
    /// 专业模式：同时展示原文、白话、编码、出处与优先级。
    Pro,
}

impl DisplayMode {
    pub const ALL: [DisplayMode; 2] = [DisplayMode::Plain, DisplayMode::Pro];

    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "plain" | "baihua" | "白话" | "白话模式" => Some(DisplayMode::Plain),
            "pro" | "professional" | "专业" | "专业模式" => Some(DisplayMode::Pro),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DisplayMode::Plain => "白话",
            DisplayMode::Pro => "专业",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            DisplayMode::Plain => "display-mode-plain",
            DisplayMode::Pro => "display-mode-pro",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chinese_and_english_modes() {
        assert_eq!(DisplayMode::parse("白话"), Some(DisplayMode::Plain));
        assert_eq!(DisplayMode::parse("plain"), Some(DisplayMode::Plain));
        assert_eq!(DisplayMode::parse("专业"), Some(DisplayMode::Pro));
        assert_eq!(DisplayMode::parse("pro"), Some(DisplayMode::Pro));
        assert_eq!(DisplayMode::parse("unknown"), None);
        assert_eq!(DisplayMode::default(), DisplayMode::Plain);
    }
}
