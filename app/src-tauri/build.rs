fn main() {
    // Without the `gui` feature the crate is only its testable logic, and
    // there is nothing for Tauri to generate.
    #[cfg(feature = "gui")]
    tauri_build::build();
}
