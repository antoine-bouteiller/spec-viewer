//! The project paths registered with a daemon, kept across restarts in `projects.toml`.
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use toml::{Table, Value};

pub(crate) struct Known {
    file: Option<PathBuf>,
    paths: Mutex<Vec<PathBuf>>,
}

/// `$XDG_STATE_HOME/spec-viewer/projects.toml`, else `~/.local/state/spec-viewer/projects.toml`.
pub fn known_file() -> Option<PathBuf> {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .map(|dir| dir.join("spec-viewer/projects.toml"))
}

impl Known {
    /// A missing or malformed file starts empty; `None` keeps the list in memory.
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let paths = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|source| source.parse::<Table>().ok())
            .and_then(|table| table.get("projects").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect();
        Self {
            file,
            paths: Mutex::new(paths),
        }
    }

    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.paths.lock().expect("known projects").clone()
    }

    /// A path that cannot be saved is not listed either.
    pub(crate) fn record(&self, path: &Path) -> io::Result<()> {
        let mut paths = self.paths.lock().expect("known projects");
        if paths.iter().any(|known| known == path) {
            return Ok(());
        }
        let mut next = paths.clone();
        next.push(path.to_path_buf());
        if let Some(file) = &self.file {
            save(file, &next).map_err(|error| io::Error::new(error.kind(), format!("cannot write {}: {error}", file.display())))?;
        }
        *paths = next;
        Ok(())
    }
}

fn save(file: &Path, paths: &[PathBuf]) -> io::Result<()> {
    let projects = paths
        .iter()
        .map(|path| Value::String(path.to_string_lossy().into_owned()))
        .collect();
    let table = Table::from_iter([("projects".to_owned(), Value::Array(projects))]);
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(file, table.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_paths_survive_a_reload_once_each() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("state/spec-viewer/projects.toml");
        let known = Known::load(Some(file.clone()));
        known.record(Path::new("/a")).unwrap();
        known.record(Path::new("/b")).unwrap();
        known.record(Path::new("/a")).unwrap();
        assert_eq!(Known::load(Some(file.clone())).paths(), [PathBuf::from("/a"), PathBuf::from("/b")]);
        fs::write(&file, "projects = [").unwrap();
        assert!(Known::load(Some(file)).paths().is_empty());
    }

    #[test]
    fn a_path_that_cannot_be_saved_is_an_error_and_stays_unlisted() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("state"), "a file").unwrap();
        let file = directory.path().join("state/projects.toml");
        let known = Known::load(Some(file.clone()));
        let error = known.record(Path::new("/a")).unwrap_err();
        assert!(error.to_string().contains(&file.display().to_string()), "{error}");
        assert!(known.paths().is_empty());
    }
}
