//! 命令行入口与子命令处理。

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::Value;

use std::collections::BTreeMap;
use std::fs;

use crate::bazi::{self, ChartOptions, DayBoundary, Gender, StrengthMethod};
use crate::display_mode::DisplayMode;
use crate::rules::{self, JudgmentRule};
use crate::{copy_lint, db, gui, interpreter, liunian, render, report};

#[derive(Parser, Debug)]
#[command(
    name = "baguabazi",
    version,
    about = "八字排盘引擎与批语库（PostgreSQL）",
    long_about = None
)]
struct Cli {
    /// 存储连接串；默认本地 SQLite（BAGUABAZI_DB 可改路径）；sqlite:path 指定 SQLite，postgres:// 或 host=... 启用 PostgreSQL
    #[arg(long, global = true)]
    dsn: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// 八字排盘（仅引擎，不访问数据库）
    Paipan {
        /// 出生时间（北京时间）："2000-01-01 00:00" 或 "2000-01-01T00:00:00"
        #[arg(short, long)]
        datetime: String,
        /// 性别：男/女（提供后才排大运）
        #[arg(short, long)]
        gender: Option<String>,
        /// 换日规则：zichu（23 点换日，默认）或 midnight（0 点换日）
        #[arg(long, default_value = "zichu")]
        day_boundary: String,
        /// 仅 midnight 模式：晚子时的时干按次日日干起
        #[arg(long)]
        midnight_next_day_stem: bool,
        /// 出生地经度（东经为正，如 116.4）；提供后启用真太阳时校正
        #[arg(long)]
        longitude: Option<f64>,
        /// 旺衰算法：simple（简单粗评，默认）或 weighted（加权粗评）
        #[arg(long, default_value = "simple")]
        strength_method: String,
        /// 查询某公历年的流年信息（如 2026）
        #[arg(long)]
        year: Option<i32>,
        /// 输出 Markdown 报告
        #[arg(long)]
        markdown: bool,
        /// 输出 JSON
        #[arg(long)]
        json: bool,
        /// 批语/分析显示模式：plain（默认白话）或 pro（保留依据与术语）
        #[arg(long, default_value = "plain")]
        mode: String,
    },
    /// 数据库操作
    Db {
        #[command(subcommand)]
        command: DbCommands,
    },
    /// 排盘 + 从数据库匹配批语
    Judge {
        #[arg(short, long)]
        datetime: String,
        #[arg(short, long)]
        gender: Option<String>,
        #[arg(long, default_value = "zichu")]
        day_boundary: String,
        #[arg(long)]
        midnight_next_day_stem: bool,
        /// 出生地经度（东经为正，如 116.4）；提供后启用真太阳时校正
        #[arg(long)]
        longitude: Option<f64>,
        /// 旺衰算法：simple（简单粗评，默认）或 weighted（加权粗评）
        #[arg(long, default_value = "simple")]
        strength_method: String,
        /// 查询某公历年的流年信息（如 2026）
        #[arg(long)]
        year: Option<i32>,
        /// 只匹配某个分类（日主 / 十神 / 神煞 / 五行 / 关系 / 日支 / 旺衰 / 格局 / 用神 / 十二长生）
        #[arg(long)]
        category: Option<String>,
        /// 把本次排盘结果保存到 chart_records 表
        #[arg(long)]
        save: bool,
        /// 输出 Markdown 报告
        #[arg(long)]
        markdown: bool,
        /// 输出 JSON
        #[arg(long)]
        json: bool,
        /// 批语显示模式：plain（默认白话）或 pro（保留原文与术语）
        #[arg(long, default_value = "plain")]
        mode: String,
    },
    /// 启动 GPUI 桌面界面
    Gui,
}

