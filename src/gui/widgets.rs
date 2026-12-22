//! 通用 UI 小部件与窗口控制按钮。

use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Div, IntoElement, MouseButton, Window, div, px, rgb};

use super::theme::Palette;

pub(super) fn field(palette: &Palette, label: &str, control: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .text_color(rgb(palette.muted))
                .child(label.to_string()),
        )
        .child(control)
        .into_any_element()
}

pub(super) fn panel(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .bg(rgb(palette.panel_bg))
        .rounded_md()
        .border_1()
        .border_color(rgb(palette.line))
}

pub(super) fn section(palette: &Palette, title: &str, content: impl IntoElement) -> AnyElement {
    panel(palette)
        .child(
            div()
                .text_lg()
                .text_color(rgb(palette.accent))
                .child(title.to_string()),
        )
        .child(content)
        .into_any_element()
}

pub(super) fn window_control_button(
    palette: &Palette,
    id: &'static str,
    symbol: &'static str,
    close: bool,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = if close {
        rgb(0xc0392b)
    } else {
        rgb(palette.control_hover)
    };
    let active_bg = if close {
        rgb(0xa93226)
    } else {
        rgb(palette.control_active)
    };
    let hover_fg = if close {
        rgb(0xffffff)
    } else {
        rgb(palette.ink)
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.))
        .h(px(28.))
        .rounded_md()
        .text_size(px(15.))
        .text_color(rgb(palette.ink))
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .active(move |style| style.bg(active_bg).text_color(hover_fg))
        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            action(window, cx);
        })
        .child(symbol.to_string())
        .into_any_element()
}

pub(super) fn window_icon_button(
    palette: &Palette,
    id: &'static str,
    icon: IconName,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = rgb(palette.control_hover);
    let active_bg = rgb(palette.control_active);
    let hover_fg = rgb(palette.ink);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(34.))
        .h(px(28.))
        .rounded_md()
        .text_color(rgb(palette.ink))
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .active(move |style| style.bg(active_bg).text_color(hover_fg))
        .on_mouse_down(MouseButton::Left, |_event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(Icon::new(icon).small())
        .into_any_element()
}
