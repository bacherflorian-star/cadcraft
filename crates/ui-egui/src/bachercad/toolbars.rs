//! Bacher CAD: the docked toolbars of the user's own workspace (`toolbars` in oberflaeche.json):
//! rows above and below the drawing, columns left and right of it, in the order the workspace had
//! them (`row` from the window edge inwards, `col` along the row).
//!
//! A button runs its LISP (`lisp`) or types its command (`cmd`) as the command line does; `keep`
//! leaves a running command alone (object snaps, transparent pan and zoom). Its picture is the
//! user's own icon (`icon`), else CADCraft's drawn icon for its command (`symbol`), else short text.
//! Drop-down lists (`control`) pick the current layer, styles, colour, linetype and lineweight;
//! the plot style list is shown greyed, as CADCraft has no plot style to pick yet.

use cadcraft_color::Color;
use cadcraft_doc::Lineweight;
use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use super::{Entry2, Toolbar, loaded, texture};
use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// Button size, in points.
const BTN: f32 = 24.0;
/// Space between buttons.
const GAP: f32 = 1.0;
/// A separator's length along the bar.
const SEP: f32 = 7.0;
/// The grip at the start of each toolbar.
const GRIP: f32 = 8.0;
/// Space after each toolbar.
const AFTER: f32 = 6.0;
/// A bar's thickness across.
const BAR: f32 = BTN + 4.0;