#[derive(Subcommand, Debug)]
enum DbCommands {
    /// 创建/更新表结构
    Init,
    /// 初始化并灌入内置批语库与省市坐标（一条命令完成）
    Setup,
    /// 校验内置与数据库中的批语规则
    ValidateRules,
    /// 导出批语规则为 JSON 文件
    ExportRules { path: String },
    /// 从 JSON 文件导入批语规则（按 code upsert）
    ImportRules { path: String },
    /// 把内置批语库 upsert 进数据库（会先确保表存在）
    Seed,
    /// 列出数据库中的批语规则
    Rules {
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// 统计数据库中的批语规则数量
    Stats,
    /// 列出已保存的排盘记录
    Records {
        #[arg(long, default_value_t = 20)]
        limit: i64,
        #[arg(long)]
        json: bool,
    },
    /// 删除一条排盘记录
    DeleteRecord { id: i64 },
}

fn parse_gender(gender: Option<String>) -> Result<Option<Gender>> {
    match gender {
        None => Ok(None),
        Some(value) => Gender::parse(&value)
            .map(Some)
            .ok_or_else(|| anyhow!("无法识别性别：{value}（可用：男 / 女）")),
    }
}

fn build_options(
    day_boundary: &str,
    midnight_next_day_stem: bool,
    longitude: Option<f64>,
    strength_method: &str,
) -> Result<ChartOptions> {
    let boundary = DayBoundary::parse(day_boundary)
        .ok_or_else(|| anyhow!("无法识别换日规则：{day_boundary}（可用：zichu / midnight）"))?;
    if boundary == DayBoundary::ZiChu && midnight_next_day_stem {
        return Err(anyhow!(
            "--midnight-next-day-stem 仅在 --day-boundary midnight 下生效"
        ));
    }
    let method = StrengthMethod::parse(strength_method)
        .ok_or_else(|| anyhow!("无法识别旺衰算法：{strength_method}（可用：simple / weighted）"))?;
    Ok(ChartOptions {
        day_boundary: boundary,
        midnight_hour_from_next_day: midnight_next_day_stem,
        longitude,
        strength_method: method,
    })
}

#[derive(Serialize)]
struct JudgeOutput {
    chart: bazi::Chart,
    facts: Value,
    judgments: Vec<interpreter::MatchedJudgment>,
    liunian: Option<liunian::LiunianInfo>,
    record_id: Option<i64>,
}

struct JudgeRequest<'a> {
    dsn: Option<&'a str>,
    datetime: &'a str,
    gender: Option<Gender>,
    opts: &'a ChartOptions,
    category: Option<&'a str>,
    save: bool,
    year: Option<i32>,
    markdown: bool,
    json: bool,
    mode: DisplayMode,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    let dsn = cli.dsn.clone();

    match cli.command {
        Commands::Gui => gui::run(dsn),
        Commands::Paipan {
            datetime,
            gender,
            day_boundary,
            midnight_next_day_stem,
            longitude,
            strength_method,
            year,
            markdown,
            json,
            mode,
        } => {
            let opts = build_options(
                &day_boundary,
                midnight_next_day_stem,
                longitude,
                &strength_method,
            )?;
            let gender = parse_gender(gender)?;
            let mode = DisplayMode::parse(&mode)
                .ok_or_else(|| anyhow!("无法识别显示模式：{mode}（可用：plain / pro）"))?;
            run_paipan(&datetime, gender, &opts, year, markdown, json, mode)
        }
        Commands::Db { command } => run_db(dsn.as_deref(), command),
        Commands::Judge {
            datetime,
            gender,
            day_boundary,
            midnight_next_day_stem,
            longitude,
            strength_method,
            year,
            category,
            save,
            markdown,
            json,
            mode,
        } => {
            let opts = build_options(
                &day_boundary,
                midnight_next_day_stem,
                longitude,
                &strength_method,
            )?;
            let gender = parse_gender(gender)?;
            let mode = DisplayMode::parse(&mode)
                .ok_or_else(|| anyhow!("无法识别批语显示模式：{mode}（可用：plain / pro）"))?;
            run_judge(JudgeRequest {
                dsn: dsn.as_deref(),
                datetime: &datetime,
                gender,
                opts: &opts,
                category: category.as_deref(),
                save,
                year,
                markdown,
                json,
                mode,
            })
        }
    }
}

