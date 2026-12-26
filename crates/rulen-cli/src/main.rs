fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("rulen {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    println!("rulen {} — sub-1MB pure-Rust architecture & flowchart engine", env!("CARGO_PKG_VERSION"));
    println!("themes: {}", rulen_theme::Theme::all_names().join(", "));
    println!("icons: {} built-in", rulen_theme::icons::all_icon_names().len());
}
