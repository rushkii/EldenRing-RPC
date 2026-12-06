//! Dark shadcn `zinc` tokens from `docs/gui/design-tokens.md`. The only place
//! colors are written.

use crate::gui::{
    fonts::{installed_font_families, resolve_font_family, BUNDLED_MONO_FONT, BUNDLED_UI_FONT},
    settings::FontSettings,
};
use gpui_kit::{
    component::{Theme, ThemeMode},
    gpui::{px, rgb, rgba, App, Global, Hsla, Pixels},
};

const FOREGROUND: u32 = 0xfafafa;
const BACKGROUND: u32 = 0x09090b;
const CARD: u32 = 0x18181b;
const ZINC_800: u32 = 0x27272a;
const SIDEBAR_FOREGROUND: u32 = 0xd4d4d8;
const MUTED_FOREGROUND: u32 = 0xa1a1aa;
const RING: u32 = 0x71717a;
const PRIMARY: u32 = 0x193cb8;
const PRIMARY_HOVER: u32 = 0x1e47d6;
const PRIMARY_FOREGROUND: u32 = 0xeff6ff;
const SIDEBAR_PRIMARY: u32 = 0x2b7fff;
const LINK: u32 = 0x60a5fa;
const LINK_HOVER: u32 = 0x93c5fd;
const DESTRUCTIVE: u32 = 0xff6467;
const DESTRUCTIVE_TEXT: u32 = 0xff8a8c;
const SUCCESS: u32 = 0x34d399;
const WARNING: u32 = 0xfbbf24;

const BORDER: u32 = 0xfafafa1a;
const INPUT_BORDER: u32 = 0xfafafa26;
const INPUT_FILL: u32 = 0xfafafa0b;
const PRIMARY_TINT: u32 = 0x193cb829;
const DESTRUCTIVE_TINT: u32 = 0xff646733;
const SUCCESS_TINT: u32 = 0x34d3991f;
const WARNING_TINT: u32 = 0xfbbf241f;

const BASE_RADIUS: f32 = 10.;
const CONTROL_RADIUS: f32 = 8.;

/// Tokens with no `gpui-component` theme field.
pub struct AppColors {
    pub card: Hsla,
    pub card_border: Hsla,
    pub input_fill: Hsla,
    pub sidebar_item_foreground: Hsla,
    pub resolved_value: Hsla,
    pub resolved_value_fill: Hsla,
    pub destructive_text: Hsla,
    pub destructive_fill: Hsla,
    pub success: Hsla,
    pub success_fill: Hsla,
    pub warning: Hsla,
    pub warning_fill: Hsla,
    pub control_radius: Pixels,
    pub card_radius: Pixels,
}

impl Global for AppColors {}

impl AppColors {
    pub fn global(cx: &App) -> &AppColors {
        cx.global::<AppColors>()
    }
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn translucent(hex_with_alpha: u32) -> Hsla {
    rgba(hex_with_alpha).into()
}

pub fn apply_dark_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_size = px(12.);
        theme.radius = px(CONTROL_RADIUS);
        theme.radius_lg = px(BASE_RADIUS);

        theme.background = color(BACKGROUND);
        theme.foreground = color(FOREGROUND);
        theme.border = translucent(BORDER);
        theme.input = translucent(INPUT_BORDER);
        theme.ring = color(RING);
        theme.caret = color(FOREGROUND);
        theme.selection = translucent(PRIMARY_TINT);
        theme.muted = color(ZINC_800);
        theme.muted_foreground = color(MUTED_FOREGROUND);
        theme.secondary = color(ZINC_800);
        theme.secondary_hover = color(ZINC_800);
        theme.secondary_active = color(ZINC_800);
        theme.secondary_foreground = color(FOREGROUND);
        theme.accent = color(ZINC_800);
        theme.accent_foreground = color(FOREGROUND);
        theme.popover = color(CARD);
        theme.popover_foreground = color(FOREGROUND);
        theme.group_box = color(CARD);
        theme.group_box_foreground = color(FOREGROUND);