fn run_paipan(
    datetime: &str,
    gender: Option<Gender>,
    opts: &ChartOptions,
    year: Option<i32>,
    markdown: bool,
    json: bool,
    mode: DisplayMode,
) -> Result<()> {
    let chart = bazi::compute_chart_from_str(datetime, gender, opts)?;
    let liunian = match year {
        Some(year) => Some(liunian::for_year(&chart, year)?),
        None => None,
    };
    if json {
        if let Some(info) = &liunian {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "chart": chart,
                    "liunian": info,
                }))?
            );
        } else {
            println!("{}", serde_json::to_string_pretty(&chart)?);
        }
    } else if markdown {
        print!("{}", report::chart_to_markdown(&chart, mode));
        if let Some(info) = &liunian {
            print!("{}", report::liunian_to_markdown(info, mode));
        }
    } else {
        print!("{}", render::chart_to_text(&chart, mode));
        if let Some(info) = &liunian {
            print!("{}", render::liunian_to_text(info, mode));
        }
    }
    Ok(())
}

fn print_rule_coverage(label: &str, rules: &[JudgmentRule]) {
    let mut by_category: BTreeMap<&str, usize> = BTreeMap::new();
    let mut by_source: BTreeMap<&str, usize> = BTreeMap::new();
    for rule in rules {
        *by_category.entry(rule.category.as_str()).or_default() += 1;
        *by_source.entry(rule.source_type.as_str()).or_default() += 1;
    }
    let categories = by_category
        .iter()
        .map(|(key, count)| format!("{key}:{count}"))
        .collect::<Vec<_>>()
        .join("、");
    let sources = by_source
        .iter()
        .map(|(key, count)| format!("{key}:{count}"))
        .collect::<Vec<_>>()
        .join("、");
    println!("{label}分类覆盖：{categories}");
    println!("{label}来源分类：{sources}");
}

fn parse_import_rules(text: &str, path: &str) -> Result<Vec<JudgmentRule>> {
    let rules: Vec<JudgmentRule> =
        serde_json::from_str(text).with_context(|| format!("解析规则文件失败：{path}"))?;
    rules::validate_rules(&rules)?;
    let issues = copy_lint::lint_rules(&rules);
    if let Some(issue) = issues.iter().find(|issue| issue.is_error()) {
        bail!(
            "规则 {} 文案 lint 未通过：{}",
            issue.rule_code,
            issue.message
        );
    }
    Ok(rules)
}

fn validate_rules_command(dsn: Option<&str>) -> Result<()> {
    let embedded = db::load_seed_rules().context("校验内置批语规则失败")?;
    println!("内置规则 {} 条，条件结构校验通过", embedded.len());
    print_rule_coverage("内置", &embedded);
    check_copy_lint("内置", &embedded)?;
    if let Ok(mut client) = db::connect(dsn) {
        let db_rules = db::load_rules(&mut client, None)?;
        println!("数据库规则 {} 条，条件结构校验通过", db_rules.len());
        print_rule_coverage("数据库", &db_rules);
        check_copy_lint("数据库", &db_rules)?;
        let conflicts = rules::find_conflicts(&db_rules);
        if conflicts.is_empty() {
            println!("未发现疑似冲突规则");
        } else {
            println!("发现 {} 组疑似冲突规则：", conflicts.len());
            for (a, b) in conflicts {
                println!("  - {a} <> {b}");
            }
        }
    } else {
        println!("数据库不可用，仅校验内置规则");
    }
    Ok(())
}

fn check_copy_lint(label: &str, rules: &[JudgmentRule]) -> Result<()> {
    let issues = copy_lint::lint_rules(rules);
    let errors = copy_lint::error_count(&issues);
    if issues.is_empty() {
        println!("{label}文案 lint 通过");
    } else {
        println!(
            "{label}文案 lint 发现 {} 个问题（错误 {errors} 个）：",
            issues.len()
        );
        for issue in &issues {
            println!(
                "  - [{}] {}：{}",
                issue.severity.name(),
                issue.rule_code,
                issue.message
            );
        }
    }
    if errors > 0 {
        bail!("{label}文案 lint 发现 {errors} 个错误");
    }
    Ok(())
}

