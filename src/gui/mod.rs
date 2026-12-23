//! GPUI 桌面界面（基于 gpui-kit / gpui-component）。

mod help;
mod place_picker;
mod render;
mod theme;
mod widgets;

use std::sync::Arc;

use anyhow::Result;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::date_picker::{DatePicker, DatePickerState};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::time_field::TimePrecision;
use gpui_kit::component::{IconName, Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Entity, IntoElement, MouseButton, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowDecorations, WindowOptions, div, px, rgb, size,
};

use crate::bazi::{self, ChartOptions, DayBoundary, Gender, StrengthMethod};
use crate::db;
use crate::display_mode::DisplayMode;
use crate::interpreter::{self, MatchedJudgment};

use render::render_result;
use theme::Palette;
use widgets::{field, section, window_control_button, window_icon_button};

#[derive(Clone, Copy, PartialEq, Eq)]
enum GenderChoice {
    Male,
    Female,
    Unspecified,
}

impl GenderChoice {
    const ALL: [GenderChoice; 3] = [
        GenderChoice::Male,
        GenderChoice::Female,
        GenderChoice::Unspecified,
    ];

    fn id(self) -> &'static str {
        match self {
            GenderChoice::Male => "gender-male",
            GenderChoice::Female => "gender-female",
            GenderChoice::Unspecified => "gender-unspecified",
        }
    }

    fn label(self) -> &'static str {
        match self {
            GenderChoice::Male => "男",
            GenderChoice::Female => "女",
            GenderChoice::Unspecified => "不排大运",
        }
    }

    fn to_gender(self) -> Option<Gender> {
        match self {
            GenderChoice::Male => Some(Gender::Male),
            GenderChoice::Female => Some(Gender::Female),
            GenderChoice::Unspecified => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BoundaryChoice {
    ZiChu,
    Midnight,
}

impl BoundaryChoice {
    const ALL: [BoundaryChoice; 2] = [BoundaryChoice::ZiChu, BoundaryChoice::Midnight];

    fn id(self) -> &'static str {
        match self {
            BoundaryChoice::ZiChu => "boundary-zichu",
            BoundaryChoice::Midnight => "boundary-midnight",
        }
    }

    fn label(self) -> &'static str {
        match self {
            BoundaryChoice::ZiChu => "子初换日（23:00）",
            BoundaryChoice::Midnight => "子正换日（00:00）",
        }
    }

    fn to_boundary(self) -> DayBoundary {
        match self {
            BoundaryChoice::ZiChu => DayBoundary::ZiChu,
            BoundaryChoice::Midnight => DayBoundary::Midnight,
        }
    }
}

pub(super) struct GuiResult {
    pub(super) chart: bazi::Chart,
    pub(super) judgments: Vec<MatchedJudgment>,
}

pub struct BaziApp {
    date_picker: Entity<DatePickerState>,
    longitude_input: Entity<InputState>,
    places: place_picker::PlaceSelects,
    gender: GenderChoice,
    boundary: BoundaryChoice,
    strength_method: StrengthMethod,
    display_mode: DisplayMode,
    midnight_next_day: bool,
    result: Option<GuiResult>,
    show_help: bool,
    records: Vec<db::ChartRecord>,
    error: Option<SharedString>,
    saved_message: Option<SharedString>,
    dark_mode: bool,
    dsn: Option<String>,
}

impl BaziApp {
    fn new(window: &mut Window, cx: &mut Context<Self>, dsn: Option<String>) -> Self {
        let date_picker = cx.new(|cx| {
            let mut state = DatePickerState::new(window, cx)
                .time_precision(TimePrecision::Minute)
                .date_format("%Y-%m-%d %H:%M");
            let initial =
                parse_picker_datetime("2000-01-01 00:00").expect("默认出生时间必须是合法日期时间");
            state.set_date_time(initial, window, cx);
            state
        });
        let longitude_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("东经度数，如 116.4（选填）"));
        let places = place_picker::build(window, cx, dsn.as_deref());

