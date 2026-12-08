use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn get(app: &AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("AUTOSTART: 读取失败 - {}", e))
}

pub fn set(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if enabled {
        auto.enable()
            .map_err(|e| format!("AUTOSTART: 注册失败 - {}（可能被安全软件拦截或路径含特殊字符）", e))?;
        log::info!("已注册开机自启");
    } else {
        auto.disable()
            .map_err(|e| format!("AUTOSTART: 移除失败 - {}", e))?;
        log::info!("已移除开机自启");
    }
    Ok(())
}

/// 绿色版路径变化后修正自启注册
pub fn repair_if_needed(app: &AppHandle, wanted: bool) {
    if !wanted {
        return;
    }
    match get(app) {
        Ok(true) => {
            // 重新 enable 会覆盖注册表路径
            if let Err(e) = set(app, true) {
                log::warn!("自启路径修正失败: {}", e);
            } else {
                log::info!("已核对并修正开机自启路径");
            }
        }
        Ok(false) => {
            if let Err(e) = set(app, true) {
                log::warn!("自启重新注册失败: {}", e);
            }
        }
        Err(e) => log::warn!("读取自启状态失败: {}", e),
    }
}