fn run_db(dsn: Option<&str>, command: DbCommands) -> Result<()> {
    if matches!(command, DbCommands::ValidateRules) {
        return validate_rules_command(dsn);
    }
    let mut client = db::connect(dsn)?;
    match command {
        DbCommands::ValidateRules => unreachable!(),
        DbCommands::Init => {
            let applied = db::init_schema(&mut client)?;
            println!(
                "表结构已就绪（本次执行 {applied} 个迁移；judgment_rules / chart_records / provinces / cities）"
            );
        }
        DbCommands::Setup => {
            let applied = db::init_schema(&mut client)?;
            let count = db::seed_embedded(&mut client)?;
            let (provinces, cities) = db::seed_embedded_places(&mut client)?;
            println!(
                "数据库初始化完成：执行 {applied} 个迁移，写入 {count} 条批语规则，{provinces} 个省级行政区、{cities} 个城市"
            );
        }
        DbCommands::Seed => {
            db::init_schema(&mut client)?;
            let count = db::seed_embedded(&mut client)?;
            let (provinces, cities) = db::seed_embedded_places(&mut client)?;
            println!("已写入/更新 {count} 条批语规则（按 code upsert）");
            println!("已写入/更新 {provinces} 个省级行政区、{cities} 个城市坐标（按名称 upsert）");
        }
        DbCommands::ExportRules { path } => {
            let rules = db::load_rules(&mut client, None)?;
            let json = serde_json::to_string_pretty(&rules)?;
            fs::write(&path, json).with_context(|| format!("写入规则文件失败：{path}"))?;
            println!("已导出 {} 条规则到 {path}", rules.len());
        }
        DbCommands::ImportRules { path } => {
            let text =
                fs::read_to_string(&path).with_context(|| format!("读取规则文件失败：{path}"))?;
            let rules = parse_import_rules(&text, &path)?;
            let count = db::seed_rules(&mut client, &rules)?;
            println!("已导入/更新 {count} 条批语规则（按 code upsert）");
        }
        DbCommands::Rules { category, json } => {
            let rules = db::load_rules(&mut client, category.as_deref()).with_context(
                || "读取批语规则失败；请先运行：baguabazi db setup 或 db init && db seed",
            )?;
            if json {
                println!("{}", serde_json::to_string_pretty(&rules)?);
            } else {
                println!("共 {} 条规则", rules.len());
                for rule in &rules {
                    println!(
                        "{:>4}  [{:<4}]  {:<32}  {}  (priority={}){}",
                        rule.id.unwrap_or(0),
                        rule.category,
                        rule.code,
                        rule.title,
                        rule.priority,
                        if rule.enabled { "" } else { " [disabled]" }
                    );
                }
            }
        }
        DbCommands::Stats => {
            println!("批语规则总数：{}", db::count_rules(&mut client)?);
        }
        DbCommands::Records { limit, json } => {
            let records = db::list_chart_records(&mut client, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&records)?);
            } else if records.is_empty() {
                println!("暂无排盘记录");
            } else {
                println!("共 {} 条记录", records.len());
                for record in &records {
                    println!(
                        "#{:<5} {}  性别：{}  换日：{}  保存于 {}",
                        record.id,
                        record.input_datetime,
                        record.gender.as_deref().unwrap_or("未提供"),
                        record.day_boundary,
                        record.created_at
                    );
                }
            }
        }
        DbCommands::DeleteRecord { id } => {
            if db::delete_chart_record(&mut client, id)? {
                println!("已删除排盘记录 #{id}");
            } else {
                println!("未找到排盘记录 #{id}");
            }
        }
    }
    Ok(())
}

