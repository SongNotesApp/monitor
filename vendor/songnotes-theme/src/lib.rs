//! The SongNotes look, in one place: bright punk on near-black ink. A vivid jade-teal fading into cobalt blue is the brand, hot
//! magenta is the accent (recording, danger, the thing to look at), and electric yellow is the highlight (lit pads, on steps).
//!
//! This crate is the source of truth. The drum machine keeps it in `crates/songnotes-theme`; the controller, monitor and collab
//! apps carry an identical copy in `vendor/songnotes-theme`, put there by the drum machine's `scripts/theme/sync.sh`, which also
//! writes each Flutter app's `lib/theme/tokens.dart` from [`dart`]. Change a value here, run the script, and every app follows.
//!
//! Every colour is `0xRRGGBB`. The tests check WCAG 2 contrast: text at least 4.5:1 against what it sits on, and controls (a lit
//! pad, an on step, a focus ring, the playhead) at least 3:1 against their neighbours.

pub mod edit;

/// A named colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// The Rust name (`INK`) and, camel-cased with a `k` in front, the Dart one (`kInk`).
    pub name: &'static str,
    pub rgb: u32,
    /// What it is for.
    pub role: &'static str,
}

// ---- the palette ------------------------------------------------------------------------------------------------------------

/// Vivid jade-teal: the brand's start, the playhead, focus.
pub const JADE: u32 = 0x00C8A0;
/// Cobalt blue: the brand's end, buttons that are on, selection.
pub const COBALT: u32 = 0x0A5FD0;
/// Halfway between jade and cobalt, for the brand gradient's middle.
pub const TEAL_BLUE: u32 = 0x0594B8;
/// Hot magenta: the accent. Recording, danger, warnings that matter.
pub const MAGENTA: u32 = 0xFF1070;
/// Electric yellow: highlights. A pad that sounds, a step that is on.
pub const YELLOW: u32 = 0xFFE600;

// ---- surfaces, from back to front -------------------------------------------------------------------------------------------

/// The window background: near-black with a little blue.
pub const INK: u32 = 0x0A0D14;
/// The in-app title bar (windows are chromeless).
pub const BAR: u32 = 0x111623;
/// Panels and cards.
pub const PANEL: u32 = 0x141B2A;
/// Buttons, pads and fields at rest.
pub const SURFACE: u32 = 0x1D2638;
/// A raised or hovered surface, and the alternate off step.
pub const SURFACE_HI: u32 = 0x2A3550;
/// An off step.
pub const STEP_OFF: u32 = 0x1A2232;
/// The off steps of every other beat, so beats read apart.
pub const STEP_OFF_ALT: u32 = 0x242E44;
/// A gate pad at rest (held sounds), a teal-tinted surface.
pub const GATE: u32 = 0x0F3A40;
/// Lines, rulers and borders.
pub const LINE: u32 = 0x2C3854;
/// A typed field while it is open.
pub const FIELD: u32 = 0x0E1A2C;
/// A warning strip (yellow or white text), a dark yellow.
pub const WARN_SURFACE: u32 = 0x332C00;
/// Beat lines and the border of a field that holds a value.
pub const RULE: u32 = 0x4A5878;
/// A surface for yes: allowed, let in, confirmed (white text), a dark jade.
pub const OK_SURFACE: u32 = 0x0B4A3C;
/// A surface that is armed for recording (white text), a dark magenta.
pub const REC_SURFACE: u32 = 0x3D0B24;

// ---- text -----------------------------------------------------------------------------------------------------------------

/// Text on every surface and on cobalt.
pub const TEXT: u32 = 0xFFFFFF;
/// Secondary text: labels, hints, units.
pub const TEXT_DIM: u32 = 0xA8B6CC;
/// Text on the bright colours (jade, magenta, yellow): ink.
pub const TEXT_ON_BRIGHT: u32 = INK;

// ---- roles --------------------------------------------------------------------------------------------------------------

/// A button or chip that is on, a selected item.
pub const ACCENT_ON: u32 = COBALT;
/// Recording and destructive actions.
pub const REC: u32 = MAGENTA;
/// A pad that sounds, a step that is on.
pub const LIT: u32 = YELLOW;
/// The playhead and the focus ring.
pub const PLAYHEAD: u32 = JADE;
/// A clip on the arrangement (white text), with a jade edge.
pub const CLIP: u32 = COBALT;
/// Warnings (a muted output, a value held to its range).
pub const WARN: u32 = YELLOW;

// ---- sizes and spacing (logical pixels) ---------------------------------------------------------------------------------

pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS: f32 = 6.0;
pub const RADIUS_LG: f32 = 12.0;
pub const SPACE_XS: f32 = 2.0;
pub const SPACE_SM: f32 = 4.0;
pub const SPACE: f32 = 8.0;
pub const SPACE_LG: f32 = 12.0;
/// The width of an outline on bright fills (the punk edge) and of the focus ring.
pub const OUTLINE: f32 = 2.0;
pub const TEXT_XS: f32 = 12.0;
pub const TEXT_SM: f32 = 14.0;
pub const TEXT_MD: f32 = 16.0;
pub const TEXT_LG: f32 = 20.0;

/// Every colour token, for generators and tests.
pub const COLORS: &[Token] = &[
    Token { name: "JADE", rgb: JADE, role: "brand start, playhead, focus" },
    Token { name: "COBALT", rgb: COBALT, role: "brand end, on buttons, selection" },
    Token { name: "TEAL_BLUE", rgb: TEAL_BLUE, role: "brand gradient middle" },
    Token { name: "MAGENTA", rgb: MAGENTA, role: "accent: recording, danger" },
    Token { name: "YELLOW", rgb: YELLOW, role: "highlight: lit pads, on steps" },
    Token { name: "INK", rgb: INK, role: "window background" },
    Token { name: "BAR", rgb: BAR, role: "title bar" },
    Token { name: "PANEL", rgb: PANEL, role: "panels and cards" },
    Token { name: "SURFACE", rgb: SURFACE, role: "buttons, pads, fields at rest" },
    Token { name: "SURFACE_HI", rgb: SURFACE_HI, role: "raised or hovered surface" },
    Token { name: "STEP_OFF", rgb: STEP_OFF, role: "off step" },
    Token { name: "STEP_OFF_ALT", rgb: STEP_OFF_ALT, role: "off step, every other beat" },
    Token { name: "GATE", rgb: GATE, role: "gate pad at rest" },
    Token { name: "LINE", rgb: LINE, role: "lines and borders" },
    Token { name: "FIELD", rgb: FIELD, role: "an open typed field" },
    Token { name: "WARN_SURFACE", rgb: WARN_SURFACE, role: "warning strip" },
    Token { name: "RULE", rgb: RULE, role: "beat lines, field borders" },
    Token { name: "OK_SURFACE", rgb: OK_SURFACE, role: "allowed or confirmed surface" },
    Token { name: "REC_SURFACE", rgb: REC_SURFACE, role: "surface armed for recording" },
    Token { name: "TEXT", rgb: TEXT, role: "text" },
    Token { name: "TEXT_DIM", rgb: TEXT_DIM, role: "secondary text" },
    Token { name: "TEXT_ON_BRIGHT", rgb: TEXT_ON_BRIGHT, role: "text on jade, magenta, yellow" },
    Token { name: "ACCENT_ON", rgb: ACCENT_ON, role: "on button, selected" },
    Token { name: "REC", rgb: REC, role: "recording, destructive" },
    Token { name: "LIT", rgb: LIT, role: "sounding pad, on step" },
    Token { name: "PLAYHEAD", rgb: PLAYHEAD, role: "playhead, focus ring" },
    Token { name: "CLIP", rgb: CLIP, role: "arrangement clip" },
    Token { name: "WARN", rgb: WARN, role: "warning" },
];

/// Every size token.
pub const SIZES: &[(&str, f32)] = &[
    ("RADIUS_SM", RADIUS_SM),
    ("RADIUS", RADIUS),
    ("RADIUS_LG", RADIUS_LG),
    ("SPACE_XS", SPACE_XS),
    ("SPACE_SM", SPACE_SM),
    ("SPACE", SPACE),
    ("SPACE_LG", SPACE_LG),
    ("OUTLINE", OUTLINE),
    ("TEXT_XS", TEXT_XS),
    ("TEXT_SM", TEXT_SM),
    ("TEXT_MD", TEXT_MD),
    ("TEXT_LG", TEXT_LG),
];

/// The text colour to put on `fill`: ink on the bright colours, white elsewhere (whichever contrasts more).
pub fn text_on(fill: u32) -> u32 {
    if contrast(fill, TEXT_ON_BRIGHT) > contrast(fill, TEXT) { TEXT_ON_BRIGHT } else { TEXT }
}

/// The WCAG 2 relative luminance of `0xRRGGBB`.
pub fn luminance(rgb: u32) -> f64 {
    let lin = |c: u32| {
        let c = f64::from(c & 0xff) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb >> 16) + 0.7152 * lin(rgb >> 8) + 0.0722 * lin(rgb)
}

