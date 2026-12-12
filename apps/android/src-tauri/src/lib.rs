// Minimal bootstrap adapted from Exameow src-tauri/src/lib.rs (17246a5).
// All upstream invoke handlers, plugins, MCP, CLI and OTA hooks remain excluded.
mod auth;
#[cfg(any(target_os = "android", target_os = "ios"))]
use tauri::Manager;
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(auth::AuthState::new())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("credentials")
                .setup(|_app, _api| {
                    #[cfg(target_os = "android")]
                    {
                        let handle = _api.register_android_plugin(
                            "com.brushquestions.authpreview",
                            "CredentialStorePlugin",
                        )?;
                        _app.manage(auth::NativeCredentials(handle));
                    }
                    #[cfg(target_os = "ios")]
                    {
                        let handle = tauri_plugin_brush_ios::register(_api)?;
                        _app.manage(auth::NativeCredentials(handle));
                    }
                    Ok(())
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            auth::auth_register,
            auth::auth_login,
            auth::auth_restore,
            auth::library_list,
            auth::document_request,
            auth::import_jobs,
            auth::import_pick,
            auth::import_upload,
            auth::import_cancel,
            auth::import_retry,
            auth::import_hide,
            auth::auth_logout,
            auth::auth_exit
        ])
        .run(tauri::generate_context!())
        .expect("could not start Brush Android");
}
