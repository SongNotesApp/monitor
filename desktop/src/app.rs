//! The GPUI view: a chromeless window with a title bar, a toolbar (transport, record, export) and a card per source (meter,
//! latency readout, arm, a typed trim with − + 0) beside the mix; the tempo is typed too. It draws a [`DeskView`] and sends [`Action`]s; the rules are in
//! `monitor_core::desk`.

use crate::audio::Audio;
use crate::caret::{caret_text, chord, index_at};
use gpui::{
    App, Context, CursorStyle, Div, FocusHandle, Focusable, Image, ImageFormat, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Render, SharedString, Stateful, Styled, Window, div, img, prelude::*, px, rgb,
};
use monitor_core::desk::{Action, Desk, DeskView, SourceRow, Typed};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// The logo slot (`branding/icon.svg` at the repo root), drawn at the start of the title bar. See `branding/README.md`.
fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> =
        LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../branding/icon.svg").to_vec())));
    LOGO.clone()
}

const BAR: f32 = 32.0;
// The colours are the shared SongNotes theme tokens (vendor/songnotes-theme), named here for what they do in this window.
use songnotes_theme as theme;
const BG: u32 = theme::INK;
const BAR_BG: u32 = theme::BAR;
const PANEL: u32 = theme::PANEL;
const BUTTON: u32 = theme::SURFACE;
const HOVER: u32 = theme::SURFACE_HI;
const TEXT: u32 = theme::TEXT;
const DIM: u32 = theme::TEXT_DIM;
const ON: u32 = theme::ACCENT_ON;
const REC: u32 = theme::REC;
const WAIT: u32 = theme::WARN;
const METER: u32 = theme::JADE;
const CLIP: u32 = theme::MAGENTA;
const LIVE: u32 = theme::JADE;
const FIELD: u32 = theme::FIELD;
const FOCUS: u32 = theme::PLAYHEAD;

