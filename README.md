# 八卦八字（baguabazi）

Rust 写的八字排盘引擎 + PostgreSQL 批语库 + GPUI 桌面界面（基于 gpui-kit / gpui-component）。

## 功能

- **排盘引擎**（纯确定性计算，不依赖数据库）
  - 四柱：年柱以立春为界、月柱以十二节为界（五虎遁）、日柱儒略日推算（默认子初 23:00 换日，可切 0 点换日）、时柱五鼠遁
  - 天干地支、五行阴阳、藏干（常气/中气/余气权重）、十神、纳音、十二长生、旬空（空亡）
  - 大运：阳男阴女顺行 / 阴男阳女逆行，三天折一年，10 步大运
  - 刑冲合害：天干五合/相冲、地支六合/六冲/六害、三合、三会、三刑、相刑、自刑
  - 神煞：天乙贵人、文昌、驿马、桃花、华盖、将星、羊刃、禄神、天德/月德、孤辰寡宿、魁罡、金舆、太极贵人、红鸾天喜、天医、劫煞、空亡等
  - 五行力量统计与日主旺衰粗评、月令本气取格、喜用神参考（启发式，仅供初筛）
  - 真太阳时：按经度差 + 均时差校正（NOAA 近似式），节气边界同步换算到同一时制
- **批语库**：105 条内置规则存在 PostgreSQL，支持条件 DSL、优先级、出处与来源类型（`classic` / `compiled`），每条批语均附白话文讲解
- **排盘记录**：可保存/列出/删除排盘记录（`chart_records`），界面支持保存当前排盘与点击历史记录载入
- **CLI**：`paipan`（只看盘）、`db`（迁移/灌库/查询/记录）、`judge`（排盘 + 批语，可 `--save`）
- **GPUI 桌面界面**：`gui` 启动原生窗口（日期时间选择器、省→市联动自动填经度、性别/换日规则切换、四柱/格局用神/五行/神煞/大运/批语、保存与历史记录）

## 依赖

- Rust 1.85+（本机 1.100）
- PostgreSQL（本地已建库即可，默认走 Unix socket）
- GPUI 桌面端（`gpui-kit`）：Linux 下需要可用的 Wayland 或 X11 会话；如果系统缺少 `libxkbcommon-dev` / `fontconfig` 开发包，见下方“Linux 图形依赖”

## 快速开始

```bash
createdb baguabazi

cargo run -- db init
cargo run -- db seed

# 命令行排盘
cargo run -- paipan --datetime "2000-01-01 00:00" --gender 男

# 排盘 + 批语（可加 --longitude 116.4 启用真太阳时；--save 保存记录）
cargo run -- judge --datetime "2000-01-01 00:00" --gender 男

# 安装系统图标与桌面入口（可选，安装到 ~/.local/share）
sh scripts/install-desktop.sh

# 启动 GPUI 桌面界面
cargo run -- gui
```

数据库连接默认按以下顺序解析：

1. `--dsn` 参数
2. 环境变量 `BAGUABAZI_DSN`
3. 环境变量 `DATABASE_URL`
4. 回退：`host=/var/run/postgresql user=$USER dbname=baguabazi`

示例：

```bash
cargo run -- --dsn "host=127.0.0.1 user=postgres dbname=baguabazi" db stats
```

## 命令行

```text
baguabazi paipan --datetime "YYYY-MM-DD HH:MM" [--gender 男|女]
                 [--day-boundary zichu|midnight] [--midnight-next-day-stem]
                 [--longitude 116.4] [--json]
baguabazi db init | seed | stats
baguabazi db rules [--category 日主] [--json]
baguabazi db records [--limit 20] [--json]
baguabazi db delete-record <id>
baguabazi judge --datetime "YYYY-MM-DD HH:MM" [--gender 男|女] [--category 十神]
                [--longitude 116.4] [--save] [--json]
baguabazi gui
```

时间默认按**北京时间（东八区）民用时**理解；提供 `--longitude`（东经为正）后启用**真太阳时**校正（经度差 + 均时差）。生时换算与节气时刻使用同一时制，因此立春/交节边界的年月柱判断不受影响；日柱/时柱按校正后的本地真太阳时确定。

### 换日规则

- `zichu`（默认）：23:00 起算次日，日柱与时柱都按次日（`lunar-rs` 流派 1 一致）
- `midnight`：0:00 换日，晚子时（23:00-23:59）日柱仍算当天；时干默认按当天日干起，加 `--midnight-next-day-stem` 则按次日日干起（与 `lunar-rs` 流派 2 一致）