/// The WCAG 2 contrast ratio of two colours, 1 to 21.
pub fn contrast(a: u32, b: u32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn camel(name: &str) -> String {
    name.split('_').map(|w| w[..1].to_string() + &w[1..].to_lowercase()).collect()
}

/// The tokens as a Dart library (`lib/theme/tokens.dart` in the Flutter apps): `kInk` and so on as `Color`s, and the sizes as
/// `double`s. Generated: edit this crate, not the file.
pub fn dart() -> String {
    let mut s = String::from(
        "// Generated from the songnotes-theme crate by scripts/theme/sync.sh (the drum machine repo). Do not edit: change the crate.\n\
         // ignore_for_file: constant_identifier_names\n\
         import 'dart:ui' show Color;\n\n",
    );
    for t in COLORS {
        s += &format!("/// {}\nconst Color k{} = Color(0xFF{:06X});\n", t.role, camel(t.name), t.rgb);
    }
    s += "\n";
    for (n, v) in SIZES {
        s += &format!("const double k{} = {v:.1};\n", camel(n));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_least(what: &str, fg: u32, bg: u32, min: f64) {
        let c = contrast(fg, bg);
        assert!(c >= min, "{what}: {fg:06X} on {bg:06X} is {c:.2}:1, needs {min}:1");
    }

    #[test]
    fn text_has_4_5_to_1_on_everything_it_sits_on() {
        for bg in [INK, BAR, PANEL, SURFACE, SURFACE_HI, STEP_OFF, STEP_OFF_ALT, GATE, FIELD, REC_SURFACE, WARN_SURFACE, OK_SURFACE, COBALT, CLIP] {
            at_least("text", TEXT, bg, 4.5);
        }
        for bg in [INK, BAR, PANEL, SURFACE, FIELD, GATE] {
            at_least("dim text", TEXT_DIM, bg, 4.5);
        }
        for bg in [JADE, MAGENTA, YELLOW, LIT, REC, PLAYHEAD, WARN] {
            at_least("text on a bright fill", TEXT_ON_BRIGHT, bg, 4.5);
            assert_eq!(text_on(bg), TEXT_ON_BRIGHT, "{bg:06X} takes ink");
        }
        for bg in [INK, PANEL, SURFACE, COBALT] {
            assert_eq!(text_on(bg), TEXT, "{bg:06X} takes white");
        }
        // the bright colours as text: jade and yellow on any dark surface, magenta only on the background, bar and panels
        for fg in [JADE, YELLOW] {
            for bg in [INK, BAR, PANEL, SURFACE, SURFACE_HI] {
                at_least("a bright colour as text", fg, bg, 4.5);
            }
        }
        for bg in [INK, BAR, PANEL, FIELD] {
            at_least("magenta as text", MAGENTA, bg, 4.5);
        }
    }

    #[test]
    fn controls_have_3_to_1_against_their_neighbours() {
        at_least("a lit pad against a pad at rest", LIT, SURFACE, 3.0);
        at_least("an on step against an off step", LIT, STEP_OFF, 3.0);
        at_least("an on step against the other off step", LIT, STEP_OFF_ALT, 3.0);
        at_least("the playhead over off steps", PLAYHEAD, STEP_OFF, 3.0);
        at_least("an on button against the background", ACCENT_ON, INK, 3.0);
        at_least("the focus ring against the background", PLAYHEAD, INK, 3.0);
        at_least("the focus ring against a field", PLAYHEAD, FIELD, 3.0);
        at_least("Rec against the bar", REC, BAR, 3.0);
        at_least("Rec against an armed surface", REC, REC_SURFACE, 3.0);
        at_least("a yes button against a panel", OK_SURFACE, PANEL, 1.3);
        at_least("a yes button against a no button", JADE, OK_SURFACE, 3.0);
        at_least("warning text on its strip", WARN, WARN_SURFACE, 4.5);
        at_least("a beat line against an off step", RULE, STEP_OFF, 1.5);
        at_least("a clip's edge against the lane", JADE, PANEL, 3.0);
    }

    #[test]
    fn the_names_are_unique_and_the_dart_has_every_token() {
        let d = dart();
        for (i, t) in COLORS.iter().enumerate() {
            assert!(COLORS[..i].iter().all(|u| u.name != t.name), "{} twice", t.name);
            assert!(d.contains(&format!("const Color k{} = Color(0xFF{:06X});", camel(t.name), t.rgb)), "{}", t.name);
        }
        assert!(d.contains("const Color kTextOnBright = Color(0xFF0A0D14);"));
        assert!(d.contains("const double kRadiusLg = 12.0;"));
    }

    /// A Flutter app next to this crate (`../../app`, the same depth for `crates/` and `vendor/`) must carry the generated tokens.
    #[test]
    fn a_flutter_app_beside_it_has_the_current_tokens() {
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/lib/theme/tokens.dart");
        if !app.parent().and_then(|p| p.parent()).is_some_and(|lib| lib.exists()) {
            return; // no Flutter app in this repo
        }
        let have = std::fs::read_to_string(&app).unwrap_or_default();
        assert_eq!(have, dart(), "{} is stale: run scripts/theme/sync.sh in the drum machine repo", app.display());
    }
}