/// What a click asks for.
enum Action {
    Lisp(&'static str),
    Cmd(&'static str, bool),
    Run(&'static str, Value),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Bottom => "bottom",
            Side::Left => "left",
            Side::Right => "right",
        }
    }

    fn horizontal(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }
}

/// CADCraft's drawn icon for a toolbar command.
const SYMBOLS: &[(&str, Icon)] = &[
    ("qnew", Icon::New),
    ("open", Icon::Open),
    ("qsave", Icon::Save),
    ("plot", Icon::Plot),
    ("preview", Icon::Preview),
    ("publish", Icon::Publish),
    ("matchprop", Icon::MatchProp),
    ("bedit", Icon::BlockEdit),
    ("undo", Icon::Undo),
    ("redo", Icon::Redo),
    ("pan", Icon::Pan),
    ("zoom", Icon::ZoomIn),
    ("zoom.w", Icon::ZoomWindow),
    ("zoom.e", Icon::ZoomExtents),
    ("zoom.all", Icon::ZoomFit),
    ("zoom.p", Icon::ZoomOut),
    ("properties", Icon::Properties),
    ("help", Icon::Help),
    ("externalreferences", Icon::Attach),
    ("xattach", Icon::Attach),
    ("imageattach", Icon::Attach),
    ("pdfattach", Icon::Attach),
    ("dwfattach", Icon::Attach),
    ("dgnattach", Icon::Attach),
    ("transparency", Icon::Transparency),
    ("style", Icon::TextStyle),
    ("dimstyle", Icon::DimStyle),
    ("-dimstyle", Icon::DimStyle),
    ("tablestyle", Icon::Table),
    ("mleaderstyle", Icon::MLeader),
    ("draworder", Icon::MoveTop),
    ("draworder.front", Icon::MoveTop),
    ("draworder.back", Icon::MoveBottom),
    ("draworder.above", Icon::MoveUp),
    ("draworder.under", Icon::MoveDown),
    ("texttofront", Icon::MoveTop),
    ("hatchtoback", Icon::MoveBottom),
    ("layer", Icon::LayerProps),
    ("laymcur", Icon::MakeCurrent),
    ("laycur", Icon::MakeCurrent),
    ("layerp", Icon::LayerPrev),
    ("layerstate", Icon::Layers),
    ("laywalk", Icon::Layers),
    ("laymch", Icon::LayerMatch),
    ("layiso", Icon::LayerIso),
    ("layuniso", Icon::LayerIso),
    ("layfrz", Icon::LayerFreeze),
    ("layoff", Icon::LayerOff),
    ("laylck", Icon::LayerLock),
    ("layulk", Icon::Unlock),
    ("copytolayer", Icon::Copy),
    ("hatchedit", Icon::Hatch),
    ("pedit", Icon::Polyline),
    ("splinedit", Icon::Spline),
    ("eattedit", Icon::AttDef),
    ("battman", Icon::AttDef),
    ("attsync", Icon::AttDef),
    ("dimlinear", Icon::DimLinear),
    ("dimaligned", Icon::DimAligned),
    ("dimarc", Icon::DimArc),
    ("dimordinate", Icon::DimOrdinate),
    ("dimradius", Icon::DimRadius),
    ("dimjogged", Icon::DimRadius),
    ("dimdiameter", Icon::DimDiameter),
    ("dimangular", Icon::DimAngular),
    ("qdim", Icon::QDim),
    ("dimbaseline", Icon::DimBaseline),
    ("dimcontinue", Icon::DimContinue),
    ("line", Icon::Line),
    ("xline", Icon::XLine),
    ("pline", Icon::Polyline),
    ("polygon", Icon::Polygon),
    ("rectang", Icon::Rectangle),
    ("arc", Icon::Arc),
    ("circle", Icon::Circle),
    ("circle.ttr", Icon::Circle),
    ("revcloud", Icon::RevCloud),
    ("spline", Icon::Spline),
    ("ellipse", Icon::Ellipse),
    ("ellipse.a", Icon::Ellipse),
    ("block", Icon::BlockCreate),
    ("insert", Icon::Insert),
    ("point", Icon::Point),
    ("hatch", Icon::Hatch),
    ("gradient", Icon::Gradient),
    ("region", Icon::Region),
    ("table", Icon::Table),
    ("mtext", Icon::MText),
    ("boundary", Icon::Boundary),
    ("hatchgenerateboundary", Icon::Boundary),
    ("erase", Icon::Erase),
    ("copy", Icon::Copy),
    ("mirror", Icon::Mirror),
    ("offset", Icon::Offset),
    ("move", Icon::Move),
    ("align", Icon::Move),
    ("rotate", Icon::Rotate),
    ("scale", Icon::Scale),
    ("stretch", Icon::Stretch),
    ("trim", Icon::Trim),
    ("extend", Icon::Extend),
    ("break", Icon::Break),
    ("join", Icon::Join),
    ("chamfer", Icon::Chamfer),
    ("fillet", Icon::Fillet),
    ("explode", Icon::Explode),
    ("measuregeom.distance", Icon::Distance),
    ("measuregeom.radius", Icon::Measure),
    ("measuregeom.angle", Icon::Measure),
    ("measuregeom.area", Icon::Area),
    ("measuregeom.volume", Icon::Measure),
    ("osnap", Icon::Osnap),
];

fn symbol(name: &str) -> Option<Icon> {
    SYMBOLS.iter().find(|(n, _)| *n == name).map(|(_, i)| *i)
}

/// Whether the interface file has toolbars.
pub fn has_toolbars() -> bool {
    loaded().is_some_and(|l| !l.ui.toolbars.is_empty())
}

/// The toolbars on `side`, one list per row (from the window edge inwards), each along its row.
fn lines(side: Side) -> Vec<Vec<&'static Toolbar>> {
    let Some(l) = loaded() else { return Vec::new() };
    let mut bars: Vec<&Toolbar> = l.ui.toolbars.iter().filter(|t| t.dock == side.name()).collect();
    bars.sort_by_key(|t| (t.row, t.col));
    let mut out: Vec<Vec<&Toolbar>> = Vec::new();
    for t in bars {
        match out.last_mut() {
            Some(line) if line.first().is_some_and(|f| f.row == t.row) => line.push(t),
            _ => out.push(vec![t]),
        }
    }
    out
}

/// How wide a drop-down list is.
fn control_width(kind: &str) -> f32 {
    match kind {
        "layer" => 170.0,
        "color" | "lineweight" | "tablestyle" | "mleaderstyle" | "plotstyle" => 100.0,
        _ => 115.0,
    }
}

/// A toolbar item's length along a bar (lists only lie in rows).
fn item_len(e: &Entry2, horizontal: bool) -> f32 {
    if e.sep {
        SEP
    } else if !e.control.is_empty() {
        if horizontal { control_width(&e.control) + 4.0 } else { 0.0 }
    } else {
        BTN + GAP
    }
}

/// How long `line` is when laid out in one piece.
fn line_len(line: &[&Toolbar], horizontal: bool) -> f32 {
    line.iter().map(|t| GRIP + AFTER + t.items.iter().map(|e| item_len(e, horizontal)).sum::<f32>()).sum()
}

/// The drawing's lists and current values the drop-down lists show.
struct Lists {
    layer: String,
    layers: Vec<String>,
    text_style: String,
    text_styles: Vec<String>,
    dim_style: String,
    dim_styles: Vec<String>,
    table_style: String,
    table_styles: Vec<String>,
    mleader_style: String,
    mleader_styles: Vec<String>,
    color: i64,
    linetype: String,
    linetypes: Vec<String>,
    lineweight: i64,
}

