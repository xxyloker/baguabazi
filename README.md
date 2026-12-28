# 八卦八字（baguabazi）

Rust 写的八字排盘引擎 + 本地 SQLite 批语库（PostgreSQL 可选）+ GPUI 桌面界面（基于 gpui-kit / gpui-component）。

## 功能

- **排盘引擎**（纯确定性计算，不依赖数据库）
  - 四柱：年柱以立春为界、月柱以十二节为界（五虎遁）、日柱儒略日推算（默认子初 23:00 换日，可切 0 点换日）、时柱五鼠遁
  - 天干地支、五行阴阳、藏干（常气/中气/余气权重）、十神、纳音、十二长生、旬空（空亡）
  - 大运：阳男阴女顺行 / 阴男阳女逆行，三天折一年，10 步大运
  - 刑冲合害：天干五合/相冲、地支六合/六冲/六害、三合、三会、三刑、相刑、自刑
  - 神煞：天乙贵人、文昌、驿马、桃花、华盖、将星、羊刃、禄神、天德/月德、孤辰寡宿、魁罡、金舆、太极贵人、红鸾天喜、天医、劫煞、空亡等
  - 五行力量统计与日主旺衰（简单粗评 / 加权粗评，含得令/得地/得势分项）、月令本气取格、喜用神参考（启发式，仅供初筛）
  - 七杀格制化分析：食神/伤官/合杀/印绶/羊刃候选、档位、依据与风险提示
  - 其他格局成破提示：正官、财、印、食神、伤官、建禄、羊刃、月劫的候选与风险
  - 大运精确到交运日期；支持 `--year` 流年查询
  - 真太阳时：按经度差 + 均时差校正（NOAA 近似式），节气边界同步换算到同一时制
- **批语库**：124 条内置规则默认存在本地 SQLite，支持条件 DSL、优先级、出处与来源类型（`classic` / `compiled`），每条批语均附白话文讲解；数据库不可用时自动回退内置规则
- **可解释性**：批语与格局、七杀制化、格局提示、旺衰、五行、用神、关系、神煞、大运、流年等分析项统一输出 `plain`（白话）与 `evidence`（依据），默认白话展示，专业模式查看原文与依据
- **排盘记录**：可保存/列出/删除排盘记录（`chart_records`），界面支持保存当前排盘与点击历史记录载入
- **CLI**：`paipan`（只看盘）、`db`（迁移/灌库/校验/导入导出/记录）、`judge`（排盘 + 批语，可 `--save` / `--markdown` / `--json`）
- **GPUI 桌面界面**：`gui` 启动原生窗口（日期时间选择器、省→市联动自动填经度、性别/换日/旺衰算法切换、四柱/格局用神/七杀制化/格局提示/五行/神煞/大运/批语、保存与历史记录）

## 依赖

- Rust 1.85+（本机 1.100）
- 存储：默认使用内置 `rusqlite`（bundled）本地 SQLite，无需安装数据库；PostgreSQL 作为可选后端保留（`--dsn`）
- GPUI 桌面端（`gpui-kit`）：支持 Linux 与 Windows；Linux 下需要可用的 Wayland 或 X11 会话，缺少开发包时见下方 Linux 说明；Windows 构建产物见下方“Windows”

## 快速开始

```bash
# 默认本地 SQLite，一条命令完成建表 + 灌入内置批语库与省市坐标
cargo run -- db setup

# 也可分开执行：cargo run -- db init && cargo run -- db seed

# 命令行排盘
cargo run -- paipan --datetime "2000-01-01 00:00" --gender 男

# 排盘 + 批语（可加 --longitude 116.4 启用真太阳时；--save 保存记录）
cargo run -- judge --datetime "2000-01-01 00:00" --gender 男

# 安装系统图标与桌面入口（可选，安装到 ~/.local/share）
sh scripts/install-desktop.sh

# 启动 GPUI 桌面界面
cargo run -- gui
```

存储连接按以下顺序解析：

1. `--dsn` 参数
2. 环境变量 `BAGUABAZI_DSN`
3. 环境变量 `DATABASE_URL`
4. 以上均未设置时使用本地 SQLite：Linux 为 `$XDG_DATA_HOME/baguabazi/baguabazi.db`（默认 `~/.local/share/baguabazi/baguabazi.db`），Windows 为 `%APPDATA%\baguabazi\baguabazi.db`；可用 `BAGUABAZI_DB` 覆盖路径

