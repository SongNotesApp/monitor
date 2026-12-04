//! Prints the tokens as Dart (`cargo run -p songnotes-theme --example dart > app/lib/theme/tokens.dart`).
fn main() {
    print!("{}", songnotes_theme::dart());
}