fn run_judge(req: JudgeRequest<'_>) -> Result<()> {
    let chart = bazi::compute_chart_from_str(req.datetime, req.gender, req.opts)?;
    let facts = crate::facts::build_facts(&chart);
    let rules = db::load_rules_fallback(req.dsn, req.category)?;
    let matched = interpreter::match_rules(&rules, &facts);
    let liunian = match req.year {
        Some(year) => Some(liunian::for_year(&chart, year)?),
        None => None,
    };
    let record_id = if req.save {
        let mut client = db::connect(req.dsn)?;
        let chart_value = serde_json::to_value(&chart)?;
        let gender_text = chart.input.gender.map(|g| g.name());
        Some(db::save_chart_record(
            &mut client,
            &chart.input.datetime,
            gender_text,
            chart.input.day_boundary.name(),
            &chart_value,
        )?)
    } else {
        None
    };
    if req.json {
        let output = JudgeOutput {
            chart,
            facts,
            judgments: matched,
            liunian,
            record_id,
        };
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else if req.markdown {
        print!("{}", report::chart_to_markdown(&chart, req.mode));
        if let Some(info) = &liunian {
            print!("{}", report::liunian_to_markdown(info, req.mode));
        }
        println!();
        print!("{}", report::judgments_to_markdown(&matched, req.mode));
        if let Some(id) = record_id {
            println!("\n已保存排盘记录 #{id}");
        }
    } else {
        print!("{}", render::chart_to_text(&chart, req.mode));
        if let Some(info) = &liunian {
            print!("{}", render::liunian_to_text(info, req.mode));
        }
        println!();
        print!("{}", render::judgments_to_text(&matched, req.mode));
        if let Some(id) = record_id {
            println!("\n已保存排盘记录 #{id}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule() -> JudgmentRule {
        JudgmentRule {
            id: None,
            code: "test-import".into(),
            category: "格局".into(),
            title: "测试规则".into(),
            condition: serde_json::json!({"fact":"pattern","op":"eq","value":"正财格"}),
            text: "测试文本".into(),
            explain: "测试讲解".into(),
            source: None,
            source_type: "compiled".into(),
            priority: 1,
            enabled: true,
            tags: vec![],
        }
    }

    #[test]
    fn parse_import_rules_validates_before_database() {
        let valid = serde_json::to_string(&vec![sample_rule()]).unwrap();
        let rules = parse_import_rules(&valid, "rules.json").unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].code, "test-import");

        let err = parse_import_rules("not json", "bad.json").unwrap_err();
        assert!(err.to_string().contains("解析规则文件失败"));

        let mut bad_rule = sample_rule();
        bad_rule.condition = serde_json::json!({"alll": []});
        let invalid = serde_json::to_string(&vec![bad_rule]).unwrap();
        assert!(parse_import_rules(&invalid, "invalid.json").is_err());

        let duplicate = serde_json::to_string(&vec![sample_rule(), sample_rule()]).unwrap();
        assert!(parse_import_rules(&duplicate, "duplicate.json").is_err());

        let mut missing_explain = sample_rule();
        missing_explain.explain.clear();
        let invalid_copy = serde_json::to_string(&vec![missing_explain]).unwrap();
        let err = parse_import_rules(&invalid_copy, "missing-explain.json").unwrap_err();
        assert!(err.to_string().contains("文案 lint"));
    }

    #[test]
    fn cli_parses_db_validate_and_import_rules() {
        let cli = Cli::try_parse_from(["baguabazi", "db", "validate-rules"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Db {
                command: DbCommands::ValidateRules
            }
        ));

        let cli = Cli::try_parse_from(["baguabazi", "db", "import-rules", "rules.json"]).unwrap();
        match cli.command {
            Commands::Db {
                command: DbCommands::ImportRules { path },
            } => assert_eq!(path, "rules.json"),
            other => panic!("未解析为 import-rules：{other:?}"),
        }

        let cli = Cli::try_parse_from([
            "baguabazi",
            "judge",
            "--datetime",
            "2000-01-01 00:00",
            "--mode",
            "pro",
        ])
        .unwrap();
        match cli.command {
            Commands::Judge { mode, .. } => assert_eq!(mode, "pro"),
            other => panic!("未解析为 judge：{other:?}"),
        }

        let cli = Cli::try_parse_from([
            "baguabazi",
            "paipan",
            "--datetime",
            "2000-01-01 00:00",
            "--mode",
            "pro",
        ])
        .unwrap();
        match cli.command {
            Commands::Paipan { mode, .. } => assert_eq!(mode, "pro"),
            other => panic!("未解析为 paipan：{other:?}"),
        }
    }

    #[test]
    fn validate_rules_command_falls_back_to_embedded_when_db_unavailable() {
        let dsn = "postgres://invalid:invalid@127.0.0.1:1/none?connect_timeout=1";
        assert!(validate_rules_command(Some(dsn)).is_ok());
    }
}
