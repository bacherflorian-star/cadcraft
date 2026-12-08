//! Bacher CAD: the user's own interface — menus and Tool Sets tabs with their own icons — read
//! from `<Bacher CAD folder>/OBERFLAECHE/oberflaeche.json`, icons relative to that folder.
//!
//! The folder is found as [`cadcraft_engine::lisp::bachercad_dir`] finds it. Without the file
//! nothing changes: CADCraft's own interface stays as it is, and the command line says why.
//!
//! Every entry runs a LISP expression (`lisp`), as an AutoCAD menu macro did: a running command
//! is cancelled first (`^C^C`), then the expression is evaluated at the command line.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde::Deserialize;

use crate::CadApp;
use crate::icons::Icon;
use crate::menus::Entry;
use crate::theme::Tokens;

mod toolbars;
pub use toolbars::{columns as toolbar_columns, has_toolbars, rows as toolbar_rows};

/// The id prefix of menu items that run a Bacher CAD entry (`bachercad.<n>`).
const ID: &str = "bachercad.";
/// Tool button size, in points.
const BUTTON: f32 = 34.0;

/// The interface file.
#[derive(Deserialize, Default)]
struct Interface {
    #[serde(default)]
    menus: Vec<Entry2>,
    #[serde(default)]
    toolsets: Vec<Tab>,
    #[serde(default)]
    toolbars: Vec<Toolbar>,
}

/// A docked toolbar: its side (`dock`: top, bottom, left, right), its row from the window edge
/// inwards and its place along the row.
#[derive(Deserialize)]
struct Toolbar {
    #[serde(default)]
    name: String,
    #[serde(default)]
    dock: String,
    #[serde(default)]
    row: u32,
    #[serde(default)]
    col: u32,
    #[serde(default)]
    items: Vec<Entry2>,
}

/// A menu entry or tool: a command (`lisp`, or `cmd` typed as at the command line), a submenu or
/// flyout (`items`), a separator (`sep`) or, in a toolbar, a drop-down list (`control`).
#[derive(Deserialize, Default, Clone)]
struct Entry2 {
    #[serde(default)]
    label: String,
    #[serde(default)]
    lisp: String,
    #[serde(default)]
    tip: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    items: Vec<Entry2>,
    #[serde(default)]
    cmd: String,
    /// Leave a running command alone (object snaps, transparent commands).
    #[serde(default)]
    keep: bool,
    /// The command whose CADCraft icon stands for the tool when it has no icon of its own.
    #[serde(default)]
    symbol: String,
    /// Short text shown when there is no icon at all.
    #[serde(default)]
    short: String,
    #[serde(default)]
    control: String,
    #[serde(default)]
    sep: bool,
}

/// A Tool Sets tab and its groups.
#[derive(Deserialize)]
struct Tab {
    tab: String,
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    #[serde(default)]
    tools: Vec<Entry2>,
}

struct Loaded {
    dir: PathBuf,
    ui: Interface,
    /// The menu commands, in menu order: `bachercad.<n>` runs `commands[n]`.
    commands: Vec<String>,
}

/// The Bacher CAD folder, when one is found (the engine's search, so menus and LISP agree).
pub fn dir() -> Option<PathBuf> {
    cadcraft_engine::lisp::bachercad_dir()
}

fn collect(items: &[Entry2], out: &mut Vec<String>) {
    for e in items {
        if !e.lisp.is_empty() {
            out.push(e.lisp.clone());
        }
        collect(&e.items, out);
    }
}

fn loaded() -> Option<&'static Loaded> {
    static LOADED: OnceLock<Option<Loaded>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            let dir = dir()?;
            let text = std::fs::read_to_string(dir.join("OBERFLAECHE").join("oberflaeche.json")).ok()?;
            let ui: Interface = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
                Ok(ui) => ui,
                Err(e) => {
                    log::warn!("Bacher CAD: oberflaeche.json: {e}");
                    return None;
                }
            };
            let mut commands = Vec::new();
            for m in &ui.menus {
                collect(&m.items, &mut commands);
            }
            Some(Loaded { dir, ui, commands })
        })
        .as_ref()
}

fn entries(items: &[Entry2], n: &mut usize) -> Vec<Entry> {
    let mut out = Vec::new();
    for e in items {
        if !e.lisp.is_empty() {
            out.push(Entry::Item { label: e.label.clone(), id: format!("{ID}{n}"), shortcut: None, enabled: true });
            *n += 1;
        }
        let children = entries(&e.items, n);
        if !children.is_empty() {
            out.push(Entry::Sub { label: e.label.clone(), children });
        }
    }
    out
}

/// The Bacher CAD menus for the menu bar (none without the interface file).
pub fn menus() -> Vec<(String, Vec<Entry>)> {
    let Some(l) = loaded() else { return Vec::new() };
    let mut n = 0;
    l.ui.menus.iter().map(|m| (m.label.clone(), entries(&m.items, &mut n))).collect()
}

/// The LISP a Bacher CAD menu item runs.
pub fn lisp_for_id(id: &str) -> Option<&'static str> {
    let n: usize = id.strip_prefix(ID)?.parse().ok()?;
    loaded()?.commands.get(n).map(String::as_str)
}

/// The folder the interface file was read from.
fn dir_of_loaded() -> Option<&'static Path> {
    loaded().map(|l| l.dir.as_path())
}

/// Run a Bacher CAD entry: cancel what runs, then evaluate its LISP at the command line.
pub fn run(app: &mut CadApp, lisp: &str) {
    crate::cmdline::escape(app);
    app.cmd.buffer.clear();
    let _ = app.cmdline(&format!("(progn {lisp})"));
}

