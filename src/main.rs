fn main() {
    if let Err(error) = focus::cli::run() {
        eprintln!("focus: {error}");
        std::process::exit(1);
    }
}