        let mut app = Self {
            date_picker,
            longitude_input,
            places,
            gender: GenderChoice::Male,
            boundary: BoundaryChoice::ZiChu,
            strength_method: StrengthMethod::Simple,
            display_mode: DisplayMode::Plain,
            midnight_next_day: false,
            result: None,
            show_help: false,
            records: Vec::new(),
            error: None,
            saved_message: None,
            dark_mode: false,
            dsn,
        };
        app.compute(cx);
        app.refresh_records();
        app
    }

    fn palette(&self) -> Palette {
        if self.dark_mode {
            Palette::DARK
        } else {
            Palette::LIGHT
        }
    }

    fn refresh_records(&mut self) {
        let dsn = self.dsn.clone();
        let Ok(mut client) = db::connect(dsn.as_deref()) else {
            return;
        };
        if let Ok(records) = db::list_chart_records(&mut client, 20) {
            self.records = records;
        }
    }

    fn save_current(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.result.as_ref() else {
            self.saved_message = None;
            self.error = Some("请先排盘，再保存记录。".into());
            cx.notify();
            return;
        };
        let chart = &result.chart;
        let input_datetime = chart.input.datetime.clone();
        let gender = chart.input.gender.map(|g| g.name());
        let day_boundary = chart.input.day_boundary.name();
        let chart_value = match serde_json::to_value(chart) {
            Ok(value) => value,
            Err(error) => {
                self.error = Some(format!("序列化排盘结果失败：{error}").into());
                cx.notify();
                return;
            }
        };
        let dsn = self.dsn.clone();
        let outcome = (|| -> Result<i64> {
            let mut client = db::connect(dsn.as_deref())?;
            db::save_chart_record(
                &mut client,
                &input_datetime,
                gender,
                day_boundary,
                &chart_value,
            )
        })();
        match outcome {
            Ok(id) => {
                self.error = None;
                self.saved_message = Some(format!("已保存排盘记录 #{id}").into());
                self.refresh_records();
            }
            Err(error) => {
                self.saved_message = None;
                self.error = Some(format!("保存失败：{error:#}").into());
            }
        }
        cx.notify();
    }

    fn load_record(
        &mut self,
        record: db::ChartRecord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let record_id = record.id;
        let chart: bazi::Chart = match serde_json::from_value(record.chart) {
            Ok(chart) => chart,
            Err(error) => {
                self.error = Some(format!("记录 #{record_id} 的排盘数据无法解析：{error}").into());
                cx.notify();
                return;
            }
        };

        self.gender = match chart.input.gender {
            Some(Gender::Male) => GenderChoice::Male,
            Some(Gender::Female) => GenderChoice::Female,
            None => GenderChoice::Unspecified,
        };
        self.boundary = match chart.input.day_boundary {
            DayBoundary::ZiChu => BoundaryChoice::ZiChu,
            DayBoundary::Midnight => BoundaryChoice::Midnight,
        };
        self.midnight_next_day = chart.input.midnight_hour_from_next_day;
        self.strength_method = chart.input.strength_method;

        let datetime_text = chart.input.datetime.clone();
        let longitude_text = chart
            .input
            .longitude
            .map(|value| value.to_string())
            .unwrap_or_default();
        if let Some(parsed) = parse_picker_datetime(&datetime_text) {
            self.date_picker.update(cx, |state, cx| {
                state.set_date_time(parsed, window, cx);
            });
        }
        self.places.clear(window, cx);
        self.longitude_input.update(cx, |state, cx| {
            state.set_value(longitude_text, window, cx);
        });

        let dsn = self.dsn.clone();
        let judgments = match_judgments(&chart, dsn.as_deref());

        match judgments {
            Ok(judgments) => {
                self.result = Some(GuiResult { chart, judgments });
                self.error = None;
                self.saved_message = Some(format!("已载入记录 #{record_id}").into());
            }
            Err(error) => {
                self.result = Some(GuiResult {
                    chart,
                    judgments: Vec::new(),
                });
                self.saved_message = None;
                self.error = Some(format!("{error:#}").into());
            }
        }
        cx.notify();
    }

    fn compute(&mut self, cx: &mut Context<Self>) {
        let datetime = self
            .date_picker
            .read(cx)
            .date_time()
            .start()
            .map(|value| value.strftime("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        if datetime.is_empty() {
            self.error = Some("请选择出生日期和时间。".into());
            cx.notify();
            return;
        }
        let longitude_text = self.longitude_input.read(cx).value().trim().to_string();
        let longitude = if longitude_text.is_empty() {
            None
        } else {
            match longitude_text.parse::<f64>() {
                Ok(value) => Some(value),
                Err(_) => {
                    self.error = Some(
                        format!("经度格式无效：{longitude_text}（应为数字，如 116.4）").into(),
                    );
                    cx.notify();
                    return;
                }
            }
        };
        let gender = self.gender.to_gender();
        let boundary = self.boundary.to_boundary();
        let options = ChartOptions {
            day_boundary: boundary,
            midnight_hour_from_next_day: self.midnight_next_day,
            longitude,
            strength_method: self.strength_method,
        };
        let chart = match bazi::compute_chart_from_str(&datetime, gender, &options) {
            Ok(chart) => chart,
            Err(error) => {
                self.error = Some(format!("{error:#}").into());
                cx.notify();
                return;
            }
        };
        let dsn = self.dsn.clone();
        let judgments = match match_judgments(&chart, dsn.as_deref()) {
            Ok(judgments) => {
                self.error = None;
                judgments
            }
            Err(error) => {
                self.error = Some(format!("批语加载失败：{error:#}").into());
                Vec::new()
            }
        };
        self.result = Some(GuiResult { chart, judgments });
        cx.notify();
    }

    fn render_header(&self) -> AnyElement {
        let palette = self.palette();
        div()
            .flex()
            .flex_col()
            .items_center()
            .py_5()
            .child(div().text_size(px(28.)).child("八卦八字"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child("八字排盘引擎 · 批语库 · 传统文化参考"),
            )
            .into_any_element()
    }

    fn render_gender_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        GenderChoice::ALL
            .into_iter()
            .map(|choice| {
                let button = Button::new(choice.id()).label(choice.label()).compact();
                let button = if self.gender == choice {
                    button.primary()
                } else {
                    button.secondary()
                };
                button
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.gender = choice;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_boundary_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        BoundaryChoice::ALL
            .into_iter()
            .map(|choice| {
                let button = Button::new(choice.id()).label(choice.label()).compact();
                let button = if self.boundary == choice {
                    button.primary()
                } else {
                    button.secondary()
                };
                button
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.boundary = choice;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_action_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .gap_2()
            .child(
                Button::new("submit")
                    .primary()
                    .label("排盘并看批语")
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.compute(cx);
                    })),
            )
            .child(
                Button::new("save-record")
                    .secondary()
                    .label("保存当前排盘")
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.save_current(cx);
                    })),
            )
            .child(
                Button::new("help-toggle")
                    .secondary()
                    .label(if self.show_help {
                        "收起帮助"
                    } else {
                        "怎么看八字"
                    })
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.show_help = !this.show_help;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_mode_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        DisplayMode::ALL
            .into_iter()
            .map(|choice| {
                let button = Button::new(choice.id()).label(choice.name()).compact();
                let button = if self.display_mode == choice {
                    button.primary()
                } else {
                    button.secondary()
                };
                button
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.display_mode = choice;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_strength_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        StrengthMethod::ALL
            .into_iter()
            .map(|choice| {
                let id = match choice {
                    StrengthMethod::Simple => "strength-simple",
                    StrengthMethod::Weighted => "strength-weighted",
                };
                let button = Button::new(id).label(choice.name()).compact();
                let button = if self.strength_method == choice {
                    button.primary()
                } else {
                    button.secondary()
                };
                button
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.strength_method = choice;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let gender_buttons = self.render_gender_buttons(cx);
        let boundary_buttons = self.render_boundary_buttons(cx);
        let strength_buttons = self.render_strength_buttons(cx);
        let mode_buttons = self.render_mode_buttons(cx);

        let mut fields: Vec<AnyElement> = vec![field(
            &palette,
            "出生时间（北京时间）",
            div().w(px(230.)).child(
                DatePicker::new(&self.date_picker)
                    .placeholder("YYYY-MM-DD HH:MM")
                    .w(px(230.)),
            ),
        )];
        fields.extend(place_picker::render_fields(&self.places, &palette));
        fields.extend([
            field(
                &palette,
                "经度（选填，启用真太阳时）",
                Input::new(&self.longitude_input)
                    .id("longitude-input")
                    .w(px(190.)),
            ),
            field(
                &palette,
                "性别",
                div().flex().gap_2().children(gender_buttons),
            ),
            field(
                &palette,
                "换日规则",
                div().flex().gap_2().children(boundary_buttons),
            ),
            field(
                &palette,
                "旺衰算法",
                div().flex().gap_2().children(strength_buttons),
            ),
            field(
                &palette,
                "批语显示",
                div().flex().gap_2().children(mode_buttons),
            ),
        ]);

        if self.boundary == BoundaryChoice::Midnight {
            fields.push(field(
                &palette,
                "晚子时（23:00-23:59）",
                Checkbox::new("midnight-next")
                    .label("时干按次日日干起")
                    .checked(self.midnight_next_day)
                    .on_click(cx.listener(|this, checked, _window, cx| {
                        this.midnight_next_day = *checked;
                        cx.notify();
                    })),
            ));
        }

        fields.push(field(&palette, "操作", self.render_action_buttons(cx)));

        div()
            .mx_6()
            .mb_3()
            .p_4()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_4()
            .bg(rgb(palette.panel_bg))
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.line))
            .children(fields)
            .into_any_element()
    }

    fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let mut content: Vec<AnyElement> = Vec::new();
        if self.show_help {
            content.push(help::render_help(&palette));
        }
        match &self.result {
            Some(result) => content.push(render_result(&palette, result, self.display_mode)),
            None => content.push(
                div()
                    .text_color(rgb(palette.muted))
                    .child("输入出生时间后点击“排盘并看批语”。")
                    .into_any_element(),
            ),
        }
        if !self.records.is_empty() {
            let rows = self.records.iter().map(|record| {
                let record = record.clone();
                let label = format!(
                    "#{}  {}  性别：{}  换日：{}  保存于 {}",
                    record.id,
                    record.input_datetime,
                    record.gender.as_deref().unwrap_or("未提供"),
                    record.day_boundary,
                    record.created_at
                );
                Button::new(format!("record-{}", record.id))
                    .secondary()
                    .compact()
                    .label(label)
                    .on_click(cx.listener(move |this, _event, window, cx| {
                        this.load_record(record.clone(), window, cx);
                    }))
                    .into_any_element()
            });
            content.push(section(
                &palette,
                "历史记录（点击载入）",
                div().flex().flex_col().gap_1().children(rows),
            ));
        }
        content.push(
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child("时间默认按北京时间（东八区）民用时；填写经度后按真太阳时校正。")
                .child(div().child(
                    "命理批语属于传统文化解释体系，仅供文化研究与娱乐参考，不构成任何决策依据。",
                ))
                .into_any_element(),
        );

        div()
            .id("result-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .px_6()
            .pb_8()
            .flex()
            .flex_col()
            .gap_3()
            .children(content)
            .into_any_element()
    }
}

impl Render for BaziApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette();
        let maximized = window.is_maximized();
        let mut root = div()
            .id("root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.bg))
            .text_color(rgb(palette.ink))
            .child(self.render_header())
            .child(self.render_form(cx));

        if let Some(error) = &self.error {
            root = root.child(
                div()
                    .mx_6()
                    .mb_2()
                    .text_sm()
                    .text_color(rgb(palette.danger))
                    .child(error.clone()),
            );
        }

        if let Some(message) = &self.saved_message {
            root = root.child(
                div()
                    .mx_6()
                    .mb_2()
                    .text_sm()
                    .text_color(rgb(palette.success))
                    .child(message.clone()),
            );
        }

        root.child(self.render_body(cx))
            .child(self.render_window_bar(maximized, cx))
    }
}