/// The version of the layout [`set_up_layout`] sets up; raise it to set it up once more.
const LAYOUT: u32 = 1;

/// Set up Bacher CAD's own layout once, when its interface file has toolbars: they replace the
/// Tool Bar and Tool Sets, Properties and Layers dock on the left, and the drawing area is black.
/// Everything stays changeable afterwards (Tool Bar, Tool Sets, Options).
pub fn set_up_layout(app: &mut CadApp) {
    if app.ui.bachercad_layout >= LAYOUT || !has_toolbars() {
        return;
    }
    app.ui.bachercad_layout = LAYOUT;
    app.ui.docking = crate::docking::bachercad_workspace();
    app.ui.show_toolsets = false;
    app.ui.show_palettes = true;
    app.ui.show_toolbar = false;
    if let Err(e) = app.run("options", serde_json::json!({ "modelBackground": "#000000" })) {
        log::warn!("Bacher CAD: black drawing area: {e}");
    }
}

/// The Bacher CAD Tool Sets tabs.
pub fn tabs() -> Vec<&'static str> {
    loaded().map(|l| l.ui.toolsets.iter().map(|t| t.tab.as_str()).collect()).unwrap_or_default()
}

/// Whether `name` is a Bacher CAD Tool Sets tab.
pub fn is_tab(name: &str) -> bool {
    tabs().contains(&name)
}

thread_local! {
    static TEXTURES: RefCell<HashMap<String, Option<egui::TextureHandle>>> = RefCell::new(HashMap::new());
}

fn texture(ctx: &egui::Context, dir: &Path, icon: &str) -> Option<egui::TextureId> {
    if icon.is_empty() {
        return None;
    }
    TEXTURES.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache
            .entry(icon.to_string())
            .or_insert_with(|| {
                let img = image::open(dir.join(icon)).ok()?.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                Some(ctx.load_texture(format!("bachercad/{icon}"), image, egui::TextureOptions::LINEAR))
            })
            .as_ref()
            .map(|h| h.id())
    })
}

/// One tool button: the icon on a light tile (the icons were drawn for a light background), or the
/// first letters of its label when it has none.
fn button(ui: &mut egui::Ui, dir: &Path, tool: &Entry2) -> egui::Response {
    let t = Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    let tile = if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(236, 233, 216) };
    ui.painter().rect_filled(rect.shrink(1.0), 3.0, tile);
    match texture(ui.ctx(), dir, &tool.icon) {
        Some(id) => {
            ui.painter().image(id, rect.shrink(5.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            let short: String = tool.label.chars().take(3).collect();
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, short, egui::FontId::proportional(10.0), Color32::from_gray(30));
        }
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    let help = if tool.tip.is_empty() || tool.tip == tool.label { tool.label.clone() } else { format!("{}\n{}", tool.label, tool.tip) };
    resp.on_hover_text(help)
}

/// The body of the Bacher CAD Tool Sets tab `tab`: its groups, each collapsible, with their tool
/// buttons. Returns the LISP of the tool clicked.
pub fn toolset_body(ui: &mut egui::Ui, tab: &str, collapsed: &mut Vec<String>) -> Option<&'static str> {
    let l = loaded()?;
    let tab = l.ui.toolsets.iter().find(|r| r.tab == tab)?;
    let t = Tokens::get();
    let mut clicked = None;
    egui::ScrollArea::vertical().id_salt("bachercad_toolsets").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for group in &tab.groups {
            let key = format!("bachercad:{}:{}", tab.tab, group.name);
            let closed = collapsed.contains(&key);
            let (hr, hresp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
            let chevron = Rect::from_center_size(pos2(hr.left() + 11.0, hr.center().y), vec2(11.0, 11.0));
            crate::icons::paint(ui.painter(), chevron, if closed { Icon::ChevronRight } else { Icon::ChevronDown }, false);
            ui.painter().text(
                pos2(hr.left() + 22.0, hr.center().y),
                egui::Align2::LEFT_CENTER,
                &group.name,
                egui::FontId::proportional(12.5),
                t.text,
            );
            if hresp.clicked() {
                if closed {
                    collapsed.retain(|k| k != &key);
                } else {
                    collapsed.push(key);
                }
            }
            if !closed {
                ui.add_space(4.0);
                let per_row = (((ui.available_width() - 12.0) / (BUTTON + 2.0)).floor() as usize).max(1);
                for row in group.tools.chunks(per_row) {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                        for tool in row {
                            if button(ui, &l.dir, tool).clicked() {
                                clicked = Some(tool.lisp.as_str());
                            }
                        }
                    });
                    ui.add_space(2.0);
                }
                ui.add_space(4.0);
            }
            let (sr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().hline(sr.x_range().shrink(6.0), sr.center().y, Stroke::new(1.0, t.border));
        }
    });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_follow_menu_order() {
        let ui: Interface = serde_json::from_str(
            r#"{"menus":[{"label":"Tiefbau","items":[{"label":"Lageplan","items":[{"label":"Mauer","lisp":"(C:MAUER)"},{"sep":true}]},{"label":"Massstab","lisp":"(C:PT_MSTB)"}]}]}"#,
        )
        .unwrap_or_default();
        let mut commands = Vec::new();
        collect(&ui.menus[0].items, &mut commands);
        assert_eq!(commands, ["(C:MAUER)", "(C:PT_MSTB)"]);
        let mut n = 0;
        let e = entries(&ui.menus[0].items, &mut n);
        assert_eq!(n, 2);
        assert!(matches!(&e[0], Entry::Sub { label, children } if label == "Lageplan" && children.len() == 1));
        assert!(matches!(&e[1], Entry::Item { id, .. } if id == "bachercad.1"));
    }
}
