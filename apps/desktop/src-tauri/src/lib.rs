use philon_radar_core::{app_info, AppInfo};

mod commands {
    use super::*;

    /// Restricted command returning application identity and version from the shared Rust core.
    #[tauri::command]
    pub fn get_app_info() -> AppInfo {
        app_info()
    }
}

pub use commands::get_app_info;

/// Builds and runs the Tauri 2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running Dependency Radar desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_app_info_command_matches_core() {
        let info = get_app_info();
        assert_eq!(info, app_info());
        assert_eq!(info.brand.display_name, "Dependency Radar");
        assert_eq!(info.brand.namespace, "philon-radar");
    }
}
