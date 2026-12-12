//! The macOS menu bar, localized and rebuilt when the interface language changes.
use crate::i18n::t;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Wry};

pub fn build(app: &AppHandle, lang: &str) -> tauri::Result<Menu<Wry>> {
    let tr = |k: &str| t(lang, k);
    let app_menu = SubmenuBuilder::new(app, "Transound")
        .item(&MenuItemBuilder::with_id("about", tr("about")).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("check_updates", tr("check_updates")).build(app)?)
        .item(&MenuItemBuilder::with_id("settings", tr("settings")).accelerator("CmdOrCtrl+,").build(app)?)
        .separator()
        .item(&PredefinedMenuItem::services(app, Some(tr("services")))?)
        .separator()
        .item(&PredefinedMenuItem::hide(app, Some(tr("hide")))?)
        .item(&PredefinedMenuItem::hide_others(app, Some(tr("hide_others")))?)
        .item(&PredefinedMenuItem::show_all(app, Some(tr("show_all")))?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, Some(tr("quit")))?)
        .build()?;
    let file = SubmenuBuilder::new(app, tr("file"))
        .item(&MenuItemBuilder::with_id("open", tr("open")).accelerator("CmdOrCtrl+O").build(app)?)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, Some(tr("close_window")))?)
        .build()?;
    let edit = SubmenuBuilder::new(app, tr("edit"))
        .item(&PredefinedMenuItem::undo(app, Some(tr("undo")))?)
        .item(&PredefinedMenuItem::redo(app, Some(tr("redo")))?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, Some(tr("cut")))?)
        .item(&PredefinedMenuItem::copy(app, Some(tr("copy")))?)
        .item(&PredefinedMenuItem::paste(app, Some(tr("paste")))?)
        .item(&PredefinedMenuItem::select_all(app, Some(tr("select_all")))?)
        .build()?;
    let view = SubmenuBuilder::new(app, tr("view"))
        .item(&PredefinedMenuItem::fullscreen(app, Some(tr("fullscreen")))?)
        .build()?;
    let window = SubmenuBuilder::new(app, tr("window"))
        .item(&PredefinedMenuItem::minimize(app, Some(tr("minimize")))?)
        .item(&PredefinedMenuItem::maximize(app, Some(tr("zoom")))?)
        .build()?;
    let help = SubmenuBuilder::new(app, tr("help"))
        .item(&MenuItemBuilder::with_id("website", tr("website")).build(app)?)
        .build()?;
    MenuBuilder::new(app).items(&[&app_menu, &file, &edit, &view, &window, &help]).build()
}
