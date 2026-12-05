//! Drawing an open edit field's text with its caret and selection, and finding the character a click lands on. The same file is
//! in the monitor and collab desktop apps (the behaviour is `songnotes_theme::edit`; this is its GPUI half).

use gpui::{AnyElement, Bounds, Context, IntoElement, ParentElement, Pixels, Styled, Window, canvas, div, px, rgb};
use songnotes_theme as theme;
use songnotes_theme::edit::Caret;

/// `text` with the selection shaded and a solid caret, and a canvas that hands `set_bounds` where the text sits (keep it, and give it
/// to [`index_at`] when the field is clicked).
pub fn caret_text<V: 'static>(text: &str, caret: Caret, cx: &mut Context<V>, set_bounds: impl Fn(&mut V, Bounds<Pixels>) + 'static) -> AnyElement {
    let (lo, hi) = caret.range(text);
    let part = |from: usize, to: usize| -> String { text.chars().skip(from).take(to - from).collect() };
    let entity = cx.entity();
    div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .child(div().child(part(0, lo)))
        .child(div().bg(rgb(theme::JADE)).text_color(rgb(theme::INK)).child(part(lo, hi)))
        .child(div().w(px(1.0)).h(px(14.0)).bg(rgb(theme::TEXT)).mx(px(-0.5)))
        .child(div().child(part(hi, text.chars().count())))
        .child(
            canvas(
                move |bounds, _, cx| {
                    entity.update(cx, |this, _| set_bounds(this, bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0(),
        )
        .into_any_element()
}

/// The character of `text` that a click at `x` lands before, given where [`caret_text`] laid the text out.
pub fn index_at(text: &str, x: Pixels, bounds: Bounds<Pixels>, window: &Window) -> usize {
    if text.is_empty() {
        return 0;
    }
    let run = window.text_style().to_run(text.len());
    let shaped = window.text_system().shape_line(text.to_string().into(), px(14.0), &[run], None);
    let (width, shown) = (f32::from(shaped.width), f32::from(bounds.size.width) - 1.0);
    if width <= 0.0 || shown <= 0.0 {
        return text.chars().count();
    }
    let rel = (f32::from(x) - f32::from(bounds.origin.x)).clamp(0.0, shown) * width / shown;
    let byte = shaped.closest_index_for_x(px(rel)).min(text.len());
    text[..byte].chars().count()
}

/// A key as the chord `songnotes_theme::edit` takes: the key (the character typed for a single key, else its name) behind its
/// modifiers. With Ctrl or Cmd held the key is the physical one (`"a"`, not a control code).
pub fn chord(key: &str, key_char: Option<&str>, control: bool, shift: bool, alt: bool) -> String {
    let single = key.chars().count() == 1;
    let name = if single && !control && !alt { key_char.unwrap_or(key) } else { key };
    let mut s = String::new();
    if control {
        s.push_str("ctrl+");
    }
    if alt {
        s.push_str("alt+");
    }
    if shift && (!single || control) {
        s.push_str("shift+");
    }
    s.push_str(name);
    s
}