连接串格式：

- SQLite：`sqlite:path/to/file.db`、`sqlite::memory:`，或以 `.db` / `.sqlite` 结尾的路径
- PostgreSQL：`postgres://user:pass@host/db` 或 `host=127.0.0.1 user=postgres dbname=baguabazi`（需显式提供 DSN）

示例：

```bash
cargo run -- --dsn "sqlite:/tmp/baguabazi.db" db setup
cargo run -- --dsn "host=127.0.0.1 user=postgres dbname=baguabazi" db stats
```

## 命令行

```text
baguabazi paipan --datetime "YYYY-MM-DD HH:MM" [--gender 男|女]
                 [--day-boundary zichu|midnight] [--midnight-next-day-stem]
                 [--longitude 116.4] [--strength-method simple|weighted]
                 [--year 2026] [--mode plain|pro] [--json|--markdown]
baguabazi db setup | init | seed | stats | validate-rules
baguabazi db rules [--category 日主] [--json]
baguabazi db export-rules <path>
baguabazi db import-rules <path>
baguabazi db records [--limit 20] [--json]
baguabazi db delete-record <id>
baguabazi judge --datetime "YYYY-MM-DD HH:MM" [--gender 男|女] [--category 十神]
                [--longitude 116.4] [--strength-method simple|weighted]
                [--year 2026] [--save] [--mode plain|pro] [--json|--markdown]
baguabazi gui
```

`judge` 在数据库不可用或 SQLite 尚未灌库时会回退到内置 `crates/baguabazi-core/data/judgments.json`（`--save` 仍需先运行 `db setup`）。`paipan` / `judge` 默认按白话模式（`--mode plain`）展示，只显示白话讲解与出处；`--mode pro` 会保留原文、术语、依据、规则编码与优先级。`db validate-rules` 同时执行条件校验与文案 lint（缺少白话、空正文、占位符格式错误、绝对化/恐吓词会报错）。

时间默认按**北京时间（东八区）民用时**理解；提供 `--longitude`（东经为正）后启用**真太阳时**校正（经度差 + 均时差）。生时换算与节气时刻使用同一时制，因此立春/交节边界的年月柱判断不受影响；日柱/时柱按校正后的本地真太阳时确定。

### 换日规则

- `zichu`（默认）：23:00 起算次日，日柱与时柱都按次日（`lunar-rs` 流派 1 一致）
- `midnight`：0:00 换日，晚子时（23:00-23:59）日柱仍算当天；时干默认按当天日干起，加 `--midnight-next-day-stem` 则按次日日干起（与 `lunar-rs` 流派 2 一致）

## 数据库结构

默认数据库：本地 SQLite 文件（开启 WAL 与 `foreign_keys`；见上方路径说明）。

迁移脚本：SQLite 使用 `crates/baguabazi-store/migrations/sqlite/001_init.sql`、`002_places.sql`、`003_judgment_explain.sql`；PostgreSQL 保留 `crates/baguabazi-store/migrations/001_init.sql`、`002_places.sql`、`003_judgment_explain.sql` 作为可选后端。迁移记录在 `schema_migrations` 表中，已执行的脚本不会重复执行。

- `judgment_rules`：批语规则
  - `code` 唯一键；`category`、`title`、`condition`（SQLite TEXT / PostgreSQL JSONB）、`text`、`explain`（白话讲解）、`source`、`source_type`、`priority`、`enabled`、`tags`（SQLite TEXT / PostgreSQL JSONB）
- `chart_records`：排盘记录（`input_datetime`、`gender`、`day_boundary`、`chart` JSON、`created_at`）
- `provinces` / `cities`：34 个省级行政区与 388 个城市中心点经纬度，用于界面省市联动和真太阳时经度填充

种子文件：

