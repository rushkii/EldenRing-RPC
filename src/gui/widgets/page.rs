use gpui_kit::{
    component::{h_flex, scroll::ScrollableElement as _},
    gpui::{div, px, InteractiveElement, IntoElement, ParentElement, SharedString, Styled},
};

const PAGE_PADDING: f32 = 24.;

/// The scrollable page area with its content column centered horizontally.
pub fn centered_page(
    id: &'static str,
    content_max_width: f32,
    content: impl IntoElement,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .w_full()
                .p(px(PAGE_PADDING))
                .justify_center()
                .child(div().w_full().max_w(px(content_max_width)).child(content)),
        )
}
