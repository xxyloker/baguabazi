//! 界面省市联动选择器：选择省份后刷新城市列表，选择城市后回填经度。

use gpui_kit::component::input::InputState;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, SharedString, Subscription, Window, div, px};

use crate::places::{self, City};

use super::BaziApp;
use super::theme::Palette;
use super::widgets::field;

type PlaceSelect = SelectState<SearchableVec<SharedString>>;

/// 省份 / 城市选择器的实体与订阅。
pub(super) struct PlaceSelects {
    pub(super) province: Entity<PlaceSelect>,
    pub(super) city: Entity<PlaceSelect>,
    city_options: Vec<City>,
    _subscriptions: Vec<Subscription>,
}

pub(super) fn build(
    window: &mut Window,
    cx: &mut Context<BaziApp>,
    dsn: Option<&str>,
) -> PlaceSelects {
    let province_items: Vec<SharedString> = places::load_province_names(dsn)
        .into_iter()
        .map(SharedString::from)
        .collect();
    let province =
        cx.new(|cx| SelectState::new(SearchableVec::new(province_items), None, window, cx));
    let city = cx.new(|cx| {
        SelectState::new(
            SearchableVec::new(Vec::<SharedString>::new()),
            None,
            window,
            cx,
        )
    });

    let province_subscription = cx.subscribe_in(
        &province,
        window,
        |this: &mut BaziApp,
         _entity,
         event: &SelectEvent<SearchableVec<SharedString>>,
         window,
         cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                let dsn = this.dsn.clone();
                let longitude_input = this.longitude_input.clone();
                this.places.select_province(
                    value.clone(),
                    dsn.as_deref(),
                    &longitude_input,
                    window,
                    cx,
                );
            }
        },
    );
    let city_subscription = cx.subscribe_in(
        &city,
        window,
        |this: &mut BaziApp,
         _entity,
         event: &SelectEvent<SearchableVec<SharedString>>,
         window,
         cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                let dsn = this.dsn.clone();
                let longitude_input = this.longitude_input.clone();
                this.places.select_city(
                    value.clone(),
                    dsn.as_deref(),
                    &longitude_input,
                    window,
                    cx,
                );
            }
        },
    );

    PlaceSelects {
        province,
        city,
        city_options: Vec::new(),
        _subscriptions: vec![province_subscription, city_subscription],
    }
}

impl PlaceSelects {
    /// 选择省份：刷新该省城市列表，并清空城市选择与旧经度。
    fn select_province(
        &mut self,
        province: SharedString,
        dsn: Option<&str>,
        longitude_input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<BaziApp>,
    ) {
        let cities = places::load_cities_for(dsn, province.as_ref());
        let items: Vec<SharedString> = cities
            .iter()
            .map(|city| SharedString::from(city.name.clone()))
            .collect();
        self.city_options = cities;
        self.city.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(items), window, cx);
            state.set_selected_index(None, window, cx);
        });
        longitude_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        cx.notify();
    }

    /// 选择城市：把城市经度写入经度输入框（保留两位小数）。
    fn select_city(
        &mut self,
        city: SharedString,
        dsn: Option<&str>,
        longitude_input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<BaziApp>,
    ) {
        let Some(province) = self.province.read(cx).selected_value().cloned() else {
            return;
        };
        let found = self
            .city_options
            .iter()
            .find(|item| item.name == city.as_ref())
            .cloned()
            .or_else(|| places::find_city_with_fallback(dsn, province.as_ref(), city.as_ref()));
        let Some(city) = found else {
            return;
        };
        longitude_input.update(cx, |state, cx| {
            state.set_value(format!("{:.2}", city.longitude), window, cx);
        });
        cx.notify();
    }

    /// 清空省市选择（载入历史记录后调用）。
    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<BaziApp>) {
        self.city_options.clear();
        self.province.update(cx, |state, cx| {
            state.set_selected_index(None, window, cx);
        });
        self.city.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(Vec::<SharedString>::new()), window, cx);
            state.set_selected_index(None, window, cx);
        });
        cx.notify();
    }
}

/// 渲染“省份 / 城市”两个表单字段。
pub(super) fn render_fields(places: &PlaceSelects, palette: &Palette) -> Vec<AnyElement> {
    let city_disabled = places.city_options.is_empty();
    vec![
        field(
            palette,
            "省份（选择后联动城市）",
            div().w(px(150.)).child(
                Select::new(&places.province)
                    .id("province-select")
                    .placeholder("选择省份")
                    .w(px(150.))
                    .menu_width(px(190.)),
            ),
        ),
        field(
            palette,
            "城市（自动填充经度）",
            div().w(px(150.)).child(
                Select::new(&places.city)
                    .id("city-select")
                    .placeholder("选择城市")
                    .disabled(city_disabled)
                    .w(px(150.))
                    .menu_width(px(190.)),
            ),
        ),
    ]
}