- `crates/baguabazi-core/data/judgments.json`（124 条；编译时嵌入，`db seed` / `db import-rules` 按 `code` upsert）
- `crates/baguabazi-core/data/cities.json`（省市坐标；编译时嵌入，`db seed` 按省名/城市名 upsert）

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
`strength_method`、`strength_de_di`、`strength_de_shi`、`strength_breakdown`、
`qisha_control_methods`、`qisha_has_control`、`qisha_risks`、`qisha_official_mixed`、`qisha_transparent`、
`qisha_positions`、`qisha_summary`、`pattern_analysis_supports`、`pattern_analysis_risks`、`pattern_analysis_summary`、
`schema_version`、`empty_branches`、`empty_hits`、`gender`、`dayun_direction`、`dayun_pillars`、`nayin`、`lunar_date` 等。

文本中可用 `{fact}` 占位符，如 `日主{day_stem}`，匹配时会自动渲染。

## 精度与验证

- 节气时刻来自 `lunar-rs`（寿星天文历算法的 Rust 移植，MIT/Apache），仅用于取精确节气时间；支持公元 1–9999 年，lunar-rs 返回无效节气日期时以错误返回而不 panic
- 四柱、十神、藏干、纳音、十二长生、大运、神煞、刑冲合害、格局/喜用启发式、真太阳时换算均为本项目自行实现
- 大运起运：三天折一年，年龄的年/月/日按日期进位后计算实际起运年份
- 换日规则：`zichu` 下 23:00 后日柱与农历日期均按次日计算，避免盘面与农历不一致
- 真太阳时：`经度差 = (经度 - 120°) × 4 分钟`；均时差采用 NOAA 近似式（误差约 ±0.3 分钟量级），详见 `src/true_solar.rs`
- 格局与喜用神：采用月令本气取格 + 旺衰/调候启发式（`src/geju.rs`）；建禄/羊刃按日主禄刃位优先判定；已标注为参考结论，不等同于完整命理判断
- 七杀制化（`src/qisha.rs`）与格局成破提示（`src/pattern_analysis.rs`）：均为启发式候选 + 证据，不下成格/破格绝对结论
- 旺衰可切换简单粗评 / 加权粗评；加权粗评按藏干权重并考虑六冲、六合折算
- 批语规则：内置与数据库规则加载时校验条件 DSL 结构、source_type 与 code 唯一性；非法条件直接报错；`db validate-rules` 可做分类覆盖率、文案 lint 与粗粒度冲突检测
- 可解释性：`Chart.schema_version = 3`；批语与各类分析项均输出 `plain` / `evidence`（新字段 `serde(default)` 兼容旧记录），默认白话展示，专业模式或 `--mode pro` 查看原文、术语与依据
- 离线模式：默认 SQLite 零配置；数据库不可用或未灌库时 `judge` 与 GUI 自动回退内置批语库，排盘、批语均可离线运行
- CI：`.github/workflows/ci.yml` 在推送和 PR 时运行 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`，并构建 Linux / Windows release 包；另设可选 `postgres-optional` job 验证 PostgreSQL 后端
- 隐私：历史记录仅保存在本机 SQLite 文件（或显式配置的 PostgreSQL），可用 `db records` 查看、`db delete-record <id>` 删除；规则可用 `db export-rules` / `db import-rules` 导入导出
- 测试：
  - 单元测试：干支/藏干/十神/纳音/长生/空亡表，五行统计，大运起运日期，神煞，条件 DSL 与校验/冲突检测，格局/用神/建禄羊刃/七杀制化/格局提示，旺衰切换，流年，真太阳时，节气边界与无效年份，内置省市坐标校验，批语显示模式与文案 lint，SQLite 内存库迁移/upsert/记录读写等（77 个）
  - `tests/cross_check.rs`：与 `lunar-rs` 的 `EightChar` 对拍约 7680 组日期/时辰（21×12×3×5×2 + 61×2），覆盖 1950–2050 抽样、立春边界、23 点换日两种流派
  - `tests/explainability.rs`：所有面向用户的分析项统一校验非空 `plain` + `evidence`，批语校验 `explain` / `plain` / `evidence`
  - `tests/seed_match.rs`：内置 124 条种子规则端到端匹配、文案 lint、占位符 fact 校验、七杀制化黄金命例与非七杀格兼容
  - `tests/postgres_optional.rs`：设置 `BAGUABAZI_TEST_POSTGRES_DSN` 时验证 PostgreSQL 后端迁移 / upsert / 记录读写（CI 可选 job）

```bash
cargo test
```

## 项目结构

```text
Cargo.toml          根包 baguabazi：CLI + GPUI 桌面端
crates/
  baguabazi-core/   纯核心（无平台/数据库依赖，可复用于鸿蒙/安卓）
    src/
      ganzhi.rs       干支/五行/十神/藏干/纳音/十二长生/空亡 + 合冲关系基础表
      solar_terms.rs  节气时刻封装（基于 lunar-rs 的节令接口；支持经度/真太阳时换算）
      true_solar.rs   真太阳时（经度差 + 均时差）
      geju.rs         格局（月令本气法）与喜用神参考
      qisha.rs        七杀格制化分析（候选/档位/证据/风险）
      pattern_analysis.rs 通用格局成破提示
      ten_god_match.rs 十神命中与档位/证据格式化公共逻辑
      copy_lint.rs    批语文案 lint（白话缺失/空正文/占位符/恐吓词/字数/术语密度）
      display_mode.rs 批语白话/专业显示模式
      liunian.rs      流年查询
      relations.rs    四柱刑冲合害分析
      shensha.rs      神煞查表
      bazi.rs         排盘入口与四柱
      strength.rs     五行统计与旺衰粗评
      dayun.rs        大运排算
      facts.rs        排盘结果压平为批语规则 facts
      rules.rs        批语规则结构与条件 DSL、占位符渲染
      interpreter.rs  规则匹配与分组
      places.rs       省级行政区/城市经纬度内置数据
      render.rs       终端文本渲染
      report.rs       Markdown 报告渲染
    data/
      judgments.json  内置批语库
      cities.json     省市坐标
  baguabazi-store/  存储层：SQLite 默认，PostgreSQL 为可选 feature（桌面端默认开启）
    src/lib.rs      存取、迁移与种子（可从根包以 `baguabazi::db` 引用）
    migrations/sqlite/001_init.sql
    migrations/sqlite/002_places.sql
    migrations/sqlite/003_judgment_explain.sql
    migrations/001_init.sql          PostgreSQL 可选后端
    migrations/002_places.sql
    migrations/003_judgment_explain.sql
