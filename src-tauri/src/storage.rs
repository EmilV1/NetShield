use crate::models::AppData;
use std::fs;
use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("NetShield");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn runtime_dir() -> PathBuf {
    let dir = app_data_dir().join("runtime");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn state_file_path() -> PathBuf {
    app_data_dir().join("state.json")
}

pub fn load_app_data() -> AppData {
    let path = state_file_path();
    if !path.exists() {
        return AppData::default();
    }
    match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<AppData>(&content).unwrap_or_default(),
        Err(_) => AppData::default(),
    }
}

pub fn save_app_data(data: &AppData) -> Result<(), String> {
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку данных: {e}"))?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Ошибка сериализации настроек: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Не удалось сохранить state.json: {e}"))
}

/// Finds the bundled `resources` directory next to the executable, or in the
/// source tree during development.
pub fn find_resources_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("resources");
            if candidate.exists() {
                return candidate;
            }
            // Tauri bundle layout fallback
            let up_candidate = dir.join("_up_").join("resources");
            if up_candidate.exists() {
                return up_candidate;
            }
        }
    }

    let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources");
    if manifest_candidate.exists() {
        return manifest_candidate;
    }

    PathBuf::from("resources")
}

pub fn vpn_resources_dir() -> PathBuf {
    find_resources_dir().join("vpn")
}

pub fn zapret_resources_dir() -> PathBuf {
    find_resources_dir().join("zapret")
}

pub fn tg_resources_dir() -> PathBuf {
    find_resources_dir().join("tg")
}
