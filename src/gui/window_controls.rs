use gpui_kit::{
    assets::IconName,
    component::{h_flex, ActiveTheme, Icon},
    gpui::{
        div, px, App, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
        Window, WindowControlArea,
    },
};

use crate::gui::theme::AppColors;

pub const WINDOW_CONTROLS_HEIGHT: f32 = 32.;
const CONTROL_BUTTON_WIDTH: f32 = 44.;
const CONTROL_ICON_SIZE: f32 = 14.;

/// The 32 px row above the save file bar: drag area plus minimize, maximize,
/// close. On Windows the OS hit-tests these areas, which also gives native
/// double-click-to-maximize and snap layouts.
pub fn window_controls_row(window: &Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let maximize_icon = if window.is_maximized() {
        IconName::WindowRestore
    } else {
        IconName::Square
    };
    h_flex()
        .h(px(WINDOW_CONTROLS_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .child(
            div()
                .id("window-drag-area")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(control_button(
            "minimize",
            IconName::Minus,
            WindowControlArea::Min,
            theme.muted,
            cx,
        ))
        .child(control_button(
            "maximize",
            maximize_icon,
            WindowControlArea::Max,
            theme.muted,
            cx,
        ))
        .child(control_button(
            "close",
            IconName::X,
            WindowControlArea::Close,
            AppColors::global(cx).destructive_fill,
            cx,
        ))
}

fn control_button(
    id: &'static str,
    icon: IconName,
    area: WindowControlArea,
    hover_fill: Hsla,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(SharedString::from(id))
        .w(px(CONTROL_BUTTON_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme.muted_foreground)
        .hover(move |style| style.bg(hover_fill))
        .window_control_area(area)
        .child(Icon::new(icon).size(px(CONTROL_ICON_SIZE)))
}