## 数据库结构

迁移脚本：`migrations/001_init.sql`、`migrations/002_places.sql`、`migrations/003_judgment_explain.sql`

- `judgment_rules`：批语规则
  - `code` 唯一键；`category`、`title`、`condition`(JSONB)、`text`、`explain`（白话讲解）、`source`、`source_type`、`priority`、`enabled`、`tags`(JSONB)
- `chart_records`：排盘记录（`input_datetime`、`gender`、`day_boundary`、`chart` JSONB、`created_at`）
- `provinces` / `cities`：34 个省级行政区与 388 个城市中心点经纬度，用于界面省市联动和真太阳时经度填充

种子文件：

- `data/judgments.json`（105 条；编译时嵌入，`db seed` 按 `code` upsert）
- `data/cities.json`（省市坐标；编译时嵌入，`db seed` 按省名/城市名 upsert）

## 条件 DSL

条件形如：

```json
{
  "all": [
    {"fact": "day_stem", "op": "eq", "value": "甲"},
    {"fact": "ten_gods_visible", "op": "contains", "value": "正官"}
  ]
}
```

- 组合：`all` / `any` / `not`
- 叶节点：`{ "fact": "<path>", "op": "<op>", "value": ... }`
- `op`：`eq`、`ne`、`in`、`not_in`、`contains`、`contains_any`、`contains_all`、`gte`、`gt`、`lte`、`lt`、`exists`
- `fact` 支持点路径，如 `five_elements_scores.木`

可用 facts（`bazi::build_facts` 生成，节选）：

`day_stem`、`day_branch`、`day_gan_zhi`、`day_master_element`、`day_master_yin_yang`、
`year_stem/branch/gan_zhi`、`month_stem/branch/gan_zhi/month_branch_element`、`hour_stem/branch/gan_zhi`、
`year_ten_god/month_ten_god/hour_ten_god`、`ten_gods_visible/ten_gods_hidden/ten_gods_all`、`day_branch_ten_gods`、
`shensha`、`relations`、`relation_details`、`missing_elements`、`dominant_element`、`weakest_element`、
`five_elements_scores`、`five_elements_counts`、`season`、`day_master_strength`、`day_master_strength_score`、
`pattern`、`pattern_ten_god`、`pattern_basis`、`pattern_transparent`、`favorable_elements`、`unfavorable_elements`、
`primary_favorable_element`、`tiaohou_element`、`day_life_stage`、`time_basis`、`longitude`、`true_solar_datetime`、
`empty_branches`、`empty_hits`、`gender`、`dayun_direction`、`dayun_pillars`、`nayin`、`lunar_date` 等。

文本中可用 `{fact}` 占位符，如 `日主{day_stem}`，匹配时会自动渲染。

## 精度与验证

- 节气时刻来自 `lunar-rs`（寿星天文历算法的 Rust 移植，MIT/Apache），仅用于取精确节气时间；支持公元 1–9999 年，lunar-rs 返回无效节气日期时以错误返回而不 panic
- 四柱、十神、藏干、纳音、十二长生、大运、神煞、刑冲合害、格局/喜用启发式、真太阳时换算均为本项目自行实现
- 大运起运：三天折一年，年龄的年/月/日按日期进位后计算实际起运年份
- 换日规则：`zichu` 下 23:00 后日柱与农历日期均按次日计算，避免盘面与农历不一致
- 真太阳时：`经度差 = (经度 - 120°) × 4 分钟`；均时差采用 NOAA 近似式（误差约 ±0.3 分钟量级），详见 `src/true_solar.rs`
- 格局与喜用神：采用月令本气取格 + 旺衰/调候启发式（`src/geju.rs`）；建禄/羊刃按日主禄刃位优先判定；已标注为参考结论，不等同于完整命理判断
- 批语规则：内置与数据库规则加载时校验条件 DSL 结构，非法条件直接报错，避免拼写错误静默匹配全部
- 测试：
  - 单元测试：干支/藏干/十神/纳音/长生/空亡表，五行统计，大运起运日期，神煞，条件 DSL 与校验，格局/用神/建禄羊刃，真太阳时，节气边界与无效年份，内置省市坐标校验等（44 个）
  - `tests/cross_check.rs`：与 `lunar-rs` 的 `EightChar` 对拍约 7680 组日期/时辰（21×12×3×5×2 + 61×2），覆盖 1950–2050 抽样、立春边界、23 点换日两种流派
  - `tests/seed_match.rs`：内置 105 条种子规则端到端匹配

