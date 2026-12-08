//! LISP loaded at startup, from CADCraft's support folder (the app sets it: `<settings>/support`):
//!
//! - `acad.lsp` once per session, in the first drawing (every drawing with ACADLSPASDOC on);
//! - `acaddoc.lsp` in every drawing opened or created;
//! - then `S::STARTUP`, when they define it.
//!
//! Never from a drawing's own folder: an `acaddoc.lsp` that came along with a downloaded drawing
//! would run on opening it, the way LISP viruses spread.

use std::path::PathBuf;

use super::value::Value;
use crate::Session;

/// The startup files, in load order: (name, once per session unless ACADLSPASDOC).
const FILES: [(&str, bool); 2] = [("acad.lsp", true), ("acaddoc.lsp", false)];

impl Session {
    /// The folder startup LISP files are read from (`None`: no startup files, the default; the
    /// app sets it).
    pub fn set_lisp_support_dir(&mut self, dir: Option<PathBuf>) {
        self.lisp.support_dir = dir;
    }

    /// The folder startup LISP files are read from.
    pub fn lisp_support_dir(&self) -> Option<&std::path::Path> {
        self.lisp.support_dir.as_deref()
    }

    /// Load the startup files into the active drawing, once (from [`Session::lisp_tick`]).
    pub(crate) fn lisp_autoload(&mut self) {
        let Some(dir) = self.lisp.support_dir.clone() else { return };
        if self.lisp.active {
            return;
        }
        let Ok(uid) = self.state().map(|s| s.uid) else { return };
        if !self.lisp.autoloaded.insert(uid) {
            return;
        }
        let per_drawing = self.settings.acadlspasdoc;
        for (name, once) in FILES {
            if once && self.lisp.acad_loaded && !per_drawing {
                continue;
            }
            let Some(text) = super::builtins::read_text_file(dir.join(name)) else { continue };
            if once {
                self.lisp.acad_loaded = true;
            }
            self.lisp.files.insert(name.trim_end_matches(".lsp").to_string(), text.clone());
            // Startup files don't ask for input: they run to the end. Errors are shown.
            if let Err(e) = self.lisp_eval(&text, false, true, Vec::new()) {
                self.echo(format!("{name}: {e}"));
            }
        }
        // Bacher CAD: the LISP package of the Bacher CAD folder, in every drawing (once per
        // drawing even when an acaddoc.lsp loads it too).
        match bachercad_start() {
            Ok(text) => {
                if let Err(e) = self.lisp_eval(&text, false, true, Vec::new()) {
                    self.echo(format!("Bacher CAD: {e}"));
                }
            }
            Err(missing) => self.echo(missing),
        }
        if matches!(self.lisp_var("S::STARTUP"), Value::Func(_) | Value::Subr(_)) {
            let _ = self.lisp_eval("(S::STARTUP)", false, true, Vec::new());
        }
    }
}

/// The Bacher CAD folder: the first folder holding `KERN` or `OBERFLAECHE`, looked for in each
/// root of [`bachercad_roots`] and up to three folders deep below it (a ZIP unpacked into a
/// folder can add one or two levels, `C:\BacherCAD\Bacher CAD\BacherCAD`).
pub fn bachercad_dir() -> Option<PathBuf> {
    bachercad_roots().iter().find_map(|r| find_below(r, 3))
}

/// The folders searched for the Bacher CAD folder, in order: `BACHERCAD_DIR`, `C:\BacherCAD`
/// (Windows) or `~/BacherCAD`, and `BacherCAD` next to the program.
pub fn bachercad_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(d) = std::env::var_os("BACHERCAD_DIR").filter(|d| !d.is_empty()) {
        roots.push(PathBuf::from(d));
    }
    if cfg!(windows) {
        roots.push(PathBuf::from(r"C:\BacherCAD"));
    } else if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("BacherCAD"));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(std::path::Path::to_path_buf)) {
        roots.push(exe_dir.join("BacherCAD"));
    }
    roots
}

/// `dir` when it is a Bacher CAD folder, else the first one in its subfolders (by name), at
/// most `depth` levels down.
fn find_below(dir: &std::path::Path, depth: usize) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    if dir.join("KERN").is_dir() || dir.join("OBERFLAECHE").is_dir() {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.iter().find_map(|s| find_below(s, depth - 1))
}

/// The LISP that loads `KERN/bc_start.lsp` of the Bacher CAD folder, unless it already ran.
fn bachercad_start() -> Result<String, String> {
    let Some(dir) = bachercad_dir() else {
        let searched: Vec<String> = bachercad_roots().iter().map(|r| r.display().to_string()).collect();
        return Err(format!(
            "Bacher CAD: Werkzeugordner (mit KERN und OBERFLAECHE) nicht gefunden. Gesucht in: {}",
            searched.join(", ")
        ));
    };
    let start = dir.join("KERN").join("bc_start.lsp");
    if !start.is_file() {
        return Err(format!("Bacher CAD: {} fehlt.", start.display()));
    }
    Ok(bachercad_load(&dir, &start))
}

fn bachercad_load(dir: &std::path::Path, start: &std::path::Path) -> String {
    let lisp = |p: &std::path::Path| p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    format!("(if (not bc:start-geladen) (progn (setq bc:pfad \"{}\") (load \"{}\")))", lisp(dir), lisp(start))
}

#[cfg(test)]
mod bachercad_tests {
    #[test]
    fn finds_a_folder_unpacked_two_levels_down() {
        let root = std::env::temp_dir().join(format!("bachercad-test-{}", std::process::id()));
        let deep = root.join("Bacher CAD").join("BacherCAD");
        std::fs::create_dir_all(deep.join("KERN")).ok();
        assert_eq!(super::find_below(&root, 3), Some(deep));
        assert_eq!(super::find_below(&root, 1), None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn load_line_escapes_backslashes() {
        let s = super::bachercad_load(std::path::Path::new(r"C:\BacherCAD"), std::path::Path::new(r"C:\BacherCAD\KERN\bc_start.lsp"));
        assert_eq!(s, r#"(if (not bc:start-geladen) (progn (setq bc:pfad "C:\\BacherCAD") (load "C:\\BacherCAD\\KERN\\bc_start.lsp")))"#);
    }
}