src/
  cli.rs          命令行入口与子命令
  main.rs         入口（调用 cli::run）
  places.rs       桌面侧省市数据（数据库优先，回退核心内置数据）
  gui/mod.rs      GPUI 应用状态与窗口
  gui/help.rs     界面内置“怎么看八字”帮助
  gui/place_picker.rs 省市联动选择器与经度回填
  gui/render.rs   界面区块渲染
  gui/theme.rs    浅色/深色配色
  gui/widgets.rs  通用小部件与窗口控制按钮
assets/icon.svg
assets/icon.png
assets/icons/       多尺寸系统图标（16–512）
scripts/install-desktop.sh
scripts/baguabazi-gui.bat  Windows 桌面启动脚本
.cargo/config.toml
tests/
```

## GPUI 桌面界面

`cargo run -- gui` 打开原生窗口（默认 1180×900）：

- 出生时间使用日期时间选择器（点开日历与时间输入），默认 `2000-01-01 00:00`
- 省份 / 城市下拉联动：选择城市后自动把市中心经度填入经度框（仍可手动修改），点“排盘并看批语”排盘
- 经度留空则不算真太阳时；填入后按真太阳时校正
- 城市坐标是行政中心近似值，仅用于真太阳时经度估算
- 性别（男 / 女 / 不排大运）、换日规则（子初 23:00 / 子正 00:00）、旺衰算法（简单粗评 / 加权粗评）与批语显示（白话 / 专业）切换
- 子正换日时可选“晚子时时干按次日日干起”
- 系统图标：黑底白线的先天八卦太极盘（`assets/icon.svg` / `assets/icon.png`）；运行 `scripts/install-desktop.sh` 安装 XDG 桌面图标、多尺寸图标与启动器入口
- 显示四柱、藏干十神、纳音、十二长生、旬空、五行条形图、旺衰分项、格局与用神、七杀制化/格局成破提示、刑冲合害、神煞、大运日期与数据库批语
- 所有分析区块默认展示白话说明；切到“专业”模式可查看术语、原文、依据、规则编码与优先级；CLI 的 `paipan` / `judge` 可通过 `--mode plain|pro` 同步切换
- 操作区提供「怎么看八字」帮助按钮，展开四柱、日主旺衰、五行、十神、格局用神、神煞、大运、批语与常见误区的阅读指南
- “保存当前排盘”写入 `chart_records`；“历史记录”列表可点击载入之前的排盘

界面启动时会自动用默认时间排一次盘；批语、记录与省市列表优先读写本地 SQLite（PostgreSQL 通过 `--dsn` 可选启用），数据库不可用或未灌库时批语与省市列表回退到内置数据，排盘与批语仍可离线查看。

### Windows

- GitHub Actions 自动构建 Windows 版本：工作流 `windows` job 产出 `baguabazi-windows-x86_64`（zip 内含 `baguabazi.exe`、`baguabazi-gui.bat`、`assets/` 与 `README.md`），可在对应 Actions 运行页下载 artifact；也支持在 Actions 页手动 `workflow_dispatch`。
- 本地构建需 Windows + Rust stable + Visual Studio Build Tools（MSVC 链接器）：

```powershell
cargo build --release --locked
.\target\release\baguabazi.exe gui
```

- 也可双击压缩包内的 `baguabazi-gui.bat` 启动图形界面。
- 默认使用本地 SQLite：`%APPDATA%\baguabazi\baguabazi.db`（可用 `BAGUABAZI_DB` 覆盖）；未运行 `db setup` 时批语与省市数据回退内置数据。
- PostgreSQL 为可选后端：需要时使用 `--dsn "host=localhost user=postgres dbname=baguabazi"` 或设置 `BAGUABAZI_DSN` / `DATABASE_URL`。

### HarmonyOS（命令行工具）

鸿蒙端复用 `crates/baguabazi-core`（排盘/批语）与 `crates/baguabazi-store`（SQLite，关闭 PostgreSQL feature），
通过 `crates/baguabazi-ohos` 的 Node-API 桥接暴露给 ArkTS，界面工程在 `ohos/`（ArkUI）。

前置：HarmonyOS 命令行工具（SDK + NDK）、`rustup target add aarch64-unknown-linux-ohos`。

```bash
# 1) 交叉编译 NAPI 库并复制到 ohos/entry/libs/arm64-v8a
sh scripts/build-ohos.sh