```bash
cargo test
```

## 项目结构

```text
src/
  ganzhi.rs       干支/五行/十神/藏干/纳音/十二长生/空亡 + 合冲关系基础表
  solar_terms.rs  节气时刻封装（基于 lunar-rs 的节令接口；支持经度/真太阳时换算）
  true_solar.rs   真太阳时（经度差 + 均时差）
  geju.rs         格局（月令本气法）与喜用神参考
  relations.rs    四柱刑冲合害分析
  shensha.rs      神煞查表
  bazi.rs         排盘入口、大运、五行/旺衰
  facts.rs        排盘结果压平为批语规则 facts
  rules.rs        批语规则结构与条件 DSL、占位符渲染
  interpreter.rs  规则匹配与分组
  db.rs           PostgreSQL 读写、迁移与种子
  places.rs       省级行政区/城市经纬度数据与回退读取
  render.rs       终端文本渲染
  gui/mod.rs      GPUI 应用状态与窗口
  gui/help.rs     界面内置“怎么看八字”帮助
  gui/place_picker.rs 省市联动选择器与经度回填
  gui/render.rs   界面区块渲染
  gui/theme.rs    浅色/深色配色
  gui/widgets.rs  通用小部件与窗口控制按钮
  cli.rs          命令行入口与子命令
  main.rs         入口（调用 cli::run）
migrations/001_init.sql
migrations/002_places.sql
migrations/003_judgment_explain.sql
data/judgments.json
data/cities.json
assets/icon.svg
assets/icon.png
assets/icons/       多尺寸系统图标（16–512）
scripts/install-desktop.sh
.cargo/config.toml
tests/
```

## GPUI 桌面界面

`cargo run -- gui` 打开原生窗口（默认 1180×900）：

- 出生时间使用日期时间选择器（点开日历与时间输入），默认 `2000-01-01 00:00`
- 省份 / 城市下拉联动：选择城市后自动把市中心经度填入经度框（仍可手动修改），点“排盘并看批语”排盘
- 经度留空则不算真太阳时；填入后按真太阳时校正
- 城市坐标是行政中心近似值，仅用于真太阳时经度估算
- 性别（男 / 女 / 不排大运）与换日规则（子初 23:00 / 子正 00:00）切换
- 子正换日时可选“晚子时时干按次日日干起”
- 系统图标：黑底白线的先天八卦太极盘（`assets/icon.svg` / `assets/icon.png`）；运行 `scripts/install-desktop.sh` 安装 XDG 桌面图标、多尺寸图标与启动器入口
- 显示四柱、藏干十神、纳音、十二长生、旬空、五行条形图、旺衰粗评、格局与用神参考、刑冲合害、神煞、大运与数据库批语
- 每条批语下方展示「白话讲解」；CLI 的 `judge` 输出同步展示
- 操作区提供「怎么看八字」帮助按钮，展开四柱、日主旺衰、五行、十神、格局用神、神煞、大运、批语与常见误区的阅读指南
- “保存当前排盘”写入 `chart_records`；“历史记录”列表可点击载入之前的排盘

界面启动时会自动用默认时间排一次盘；批语、记录与省市列表优先读写 PostgreSQL（需先 `db init && db seed`），数据库不可用时省市列表回退到内置数据。

### Linux 图形依赖

GPUI 在 Linux 上需要 Wayland/X11、`libxkbcommon`、`fontconfig`。本项目 `.cargo/config.toml` 已设置：

- `RUST_FONTCONFIG_DLOPEN=1`：运行时 dlopen `libfontconfig.so.1`，不需要 `fontconfig.pc`
- `LIBRARY_PATH=.cargo/lib`：如果系统只有 `libxkbcommon.so.0` 而没有开发包提供的 `.so` 符号链接，可以这样补上：

```bash
mkdir -p .cargo/lib
ln -sf /usr/lib/x86_64-linux-gnu/libxkbcommon.so.0 .cargo/lib/libxkbcommon.so
ln -sf /usr/lib/x86_64-linux-gnu/libxkbcommon-x11.so.0 .cargo/lib/libxkbcommon-x11.so
```

如果系统已安装 `libxkbcommon-dev` / `libfontconfig1-dev`，也可以直接安装开发包而不使用上述绕过。

## 免责声明

本项目属于传统文化/命理规则的工程化整理，所有批语、旺衰/格局/用神参考与真太阳时换算仅供文化研究与娱乐参考，不构成任何决策依据；命理并非科学预测。
