//! 命令行入口与子命令处理。

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::Value;

use std::collections::BTreeMap;
use std::fs;

use crate::bazi::{self, ChartOptions, DayBoundary, Gender, StrengthMethod};
use crate::rules::{self, JudgmentRule};
use crate::{db, gui, interpreter, liunian, render, report};

#[derive(Parser, Debug)]
#[command(
    name = "baguabazi",
    version,
    about = "八字排盘引擎与批语库（PostgreSQL）",
    long_about = None
)]
struct Cli {
    /// PostgreSQL 连接串；默认读取 BAGUABAZI_DSN / DATABASE_URL，否则使用本机 socket 与当前用户连接 baguabazi 库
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
        } => {
            let opts = build_options(
                &day_boundary,
                midnight_next_day_stem,
                longitude,
                &strength_method,
            )?;
            let gender = parse_gender(gender)?;
            run_paipan(&datetime, gender, &opts, year, markdown, json)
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
        } => {
            let opts = build_options(
                &day_boundary,
                midnight_next_day_stem,
                longitude,
                &strength_method,
            )?;
            let gender = parse_gender(gender)?;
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
        print!("{}", report::chart_to_markdown(&chart));
        if let Some(info) = &liunian {
            print!("{}", report::liunian_to_markdown(info));
        }
    } else {
        print!("{}", render::chart_to_text(&chart));
        if let Some(info) = &liunian {
            print!("{}", render::liunian_to_text(info));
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

fn validate_rules_command(dsn: Option<&str>) -> Result<()> {
    let embedded = db::load_seed_rules().context("校验内置批语规则失败")?;
    println!("内置规则 {} 条，条件结构校验通过", embedded.len());
    print_rule_coverage("内置", &embedded);
    if let Ok(mut client) = db::connect(dsn) {
        let db_rules = db::load_rules(&mut client, None)?;
        println!("数据库规则 {} 条，条件结构校验通过", db_rules.len());
        print_rule_coverage("数据库", &db_rules);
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
            let rules: Vec<JudgmentRule> =
                serde_json::from_str(&text).with_context(|| format!("解析规则文件失败：{path}"))?;
            rules::validate_rules(&rules)?;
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
        print!("{}", report::chart_to_markdown(&chart));
        if let Some(info) = &liunian {
            print!("{}", report::liunian_to_markdown(info));
        }
        println!();
        print!("{}", report::judgments_to_markdown(&matched));
        if let Some(id) = record_id {
            println!("\n已保存排盘记录 #{id}");
        }
    } else {
        print!("{}", render::chart_to_text(&chart));
        if let Some(info) = &liunian {
            print!("{}", render::liunian_to_text(info));
        }
        println!();
        print!("{}", render::judgments_to_text(&matched));
        if let Some(id) = record_id {
            println!("\n已保存排盘记录 #{id}");
        }
    }
    Ok(())
}
