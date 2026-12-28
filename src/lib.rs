//! 命令行与桌面端壳层；排盘与批语核心见 [`baguabazi_core`]，存储层见 [`baguabazi_store`]。

pub mod cli;
pub mod gui;
pub mod places;

pub use baguabazi_core::{
    bazi, copy_lint, display_mode, facts, ganzhi, geju, interpreter, liunian, pattern_analysis,
    qisha, relations, render, report, rules, shensha, solar_terms, ten_god_match, true_solar,
};
pub use baguabazi_store as db;
