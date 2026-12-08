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
        if let Some(text) = bachercad_start()
            && let Err(e) = self.lisp_eval(&text, false, true, Vec::new())
        {
            self.echo(format!("Bacher CAD: {e}"));
        }
        if matches!(self.lisp_var("S::STARTUP"), Value::Func(_) | Value::Subr(_)) {
            let _ = self.lisp_eval("(S::STARTUP)", false, true, Vec::new());
        }
    }
}

/// The Bacher CAD folder: `BACHERCAD_DIR`, else `C:\BacherCAD` on Windows or `~/BacherCAD`
/// elsewhere, when it exists.
pub fn bachercad_dir() -> Option<PathBuf> {
    let dir = match std::env::var_os("BACHERCAD_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None if cfg!(windows) => PathBuf::from(r"C:\BacherCAD"),
        None => PathBuf::from(std::env::var_os("HOME")?).join("BacherCAD"),
    };
    dir.is_dir().then_some(dir)
}

/// The LISP that loads `KERN/bc_start.lsp` of the Bacher CAD folder, unless it already ran.
fn bachercad_start() -> Option<String> {
    let dir = bachercad_dir()?;
    let start = dir.join("KERN").join("bc_start.lsp");
    if !start.is_file() {
        return None;
    }
    Some(bachercad_load(&dir, &start))
}

fn bachercad_load(dir: &std::path::Path, start: &std::path::Path) -> String {
    let lisp = |p: &std::path::Path| p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    format!("(if (not bc:start-geladen) (progn (setq bc:pfad \"{}\") (load \"{}\")))", lisp(dir), lisp(start))
}

#[cfg(test)]
mod bachercad_tests {
    #[test]
    fn load_line_escapes_backslashes() {
        let s = super::bachercad_load(std::path::Path::new(r"C:\BacherCAD"), std::path::Path::new(r"C:\BacherCAD\KERN\bc_start.lsp"));
        assert_eq!(s, r#"(if (not bc:start-geladen) (progn (setq bc:pfad "C:\\BacherCAD") (load "C:\\BacherCAD\\KERN\\bc_start.lsp")))"#);
    }
}
