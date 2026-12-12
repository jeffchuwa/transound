//! The few strings the Rust side shows itself (menu bar, notifications).
use crate::settings::Settings;

/// "en" or "zh-Hans", resolving "system" from the macOS preferred languages.
pub fn resolve_ui_lang(settings: &Settings) -> &'static str {
    match settings.ui_language.as_str() {
        "en" => "en",
        "zh-Hans" => "zh-Hans",
        _ => system_lang(),
    }
}

pub fn system_lang() -> &'static str {
    let first = sys_locale::get_locales().next().unwrap_or_default().to_lowercase();
    if first.starts_with("zh") { "zh-Hans" } else { "en" }
}

pub fn t(lang: &str, key: &str) -> &'static str {
    let zh = lang == "zh-Hans";
    match key {
        "about" => if zh { "关于 Transound" } else { "About Transound" },
        "check_updates" => if zh { "检查更新…" } else { "Check for Updates…" },
        "settings" => if zh { "设置…" } else { "Settings…" },
        "services" => if zh { "服务" } else { "Services" },
        "hide" => if zh { "隐藏 Transound" } else { "Hide Transound" },
        "hide_others" => if zh { "隐藏其他" } else { "Hide Others" },
        "show_all" => if zh { "全部显示" } else { "Show All" },
        "quit" => if zh { "退出 Transound" } else { "Quit Transound" },
        "file" => if zh { "文件" } else { "File" },
        "open" => if zh { "打开录音…" } else { "Open Recording…" },
        "close_window" => if zh { "关闭窗口" } else { "Close Window" },
        "edit" => if zh { "编辑" } else { "Edit" },
        "undo" => if zh { "撤销" } else { "Undo" },
        "redo" => if zh { "重做" } else { "Redo" },
        "cut" => if zh { "剪切" } else { "Cut" },
        "copy" => if zh { "拷贝" } else { "Copy" },
        "paste" => if zh { "粘贴" } else { "Paste" },
        "select_all" => if zh { "全选" } else { "Select All" },
        "view" => if zh { "显示" } else { "View" },
        "fullscreen" => if zh { "进入全屏幕" } else { "Enter Full Screen" },
        "window" => if zh { "窗口" } else { "Window" },
        "minimize" => if zh { "最小化" } else { "Minimize" },
        "zoom" => if zh { "缩放" } else { "Zoom" },
        "help" => if zh { "帮助" } else { "Help" },
        "website" => if zh { "Transound 主页" } else { "Transound Website" },
        "done_title" => if zh { "处理完成" } else { "Ready" },
        "failed_title" => if zh { "处理失败" } else { "Something went wrong" },
        _ => "",
    }
}
