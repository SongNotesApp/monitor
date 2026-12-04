//! Prints the contrast table the tests check (`cargo run -p songnotes-theme --example contrast`).
use songnotes_theme::*;
fn main() {
    let fills = [INK, BAR, PANEL, SURFACE, SURFACE_HI, STEP_OFF, GATE, FIELD, COBALT, JADE, MAGENTA, YELLOW];
    let name = |c: u32| COLORS.iter().find(|t| t.rgb == c).map_or("?", |t| t.name);
    println!("{:<12} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7}", "on", "TEXT", "DIM", "INK", "JADE", "MAGENTA", "YELLOW");
    for f in fills {
        println!(
            "{:<12} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2}",
            name(f),
            contrast(TEXT, f),
            contrast(TEXT_DIM, f),
            contrast(INK, f),
            contrast(JADE, f),
            contrast(MAGENTA, f),
            contrast(YELLOW, f)
        );
    }
}
