// Minimal bootstrap adapted from Exameow src-tauri/src/lib.rs (17246a5).
// All upstream invoke handlers, plugins, MCP, CLI and OTA hooks are excluded.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("could not start Brush Android");
}