        theme.primary = color(PRIMARY);
        theme.primary_hover = color(PRIMARY_HOVER);
        theme.primary_active = color(PRIMARY);
        theme.primary_foreground = color(PRIMARY_FOREGROUND);
        theme.button_primary = color(PRIMARY);
        theme.button_primary_hover = color(PRIMARY_HOVER);
        theme.button_primary_active = color(PRIMARY);
        theme.button_primary_foreground = color(PRIMARY_FOREGROUND);
        theme.link = color(LINK);
        theme.link_hover = color(LINK_HOVER);
        theme.link_active = color(LINK);

        theme.danger = color(DESTRUCTIVE);
        theme.danger_hover = color(DESTRUCTIVE);
        theme.danger_active = color(DESTRUCTIVE);
        theme.danger_foreground = color(DESTRUCTIVE_TEXT);
        theme.success = color(SUCCESS);
        theme.success_foreground = color(SUCCESS);
        theme.warning = color(WARNING);
        theme.warning_foreground = color(WARNING);

        theme.sidebar = color(CARD);
        theme.sidebar_foreground = color(SIDEBAR_FOREGROUND);
        theme.sidebar_accent = color(ZINC_800);
        theme.sidebar_accent_foreground = color(FOREGROUND);
        theme.sidebar_border = translucent(BORDER);
        theme.sidebar_primary = color(SIDEBAR_PRIMARY);
        theme.sidebar_primary_foreground = color(PRIMARY_FOREGROUND);

        theme.tab_bar = color(ZINC_800);
        theme.tab_bar_segmented = color(ZINC_800);
        theme.tab = color(ZINC_800);
        theme.tab_foreground = color(MUTED_FOREGROUND);
        theme.tab_active = color(BACKGROUND);
        theme.tab_active_foreground = color(FOREGROUND);

        theme.switch = color(ZINC_800);
        theme.switch_thumb = color(FOREGROUND);
        theme.title_bar = color(BACKGROUND);
        theme.title_bar_border = translucent(BORDER);
        theme.status_bar = color(BACKGROUND);
        theme.status_bar_border = translucent(BORDER);
        theme.window_border = translucent(BORDER);
        theme.scrollbar = color(BACKGROUND);
        theme.scrollbar_thumb = color(ZINC_800);
        theme.scrollbar_thumb_hover = color(RING);
        theme.colors.list = color(CARD);
        theme.list_hover = color(ZINC_800);
        theme.list_active = translucent(PRIMARY_TINT);
        theme.list_active_border = color(SIDEBAR_PRIMARY);
    });
    cx.set_global(AppColors {
        card: color(CARD),
        card_border: translucent(BORDER),
        input_fill: translucent(INPUT_FILL),
        sidebar_item_foreground: color(SIDEBAR_FOREGROUND),
        resolved_value: color(LINK_HOVER),
        resolved_value_fill: translucent(PRIMARY_TINT),
        destructive_text: color(DESTRUCTIVE_TEXT),
        destructive_fill: translucent(DESTRUCTIVE_TINT),
        success: color(SUCCESS),
        success_fill: translucent(SUCCESS_TINT),
        warning: color(WARNING),
        warning_fill: translucent(WARNING_TINT),
        control_radius: px(CONTROL_RADIUS),
        card_radius: px(BASE_RADIUS),
    });
}

/// Uses the chosen families, or the bundled ones when a choice is no longer installed.
pub fn apply_fonts(fonts: &FontSettings, cx: &mut App) {
    let installed = installed_font_families(cx);
    let ui_font = resolve_font_family(&fonts.ui_font_family, BUNDLED_UI_FONT, &installed);
    let mono_font = resolve_font_family(&fonts.mono_font_family, BUNDLED_MONO_FONT, &installed);
    Theme::update(cx, |theme| {
        theme.font_family = ui_font.into();
        theme.mono_font_family = mono_font.into();
    });
    cx.refresh_windows();
}
