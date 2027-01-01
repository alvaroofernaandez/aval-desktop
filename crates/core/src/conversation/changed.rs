//! The files a conversation changed, as the Cambios card lists them (#42).

use std::path::{Path, PathBuf};

use super::Transcript;
use super::chips::Changed;
use crate::i18n::{t, t_with};

/// A checkout: where its files are, and the repository it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub root: PathBuf,
    pub store: PathBuf,
}

/// The files of the conversation, or of one of its helpers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    /// "este proyecto", "su propia copia del proyecto".
    pub place: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub file: PathBuf,
    /// "crates/app/src/", empty at the top of the project.
    pub dir: String,
    pub name: String,
    pub added: usize,
    pub removed: usize,
}

impl Row {
    fn new(change: &Changed, folder: &Path, base: &Path) -> Self {
        let file = folder.join(&change.path);
        // A file out of the project says its whole path.
        let shown = file.strip_prefix(base).unwrap_or(&file).to_string_lossy();
        let (dir, name) = shown.split_at(shown.rfind('/').map_or(0, |i| i + 1));
        Row {
            dir: dir.into(),
            name: name.into(),
            added: change.added,
            removed: change.removed,
            file,
        }
    }

    /// What a screen reader says.
    pub fn aria(&self) -> String {
        let path = format!("{}{}", self.dir, self.name);
        t_with("conversation.chips.changes.see", &[("path", &path)])
    }
}

impl Transcript {
    /// What changed in `folder` and in the copies its helpers work on; `repo` finds
    /// the checkout that holds a path.
    pub fn change_groups(&self, folder: &Path, repo: impl Fn(&Path) -> Option<Repo>) -> Vec<Group> {
        let home = repo(folder);
        let is_copy = |r: &Repo| {
            let home = home.as_ref();
            home.is_some_and(|h| h.store == r.store && h.root != r.root)
        };
        let groups = self.changes().iter().map(|c| {
            let mut repos = c.files.iter().filter_map(|f| repo(&folder.join(&f.path)));
            let (name, copy) = match &c.helper {
                Some(helper) => (helper.clone(), repos.find(is_copy)),
                None => {
                    let name = folder.file_name().unwrap_or(folder.as_os_str());
                    (name.to_string_lossy().into_owned(), None)
                }
            };
            let place = match (&c.helper, &copy) {
                (None, _) => t("conversation.chips.changes.here"),
                (_, Some(_)) => t("conversation.chips.changes.copy"),
                (_, None) => t("conversation.chips.changes.helper"),
            };
            let base = copy.as_ref().map_or(folder, |r| &r.root);
            let rows = c.files.iter().map(|f| Row::new(f, folder, base));
            Group {
                name,
                place,
                rows: rows.collect(),
            }
        });
        groups.collect()
    }
}
