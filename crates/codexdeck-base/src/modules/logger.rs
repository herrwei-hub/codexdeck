//! Minimal structured logging shared by core storage helpers.

pub fn log_info(message: &str) {
    println!("[CodexDeck][INFO] {message}");
}

pub fn log_warn(message: &str) {
    eprintln!("[CodexDeck][WARN] {message}");
}

pub fn log_error(message: &str) {
    eprintln!("[CodexDeck][ERROR] {message}");
}
