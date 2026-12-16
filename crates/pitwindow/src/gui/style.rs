//! Farben, Icons und kleine Bausteine fuer das Aussehen.

use gpui_kit::component::Icon;
use gpui_kit::*;

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn ca(hex: u32, alpha: f32) -> Hsla {
    c(hex).alpha(alpha)
}

pub const BG: u32 = 0x09090b;
pub const SIDEBAR: u32 = 0x0d0d10;
pub const CARD: u32 = 0x121216;
pub const CARD_HI: u32 = 0x18181d;
pub const FIELD: u32 = 0x1a1a20;
pub const BORDER: u32 = 0x24242b;
pub const BORDER_HI: u32 = 0x34343d;
pub const TEXT: u32 = 0xf4f4f5;
pub const MUTED: u32 = 0xa1a1aa;
pub const SUBTLE: u32 = 0x6b6b76;
pub const ACCENT: u32 = 0xd946ef;
pub const ACCENT2: u32 = 0x8b5cf6;
pub const CYAN: u32 = 0x22d3ee;
pub const GREEN: u32 = 0x22c55e;
pub const AMBER: u32 = 0xf59e0b;
pub const RED: u32 = 0xef4444;

pub fn accent_gradient() -> Background {
    linear_gradient(135.0, linear_color_stop(c(ACCENT), 0.0), linear_color_stop(c(ACCENT2), 1.0))
}

pub mod icons {
    macro_rules! icon {
        ($name:ident, $file:literal) => {
            pub const $name: &[u8] = include_bytes!(concat!("../../assets/icons/", $file, ".svg"));
        };
    }
    icon!(GAMEPAD, "gamepad-2");
    icon!(PLUS, "plus");
    icon!(MINUS, "minus");
    icon!(TRASH, "trash");
    icon!(COPY, "copy");
    icon!(EYE, "eye");
    icon!(EYE_OFF, "eye-off");
    icon!(SETTINGS, "settings");
    icon!(KEYBOARD, "keyboard");
    icon!(MONITOR, "monitor");
    icon!(PEN, "pen-tool");
    icon!(REFRESH, "refresh-cw");
    icon!(FOLDER, "folder-open");
    icon!(FILE, "file-text");
    icon!(POWER, "power");
    icon!(CIRCLE, "circle");
    icon!(SQUARE, "square");
    icon!(SQUARE_ROUND, "square-round-corner");
    icon!(RING, "circle-dot");
    icon!(POLYGON, "pentagon");
    icon!(UNDO, "undo-2");
    icon!(SCAN, "scan");
    icon!(PALETTE, "palette");
    icon!(INFO, "info");
    icon!(CHECK, "check");
    icon!(MOVE, "move");
    icon!(FIT, "maximize-2");
    icon!(LAYERS, "layers");
    icon!(OK, "circle-check");
    icon!(ALERT, "circle-alert");
    icon!(BOOK, "book-open");
    icon!(CENTER, "locate-fixed");
}

pub fn icon(data: &'static [u8], color: u32) -> Icon {
    Icon::empty().data(data).size_4().text_color(c(color))
}

pub fn icon_sm(data: &'static [u8], color: u32) -> Icon {
    Icon::empty().data(data).size_3p5().text_color(c(color))
}

/// Karte mit Rand und Titelzeile.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(c(CARD))
        .border_1()
        .border_color(c(BORDER))
        .rounded_xl()
}

pub fn card_header(title: impl Into<SharedString>, ic: &'static [u8]) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_4()
        .pt_3p5()
        .pb_2()
        .child(icon_sm(ic, SUBTLE))
        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(MUTED)).child(title.into().to_uppercase()))
}

pub fn section_label(title: impl Into<SharedString>) -> Div {
    div()
        .px_3()
        .pt_4()
        .pb_1p5()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(SUBTLE))
        .child(title.into().to_uppercase())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Knopf; Klick-Handler setzt der Aufrufer mit `.on_click(...)`.
pub fn button(id: impl Into<ElementId>, ic: Option<&'static [u8]>, label: impl Into<SharedString>, kind: Btn) -> Stateful<Div> {
    let label: SharedString = label.into();
    let (bg, hover, fg, border) = match kind {
        Btn::Primary => (None, None, TEXT, None),
        Btn::Secondary => (Some(ca(TEXT, 0.06)), Some(ca(TEXT, 0.11)), TEXT, Some(c(BORDER_HI))),
        Btn::Ghost => (None, Some(ca(TEXT, 0.07)), MUTED, None),
        Btn::Danger => (Some(ca(RED, 0.12)), Some(ca(RED, 0.22)), 0xfca5a5, Some(ca(RED, 0.35))),
    };
    let mut d = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap_1p5()
        .h_8()
        .px_3()
        .rounded_lg()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(fg))
        .cursor_pointer();
    if kind == Btn::Primary {
        d = d.bg(accent_gradient()).shadow_md().hover(|s| s.opacity(0.9));
    }
    if let Some(b) = bg {
        d = d.bg(b);
    }
    if let Some(h) = hover {
        d = d.hover(move |s| s.bg(h));
    }
    if let Some(b) = border {
        d = d.border_1().border_color(b);
    }
    if let Some(i) = ic {
        d = d.child(icon_sm(i, fg));
    }
    if !label.is_empty() {
        d = d.child(label);
    }
    d
}

/// Quadratischer Icon-Knopf.
pub fn icon_button(id: impl Into<ElementId>, ic: &'static [u8], color: u32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size_7()
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(ca(TEXT, 0.08)))
        .child(icon_sm(ic, color))
}

/// Kleiner Status-Punkt mit Text.
pub fn status_pill(ok: bool, text: impl Into<SharedString>) -> Div {
    let col = if ok { GREEN } else { AMBER };
    div()
        .flex()
        .items_center()
        .gap_2()
        .h_6()
        .px_2p5()
        .rounded_full()
        .bg(ca(col, 0.12))
        .border_1()
        .border_color(ca(col, 0.3))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(if ok { 0x86efac } else { 0xfcd34d }))
        .child(div().size_1p5().rounded_full().bg(c(col)))
        .child(text.into())
}

/// Tastenkappe.
pub fn kbd(key: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w_6()
        .h_6()
        .px_1p5()
        .rounded_md()
        .bg(c(FIELD))
        .border_1()
        .border_color(c(BORDER_HI))
        .border_b_2()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(TEXT))
        .child(key.into())
}