fn lists(app: &CadApp) -> Option<Lists> {
    let d = app.session.doc().ok()?;
    let h = &d.header;
    let mut layers: Vec<String> = d.layers.iter().map(|l| l.name.clone()).collect();
    layers.sort_by_key(|n| crate::layers::natural_lower(n));
    Some(Lists {
        layer: h.str("CLAYER", "0"),
        layers,
        text_style: h.str("TEXTSTYLE", "Standard"),
        text_styles: d.text_styles.iter().map(|s| s.name.clone()).collect(),
        dim_style: h.str("DIMSTYLE", "Standard"),
        dim_styles: d.dim_styles.iter().map(|s| s.name.clone()).collect(),
        table_style: h.str("CTABLESTYLE", "Standard"),
        table_styles: d.table_styles.iter().map(|s| s.name.clone()).collect(),
        mleader_style: h.str("CMLEADERSTYLE", "Standard"),
        mleader_styles: d.mleader_styles.iter().map(|s| s.name.clone()).collect(),
        color: h.i64("CECOLOR", 256),
        linetype: h.str("CELTYPE", "ByLayer"),
        linetypes: d.linetypes.iter().map(|l| l.name.clone()).filter(|n| !["ByLayer", "ByBlock"].contains(&n.as_str())).collect(),
        lineweight: h.i64("CELWEIGHT", -1),
    })
}

/// The toolbars above and below the drawing. Call before the side bars and the drawing.
pub fn rows(app: &mut CadApp, ui: &mut egui::Ui) {
    if !has_toolbars() {
        return;
    }
    let l = lists(app);
    let mut action = None;
    for side in [Side::Top, Side::Bottom] {
        for (i, line) in lines(side).iter().enumerate() {
            let pieces = (line_len(line, true) / ui.available_width().max(BTN)).ceil().max(1.0);
            let id = format!("bc_bar_{}_{i}", side.name());
            let panel = if side == Side::Top { egui::Panel::top(id) } else { egui::Panel::bottom(id) };
            panel.exact_size(pieces * BAR).resizable(false).frame(frame()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| draw_line(ui, line, side, l.as_ref(), &mut action));
            });
        }
    }
    if let Some(a) = action {
        perform(app, a);
    }
}

/// The toolbars left and right of the drawing. Call after [`rows`] and before the drawing.
pub fn columns(app: &mut CadApp, ui: &mut egui::Ui) {
    if !has_toolbars() {
        return;
    }
    let mut action = None;
    for side in [Side::Left, Side::Right] {
        for (i, line) in lines(side).iter().enumerate() {
            let pieces = (line_len(line, false) / ui.available_height().max(BTN)).ceil().max(1.0);
            let id = format!("bc_bar_{}_{i}", side.name());
            let panel = if side == Side::Left { egui::Panel::left(id) } else { egui::Panel::right(id) };
            panel.exact_size(pieces * BAR).resizable(false).frame(frame()).show(ui, |ui| {
                let layout = egui::Layout::top_down(egui::Align::Center).with_main_wrap(true);
                ui.with_layout(layout, |ui| draw_line(ui, line, side, None, &mut action));
            });
        }
    }
    if let Some(a) = action {
        perform(app, a);
    }
}

fn frame() -> egui::Frame {
    egui::Frame::NONE.fill(Tokens::get().chrome).inner_margin(egui::Margin::same(2))
}

fn perform(app: &mut CadApp, a: Action) {
    match a {
        Action::Lisp(lisp) => super::run(app, lisp),
        Action::Cmd(cmd, keep) => {
            if !keep {
                crate::cmdline::escape(app);
            }
            app.cmd.buffer.clear();
            let _ = app.cmdline(cmd);
        }
        Action::Run(id, params) => {
            if let Err(e) = app.run(id, params) {
                app.set_status(e);
            }
        }
    }
}