/// Whether the session runs under a tiling window manager (only close is drawn then; the manager owns size and place).
pub fn tiling_detected(get: impl Fn(&str) -> Option<String>) -> bool {
    const TILING: [&str; 11] = ["hyprland", "sway", "i3", "bspwm", "niri", "river", "awesome", "dwm", "qtile", "xmonad", "herbstluftwm"];
    let desktop = get("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    TILING.iter().any(|t| desktop.split(':').any(|d| d == *t))
        || ["HYPRLAND_INSTANCE_SIGNATURE", "SWAYSOCK", "I3SOCK", "NIRI_SOCKET"].iter().any(|v| get(v).is_some())
}

/// A peak as a meter fill, 0 to 1 over −60 to 0 dBFS.
fn meter(level: f32) -> f32 {
    if level <= 0.0 { 0.0 } else { ((20.0 * level.log10() + 60.0) / 60.0).clamp(0.0, 1.0) }
}

pub struct MonitorView {
    desk: Desk<String, String>,
    _audio: Audio,
    status: String,
    tiling: bool,
    log: bool,
    exit_after: Option<u64>,
    focus: FocusHandle,
    bar_pressed: bool,
    said: Option<String>,
    /// Where the open field's text was last laid out (for a click that places the caret).
    field_bounds: gpui::Bounds<gpui::Pixels>,
}

impl Focusable for MonitorView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl MonitorView {
    pub fn new(
        desk: Desk<String, String>,
        audio: Audio,
        status: String,
        tiling: bool,
        log: bool,
        exit_after: Option<u64>,
        cx: &mut Context<Self>,
    ) -> Self {
        MonitorView {
            desk,
            _audio: audio,
            status,
            tiling,
            log,
            exit_after,
            focus: cx.focus_handle(),
            bar_pressed: false,
            said: None,
            field_bounds: Default::default(),
        }
    }

    /// Ticks the desk and redraws about thirty times a second.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        crate::x11_chromeless::apply();
        let began = Instant::now();
        cx.spawn(async move |this, cx| {
            let mut n = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                n = n.wrapping_add(1);
                let quit = this
                    .update(cx, |this, cx| {
                        if n <= 3 {
                            crate::x11_chromeless::apply();
                        }
                        this.desk.tick();
                        cx.notify();
                        this.exit_after.is_some_and(|ms| began.elapsed() >= Duration::from_millis(ms))
                    })
                    .unwrap_or(true);
                if quit {
                    cx.update(|cx| cx.quit());
                    break;
                }
            }
        })
        .detach();
    }

    fn act(&mut self, a: Action) {
        self.desk.act(a);
    }

    // ---- small parts -------------------------------------------------------------------------------------------------------

    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        color: Option<u32>,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .px_2()
            .py(px(3.0))
            .rounded_md()
            .text_sm()
            .bg(rgb(color.unwrap_or(BUTTON)))
            .text_color(rgb(color.map_or(TEXT, theme::text_on)))
            .hover(|s| s.opacity(0.85))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    act(this);
                    cx.notify();
                }),
            )
            .child(label.into())
    }

    fn control(&self, label: &'static str, cx: &mut Context<Self>, act: fn(&mut Window, &mut App)) -> impl IntoElement {
        div()
            .id(label)
            .w(px(40.0))
            .h(px(BAR))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT))
            .hover(|s| s.bg(rgb(HOVER)))
            .cursor(CursorStyle::PointingHand)
            .window_control_area(match label {
                "–" => gpui::WindowControlArea::Min,
                "□" => gpui::WindowControlArea::Max,
                _ => gpui::WindowControlArea::Close,
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    act(window, cx);
                }),
            )
            .child(label)
    }

    /// The title bar buttons, as (before the logo, after the title): the traditional order on macOS (close, minimize, maximize, at the
    /// left), minimize, maximize and close at the right elsewhere.
    fn window_buttons(&self, minimize: bool, maximize: bool, close: bool, cx: &mut Context<Self>) -> (Vec<gpui::AnyElement>, Vec<gpui::AnyElement>) {
        let mut v: Vec<gpui::AnyElement> = vec![];
        if cfg!(target_os = "macos") {
            if close {
                v.push(self.control("×", cx, |_, cx| cx.quit()).into_any_element());
            }
            if minimize {
                v.push(self.control("–", cx, |w, _| w.minimize_window()).into_any_element());
            }
            if maximize {
                v.push(self.control("□", cx, |w, _| w.zoom_window()).into_any_element());
            }
            (v, vec![])
        } else {
            if minimize {
                v.push(self.control("–", cx, |w, _| w.minimize_window()).into_any_element());
            }
            if maximize {
                v.push(self.control("□", cx, |w, _| w.zoom_window()).into_any_element());
            }
            if close {
                v.push(self.control("×", cx, |_, cx| cx.quit()).into_any_element());
            }
            (vec![], v)
        }
    }

    fn panel(title: &str) -> Div {
        div().flex().flex_col().gap_1().p_2().rounded_md().bg(rgb(PANEL)).child(div().text_sm().text_color(rgb(TEXT)).child(title.to_string()))
    }

    fn meter_bar(level: f32, clipped: bool) -> impl IntoElement {
        const H: f32 = 140.0;
        div()
            .relative()
            .w(px(12.0))
            .h(px(H))
            .flex_none()
            .rounded_sm()
            .bg(rgb(BUTTON))
            .child(div().absolute().bottom_0().left_0().w(px(12.0)).h(px(H * meter(level))).rounded_sm().bg(rgb(if clipped { CLIP } else { METER })))
    }

    fn small(text: impl Into<SharedString>, color: u32) -> Div {
        div().text_xs().text_color(rgb(color)).child(text.into())
    }

    // ---- the sections ------------------------------------------------------------------------------------------------------

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = div()
            .id("bar")
            .window_control_area(gpui::WindowControlArea::Drag)
            .w_full()
            .h(px(BAR))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .bg(rgb(BAR_BG))
            // the move starts on the first drag motion (see the root), not on the press, so a double click still arrives on X11
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, _| {
                    if ev.click_count == 2 {
                        this.bar_pressed = false;
                        window.zoom_window();
                    } else {
                        this.bar_pressed = true;
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.bar_pressed = false));
        let (lead, trail) = self.window_buttons(!self.tiling, !self.tiling, true, cx);
        bar = bar.children(lead);
        let bar = bar
            .child(img(logo()).flex_none().ml(px(8.0)).size(px(18.0)))
            .child(div().flex_none().pl(px(8.0)).text_color(rgb(DIM)).child("SongNotes monitor"))
            .child(version_label())
            .child(div().flex_1());
        bar.children(trail)
    }

    fn toolbar(&self, v: &DeskView, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = div().flex().flex_row().items_center().gap_2().px_2().py_1();
        if let Some(t) = &v.transport {
            let playing = t.rolling;
            bar = bar.child(self.button("start", "▶ Start", playing.then_some(ON), cx, |this| this.act(Action::Start))).child(self.button(
                "stop",
                "■ Stop",
                None,
                cx,
                |this| this.act(Action::Stop),
            ));
            let pos = match t.position {
                Some((bar, beat)) => format!("bar {bar} · beat {beat}"),
                None if playing => "starting".to_string(),
                None => "stopped".to_string(),
            };
            bar = bar.child(div().w(px(110.0)).text_sm().text_color(rgb(TEXT)).child(pos)).child(self.typed_field(
                "tempo",
                Typed::Tempo,
                format!("{:.0}", t.bpm),
                "BPM",
                v,
                cx,
            ));
        }
        let (rec, color) = match &v.recording {
            Some(r) if r.waiting => ("● Waiting for the bar".to_string(), WAIT),
            Some(r) => (format!("● Stop  {:.1} s", r.seconds), REC),
            None => ("● Record".to_string(), BUTTON),
        };
        bar.child(self.button("rec", rec, Some(color), cx, |this| this.act(Action::Record)))
            .child(self.button("export", "Export", v.last_take.is_some().then_some(ON), cx, |this| this.act(Action::Export)))
            .child(div().flex_1().text_sm().text_color(rgb(DIM)).child(v.message.clone().unwrap_or_default()))
    }

    /// A value that takes a typed one: click it, type, Enter applies; Escape or a click elsewhere cancels.
    fn typed_field(
        &self,
        id: impl Into<gpui::ElementId>,
        f: Typed,
        value: String,
        unit: &'static str,
        v: &DeskView,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let typing = v.typing.as_ref().filter(|(t, _)| *t == f).map(|(_, x)| x.clone());
        let open = typing.is_some();
        let mut d = div()
            .id(id)
            .flex()
            .flex_row()
            .gap_1()
            .px_1()
            .rounded_md()
            .text_sm()
            .text_color(rgb(TEXT))
            .cursor(CursorStyle::IBeam)
            .child(match &typing {
                Some(t) => caret_text(t, v.caret, cx, |this: &mut Self, b| this.field_bounds = b),
                None => value.into_any_element(),
            })
            .child(div().text_color(rgb(DIM)).child(unit))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    match &typing {
                        Some(t) => this.act(Action::TypingCaret(index_at(t, ev.position.x, this.field_bounds, window), ev.modifiers.shift)),
                        None => this.act(Action::BeginTyping(f.clone())),
                    }
                    cx.notify();
                }),
            );
        if open {
            d = d.bg(rgb(FIELD)).border_1().border_color(rgb(FOCUS));
        }
        d
    }

    fn source(&self, s: &SourceRow, v: &DeskView, cx: &mut Context<Self>) -> impl IntoElement {
        let (a, b, c, d) = (s.id.clone(), s.id.clone(), s.id.clone(), s.id.clone());
        let link = match &s.link {
            Some((state, delay)) => {
                let text = match delay {
                    Some(ms) => format!("{state} · {ms:.1} ms"),
                    None => state.clone(),
                };
                Self::small(text, if state == "live" { LIVE } else { WAIT })
            }
            None => Self::small("local", DIM),
        };
        Self::panel(&s.id)
            .w(px(170.0))
            .child(Self::small(format!("{}{}", s.kind, s.from.as_ref().map(|f| format!(" · {f}")).unwrap_or_default()), DIM))
            .child(
                div().flex().flex_row().gap_2().child(Self::meter_bar(s.level, s.clipped)).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(Self::small(format!("latency {:.1} ms", s.latency_ms), TEXT))
                        .child(Self::small(s.latency_quality, DIM))
                        .child(link),
                ),
            )
            .child(self.button(
                SharedString::from(format!("arm-{}", s.id)),
                if s.armed { "Armed" } else { "Arm" },
                s.armed.then_some(REC),
                cx,
                move |this| this.act(Action::Arm(a.clone())),
            ))
            .child(div().flex().flex_row().items_center().gap_1().child(Self::small("trim", DIM)).child(self.typed_field(
                SharedString::from(format!("trim-{}", s.id)),
                Typed::Trim(s.id.clone()),
                format!("{:+.2}", s.trim_ms),
                "ms",
                v,
                cx,
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(
                        self.button(SharedString::from(format!("tdn-{}", s.id)), "−", None, cx, move |this| {
                            this.act(Action::Trim(b.clone(), -1.0))
                        }),
                    )
                    .child(
                        self.button(SharedString::from(format!("tup-{}", s.id)), "+", None, cx, move |this| this.act(Action::Trim(c.clone(), 1.0))),
                    )
                    .child(
                        self.button(SharedString::from(format!("t0-{}", s.id)), "0", None, cx, move |this| this.act(Action::ResetTrim(d.clone()))),
                    ),
            )
    }

    fn sources(&self, v: &DeskView, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().flex_row().flex_wrap().gap_2().items_start();
        if v.sources.is_empty() {
            row = row.child(Self::panel("No sources").child(Self::small("Start with --live NAME=LINKFILE:NODE/PORT", DIM)));
        }
        for s in &v.sources {
            row = row.child(self.source(s, v, cx));
        }
        row.child(
            Self::panel("mix")
                .w(px(90.0))
                .items_center()
                .child(Self::meter_bar(v.mix_level, v.mix_level >= 1.0))
                .child(Self::small("stems only", DIM)),
        )
    }
}

