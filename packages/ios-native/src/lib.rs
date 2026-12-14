#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_brush_ios);

#[cfg(target_os = "ios")]
pub fn register(
    api: tauri::plugin::PluginApi<tauri::Wry, ()>,
) -> Result<tauri::plugin::PluginHandle<tauri::Wry>, tauri::plugin::mobile::PluginInvokeError> {
    api.register_ios_plugin(init_plugin_brush_ios)
}