fn draw_line(ui: &mut egui::Ui, line: &[&'static Toolbar], side: Side, lists: Option<&Lists>, action: &mut Option<Action>) {
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    for bar in line {
        grip(ui, side, &bar.name);
        for e in &bar.items {
            if let Some(a) = item(ui, e, side, lists) {
                *action = Some(a);
            }
        }
        ui.add_space(AFTER);
    }
}

/// One toolbar item: a separator, a drop-down list (in rows only), a flyout or a button.
fn item(ui: &mut egui::Ui, e: &'static Entry2, side: Side, lists: Option<&Lists>) -> Option<Action> {
    if e.sep {
        separator(ui, side);
        return None;
    }
    if !e.control.is_empty() {
        return if side.horizontal() { lists.and_then(|l| control(ui, &e.control, l)) } else { None };
    }
    if !e.items.is_empty() {
        return flyout(ui, e);
    }
    if button(ui, e, false).clicked() { action(e) } else { None }
}

fn action(e: &'static Entry2) -> Option<Action> {
    if !e.lisp.is_empty() {
        Some(Action::Lisp(&e.lisp))
    } else if !e.cmd.is_empty() {
        Some(Action::Cmd(&e.cmd, e.keep))
    } else {
        None
    }
}

/// The grip that starts a toolbar; its tooltip names the toolbar.
fn grip(ui: &mut egui::Ui, side: Side, name: &str) {
    let t = Tokens::get();
    let size = if side.horizontal() { vec2(GRIP, BTN) } else { vec2(BTN, GRIP) };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let stroke = Stroke::new(1.0, t.border);
    if side.horizontal() {
        ui.painter().vline(rect.center().x - 1.5, rect.y_range().shrink(3.0), stroke);
        ui.painter().vline(rect.center().x + 1.5, rect.y_range().shrink(3.0), stroke);
    } else {
        ui.painter().hline(rect.x_range().shrink(3.0), rect.center().y - 1.5, stroke);
        ui.painter().hline(rect.x_range().shrink(3.0), rect.center().y + 1.5, stroke);
    }
    resp.on_hover_text(name);
}

fn separator(ui: &mut egui::Ui, side: Side) {
    let t = Tokens::get();
    let stroke = Stroke::new(1.0, t.border);
    if side.horizontal() {
        let (rect, _) = ui.allocate_exact_size(vec2(SEP, BTN), Sense::hover());
        ui.painter().vline(rect.center().x, rect.y_range().shrink(3.0), stroke);
    } else {
        let (rect, _) = ui.allocate_exact_size(vec2(BTN, SEP), Sense::hover());
        ui.painter().hline(rect.x_range().shrink(3.0), rect.center().y, stroke);
    }
}

/// A toolbar button: the user's icon on a light tile (the icons were drawn for a light
/// background), CADCraft's icon for its command, or short text. `more` marks a flyout.
fn button(ui: &mut egui::Ui, e: &Entry2, more: bool) -> egui::Response {
    let t = Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(vec2(BTN, BTN), Sense::click());
    let p = ui.painter();
    if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, 3.0, t.control);
    }
    let own = super::dir_of_loaded().and_then(|dir| texture(ui.ctx(), dir, &e.icon));
    if let Some(id) = own {
        p.rect_filled(rect.shrink(2.0), 2.0, Color32::from_rgb(236, 233, 216));
        p.image(id, rect.shrink(3.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else if let Some(icon) = symbol(&e.symbol) {
        icons::paint(p, rect.shrink(3.0), icon, false);
    } else {
        let short: String = if e.short.is_empty() { e.label.chars().take(3).collect() } else { e.short.clone() };
        p.text(rect.center(), egui::Align2::CENTER_CENTER, short, egui::FontId::proportional(9.5), t.text);
    }
    if more {
        let c = rect.right_bottom() + vec2(-3.0, -3.0);
        p.add(egui::Shape::convex_polygon(vec![c, c + vec2(-5.0, 0.0), c + vec2(0.0, -5.0)], t.text, Stroke::NONE));
    }
    if resp.has_focus() {
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    icons::describe_control(ui, &resp, &e.label, None, false);
    let help = if e.tip.is_empty() || e.tip == e.label { e.label.clone() } else { format!("{}\n{}", e.label, e.tip) };
    resp.on_hover_text(help)
}

/// A flyout: its first tool's picture with a corner mark; a click lists its tools.
fn flyout(ui: &mut egui::Ui, e: &'static Entry2) -> Option<Action> {
    let first = e.items.first()?;
    let shown = Entry2 { label: e.label.clone(), tip: String::new(), ..first.clone() };
    let resp = button(ui, &shown, true);
    let mut out = None;
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for sub in &e.items {
            ui.horizontal(|ui| {
                let b = button(ui, sub, false);
                let l = ui.selectable_label(false, &sub.label);
                if b.clicked() || l.clicked() {
                    out = action(sub);
                    ui.close();
                }
            });
        }
    });
    out
}

/// One drop-down list of the drawing's names; returns the name picked.
fn pick(ui: &mut egui::Ui, id: &str, current: &str, items: &[String]) -> Option<String> {
    let shown = |s: &str| if ["ByLayer", "ByBlock"].contains(&s) { crate::i18n::t(s).to_string() } else { s.to_string() };
    let mut out = None;
    egui::ComboBox::from_id_salt(("bc_list", id)).width(control_width(id)).selected_text(shown(current)).show_ui(ui, |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for it in items {
                if ui.selectable_label(it.eq_ignore_ascii_case(current), shown(it)).clicked() {
                    out = Some(it.clone());
                }
            }
        });
    });
    out
}