# 2) 构建 HAP（未签名）
cd ohos
ohpm install
hvigorw assembleHap
# 产物：ohos/entry/build/default/outputs/default/entry-default-unsigned.hap
```

- 数据库位于应用沙箱：`<databaseDir>/baguabazi.db`，首次启动自动执行迁移并写入 124 条批语与省市坐标。
- 一键签名安装包：`bash scripts/package-ohos.sh` → `dist/baguabazi-ohos-arm64-signed.hap`（默认读取 `ohos/signing/` 下的 keystore、AGC 证书与调试 Profile，可用 `OHOS_KEYSTORE` / `OHOS_KEY_ALIAS` / `OHOS_KEY_PWD` / `OHOS_STORE_PWD` / `OHOS_CERT_CHAIN` / `OHOS_PROFILE` 覆盖）。
- NAPI 接口（全部为 JSON 字符串入/出）：`initStore`、`judge`、`saveRecord`、`listRecords`、`deleteRecord`、`provinces`、`cities`、`findCity`。
- HarmonyOS 真机安装需使用 AGC 签发的调试证书与包含设备 UDID 的调试 Profile，通过 `hap-sign-tool.jar sign-app` 签名后 `hdc install`；OpenHarmony 测试签名仅适用于 OpenHarmony 设备/模拟器。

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

## 发布

推送 `v*` 标签会触发 `Release` 工作流，自动构建并创建 GitHub Release，附带：

- `baguabazi-linux-x86_64.tar.gz`
- `baguabazi-windows-x86_64.zip`

发行包不包含任何 SQLite 数据库或本机记录文件；数据库在首次 `db setup` 时创建于用户数据目录。

## 免责声明

本项目属于传统文化/命理规则的工程化整理，所有批语、旺衰/格局/用神参考与真太阳时换算仅供文化研究与娱乐参考，不构成任何决策依据；命理并非科学预测。
