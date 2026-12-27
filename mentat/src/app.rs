//! The app that starts the programs, and the files it keeps for them.

use super::Provider;
use std::io;
use std::path::{Path, PathBuf};

/// The app that starts the programs: what it is called, and where it keeps
/// what belongs to its accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Its name in small letters, such as `my-app`. Codex passes it on to
    /// OpenAI.
    pub name: String,
    /// Its name as people read it.
    pub title: String,
    pub version: String,
    /// Where each account has a folder.
    pub folders: PathBuf,
    /// The file with the list of the accounts.
    pub list: PathBuf,
    /// The folder that the programs are started in. It stays empty, so that
    /// they find no project there.
    pub work: PathBuf,
}

impl App {
    /// An app that keeps all of it in one folder. The folder is made once
    /// something goes into it.
    ///
    /// The path of an account's folder must not change later: Claude Code keeps
    /// a login under the path of the folder that it belongs to.
    pub fn new(
        name: impl Into<String>,
        title: impl Into<String>,
        version: impl Into<String>,
        folder: impl Into<PathBuf>,
    ) -> Self {
        let folder = folder.into();
        Self {
            name: name.into(),
            title: title.into(),
            version: version.into(),
            list: folder.join("accounts.json"),
            work: folder.join("work"),
            folders: folder,
        }
    }

    /// What belongs to one account, by the name of its folder.
    pub fn folder(&self, provider: Provider, name: &str) -> PathBuf {
        self.folders.join(provider.as_str()).join(name)
    }

    /// The folder in it that the program keeps the account's login for.
    pub fn home(&self, provider: Provider, name: &str) -> PathBuf {
        self.folder(provider, name).join("home")
    }
}

/// Makes a folder, and those above it, readable by its owner only.
pub(super) fn private_folder(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    owner_only(folder, 0o700)
}

/// Writes a file whole, readable by its owner only. It is written beside its
/// place first and then moved there, so a reader never sees half of it.
pub(super) fn write_private(file: &Path, contents: &[u8]) -> io::Result<()> {
    let named = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", file.display()));
    if let Some(folder) = file.parent() {
        private_folder(folder).map_err(named)?;
    }
    let partial = file.with_extension("partial");
    std::fs::write(&partial, contents).map_err(named)?;
    owner_only(&partial, 0o600).map_err(named)?;
    std::fs::rename(&partial, file).map_err(named)
}

#[cfg(unix)]
fn owner_only(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn owner_only(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_file_is_its_owners_only_and_is_never_half_written() {
        let root = tempfile::tempdir().unwrap();
        let app = App::new("made-up", "Made Up", "1.0.0", root.path().join("app"));
        write_private(&app.list, b"one").unwrap();
        write_private(&app.list, b"two").unwrap();
        assert_eq!(std::fs::read(&app.list).unwrap(), b"two");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&app.list), 0o600);
        assert_eq!(mode(&app.folders), 0o700);
        // Nothing else is left there.
        assert_eq!(std::fs::read_dir(&app.folders).unwrap().count(), 1);
        // What goes wrong names the file.
        let inside_a_file = app.list.join("more.json");
        let why = write_private(&inside_a_file, b"").unwrap_err().to_string();
        assert!(why.contains("more.json"), "{why}");
    }
}