fn by(items: &[String]) -> Vec<String> {
    ["ByLayer", "ByBlock"].iter().map(|s| (*s).to_string()).chain(items.iter().cloned()).collect()
}

/// A drop-down list of the toolbar (`kind`) and what picking in it does.
fn control(ui: &mut egui::Ui, kind: &str, l: &Lists) -> Option<Action> {
    let named = |n: String| json!({ "name": n });
    let current = |n: String| json!({ "name": n, "current": true });
    match kind {
        "layer" => pick(ui, kind, &l.layer, &l.layers).map(|n| Action::Run("layer.current", named(n))),
        "textstyle" => pick(ui, kind, &l.text_style, &l.text_styles).map(|n| Action::Run("style.current", named(n))),
        "dimstyle" => pick(ui, kind, &l.dim_style, &l.dim_styles).map(|n| Action::Run("dimstyle.current", named(n))),
        "tablestyle" => pick(ui, kind, &l.table_style, &l.table_styles).map(|n| Action::Run("tablestyle", current(n))),
        "mleaderstyle" => pick(ui, kind, &l.mleader_style, &l.mleader_styles).map(|n| Action::Run("mleaderstyle", current(n))),
        "linetype" => pick(ui, kind, &l.linetype, &by(&l.linetypes)).map(|n| Action::Run("linetype", json!({ "current": n }))),
        "color" => color(ui, l.color),
        "lineweight" => lineweight(ui, l.lineweight),
        _ => {
            unavailable(ui, kind);
            None
        }
    }
}

fn color_name(aci: i64) -> String {
    crate::i18n::t(&Color::from_aci(i16::try_from(aci).unwrap_or(256)).name()).to_string()
}

fn color(ui: &mut egui::Ui, current: i64) -> Option<Action> {
    let mut out = None;
    egui::ComboBox::from_id_salt(("bc_list", "color")).width(control_width("color")).selected_text(color_name(current)).show_ui(ui, |ui| {
        for aci in [256, 0, 1, 2, 3, 4, 5, 6, 7] {
            if ui.selectable_label(aci == current, color_name(aci)).clicked() {
                out = Some(Action::Run("color", json!({ "color": aci })));
            }
        }
    });
    out
}

fn lineweight_name(v: i64) -> String {
    crate::i18n::t(&Lineweight::from_dxf(i16::try_from(v).unwrap_or(-1)).name()).to_string()
}

fn lineweight(ui: &mut egui::Ui, current: i64) -> Option<Action> {
    let mut out = None;
    egui::ComboBox::from_id_salt(("bc_list", "lineweight")).width(control_width("lineweight")).selected_text(lineweight_name(current)).show_ui(
        ui,
        |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (n, v) in [("ByLayer", -1), ("ByBlock", -2), ("Default", -3)] {
                    if ui.selectable_label(current == v, crate::i18n::t(n)).clicked() {
                        out = Some(Action::Run("lweight", json!({ "lineweight": n })));
                    }
                }
                for v in Lineweight::STANDARD {
                    if ui.selectable_label(current == i64::from(v), format!("{:.2} mm", f64::from(v) / 100.0)).clicked() {
                        out = Some(Action::Run("lweight", json!({ "lineweight": f64::from(v) / 100.0 })));
                    }
                }
            });
        },
    );
    out
}

/// A list CADCraft cannot offer yet (plot styles): greyed, so it is never a silent dead control.
fn unavailable(ui: &mut egui::Ui, kind: &str) {
    let t = Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(vec2(control_width(kind), BTN - 4.0), Sense::hover());
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    ui.painter().text(
        pos2(rect.left() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        crate::tl!("ByColor"),
        egui::FontId::proportional(11.5),
        t.text_dim,
    );
    resp.on_hover_text(crate::tl!("Plot styles are not available yet"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bachercad_lists_lie_only_in_rows() {
        let e: Entry2 = serde_json::from_str(r#"{"control":"layer"}"#).unwrap_or_default();
        assert!(item_len(&e, true) > item_len(&Entry2 { cmd: "line".into(), ..Entry2::default() }, true));
        assert!(item_len(&e, false) < BTN);
    }
}