impl BaziApp {
    fn render_window_bar(&self, maximized: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.palette();
        let theme_icon = if self.dark_mode {
            IconName::Moon
        } else {
            IconName::Sun
        };
        div()
            .id("window-bar")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(34.))
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .px_2()
            .on_mouse_down(MouseButton::Left, |_event, window, _cx| {
                if !window.default_prevented() {
                    window.start_window_move();
                }
            })
            .on_double_click(|_event, window, _cx| window.zoom_window())
            .on_mouse_down(MouseButton::Right, |event, window, _cx| {
                window.show_window_menu(event.position);
            })
            .child(window_icon_button(
                &palette,
                "theme-toggle",
                theme_icon,
                cx.listener(|this, _event, window, cx| {
                    this.dark_mode = !this.dark_mode;
                    let mode = if this.dark_mode {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    Theme::change(mode, Some(window), cx);
                    cx.notify();
                }),
            ))
            .child(window_control_button(
                &palette,
                "win-min",
                "—",
                false,
                |window, _cx| window.minimize_window(),
            ))
            .child(window_control_button(
                &palette,
                "win-max",
                if maximized { "❐" } else { "□" },
                false,
                |window, _cx| window.zoom_window(),
            ))
            .child(window_control_button(
                &palette,
                "win-close",
                "×",
                true,
                |window, _cx| window.remove_window(),
            ))
            .into_any_element()
    }
}

fn match_judgments(chart: &bazi::Chart, dsn: Option<&str>) -> Result<Vec<MatchedJudgment>> {
    let facts = crate::facts::build_facts(chart);
    let rules = db::load_rules_fallback(dsn, None)?;
    Ok(interpreter::match_rules(&rules, &facts))
}

const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

fn window_icon() -> Option<Arc<image::RgbaImage>> {
    let image = image::load_from_memory_with_format(APP_ICON_PNG, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    Some(Arc::new(image))
}

fn parse_picker_datetime(input: &str) -> Option<jiff::civil::DateTime> {
    let text = input.trim();
    let formats = [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
        "%Y-%m-%d",
        "%Y/%m/%d",
    ];
    formats
        .iter()
        .find_map(|format| jiff::civil::DateTime::strptime(format, text).ok())
}

pub fn run(dsn: Option<String>) -> Result<()> {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Light, None, cx);
            let bounds = Bounds::centered(None, size(px(1180.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_decorations: Some(WindowDecorations::Client),
                icon: window_icon(),
                app_id: Some("baguabazi".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("八卦八字".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: true,
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| BaziApp::new(window, cx, dsn.clone()))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    Ok(())
}