impl Render for MonitorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = self.desk.view();
        if self.log && v.message != self.said {
            if let Some(m) = &v.message {
                println!("message: {m}");
            }
            self.said = v.message.clone();
        }
        div()
            .id("root")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, _| {
                if this.bar_pressed && ev.pressed_button == Some(MouseButton::Left) {
                    this.bar_pressed = false;
                    window.start_window_move();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.bar_pressed = false))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.act(Action::CancelTyping);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                let m = &k.modifiers;
                let ctrl = m.control || m.platform;
                // a typed character as itself ("+" is shift and "="), a named key by its name; Ctrl or Cmd with it, a chord
                let key = chord(&k.key, k.key_char.as_deref(), ctrl, m.shift, m.alt);
                let view = this.desk.view();
                match (ctrl, k.key.as_str(), view.typing.as_ref()) {
                    (true, "c" | "x", Some((_, text))) => {
                        if let Some(sel) = view.caret.selection(text) {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(sel));
                            if k.key == "x" {
                                this.act(Action::TypingKey("delete".into()));
                            }
                        }
                    }
                    (true, "v", Some(_)) => {
                        if let Some(pasted) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            this.act(Action::TypingPaste(pasted));
                        }
                    }
                    _ => this.act(Action::TypingKey(key)),
                }
                cx.notify();
            }))
            .child(self.title_bar(cx))
            .child(self.toolbar(&v, cx))
            .child(div().id("main").flex_1().p_2().overflow_y_scroll().child(self.sources(&v, cx)))
            .child(div().px_2().py_1().text_xs().text_color(rgb(DIM)).bg(rgb(BAR_BG)).child(self.status.clone()))
    }
}

/// The small version text by the title, with the About tooltip (see `version`).
fn version_label() -> impl IntoElement {
    div()
        .id("version")
        .flex_none()
        .pl(px(8.0))
        .pr(px(12.0))
        .text_xs()
        .text_color(rgb(DIM))
        .child(crate::version::LABEL)
        .tooltip(|_, cx| cx.new(|_| Tip(format!("About: SongNotes monitor {}", crate::version::ABOUT).into())).into())
}

/// A tooltip in the theme's colours.
struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(BAR_BG))
            .border_1()
            .border_color(rgb(theme::LINE))
            .text_xs()
            .text_color(rgb(TEXT))
            .child(self.0.clone())
    }
}
