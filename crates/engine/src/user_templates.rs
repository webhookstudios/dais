//! Personal templates: a plain folder on the computer that holds presentation files. Every
//! `.pptx`, `.potx` or `.deckcraft` file in it shows in the template gallery; deleting a file
//! from the folder removes it from the gallery. A new presentation made from one is an untitled
//! copy, so saving never overwrites the template.

use std::path::{Path, PathBuf};

/// File types the gallery lists.
pub const EXTENSIONS: &[&str] = &["pptx", "potx", "ppsx", "pptm", "potm", "deckcraft"];

/// A template file in the folder.
#[derive(Clone, Debug, PartialEq)]
pub struct UserTemplate {
    /// The file name without its extension.
    pub name: String,
    pub path: PathBuf,
    /// Seconds since the Unix epoch the file last changed (0 when unknown).
    pub modified: u64,
}

/// The user's documents folder: `XDG_DOCUMENTS_DIR` on Linux and the BSDs, else `~/Documents`.
fn documents_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)?;
    if cfg!(all(unix, not(target_os = "macos"))) {
        let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        if let Some(text) = crate::io::read_file(&config.join("user-dirs.dirs").to_string_lossy()).ok().and_then(|b| String::from_utf8(b).ok()) {
            for line in text.lines() {
                if let Some(v) = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=") {
                    let v = v.trim().trim_matches('"');
                    let dir = match v.strip_prefix("$HOME") {
                        Some(rest) => home.join(rest.trim_start_matches('/')),
                        None => PathBuf::from(v),
                    };
                    if dir.is_absolute() && dir != home {
                        return Some(dir);
                    }
                }
            }
        }
    }
    Some(home.join("Documents"))
}

/// The templates folder: `DAIS_TEMPLATES_DIR` when set, else `Dais Templates` in the user's
/// documents folder. `None` when there is no home folder (the web build).
pub fn folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("DAIS_TEMPLATES_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    Some(documents_dir()?.join("Dais Templates"))
}

/// Make the folder when it is missing; the folder.
pub fn ensure_folder() -> Result<PathBuf, String> {
    let dir = folder().ok_or_else(|| "this computer has no home folder for templates".to_string())?;
    crate::io::create_dir_all(&dir)?;
    Ok(dir)
}

/// Whether `path` names a file type the gallery lists (by extension, any case).
pub fn is_template_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The template files in `dir`, sorted by name. Hidden files, folders and other file types are
/// left out; a missing or unreadable folder lists nothing.
pub fn list(dir: &Path) -> Vec<UserTemplate> {
    let mut out: Vec<UserTemplate> = crate::io::list_dir(dir)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| {
            let hidden = e.path.file_name()?.to_string_lossy().starts_with('.');
            if hidden || !e.is_file || !is_template_file(&e.path) {
                return None;
            }
            let name = e.path.file_stem()?.to_string_lossy().to_string();
            Some(UserTemplate { name, path: e.path, modified: e.modified })
        })
        .collect();
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn only_presentation_files_are_listed_and_deleting_one_removes_it() {
        let dir = std::env::temp_dir().join(format!("dais-user-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub.pptx")).unwrap();
        for name in ["b deck.POTX", "a deck.pptx", "notes.txt", ".hidden.pptx", "c.deckcraft"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let names: Vec<String> = list(&dir).into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["a deck", "b deck", "c"]);
        std::fs::remove_file(dir.join("a deck.pptx")).unwrap();
        assert!(list(&dir).iter().all(|t| t.name != "a deck"));
        assert!(list(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
