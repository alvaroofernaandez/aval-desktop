//! `fs/read_text_file` and `fs/write_text_file`, confined to the session folder.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

/// `path` resolved through symlinks, if it lies inside `cwd`. A path that does
/// not exist yet resolves its deepest existing folder, so a write can create it.
fn confine(cwd: &Path, params: &Value) -> Result<PathBuf, String> {
    let path = Path::new(params["path"].as_str().ok_or("path missing")?);
    if !path.is_absolute() {
        return Err("path is not absolute".into());
    }
    let root = cwd.canonicalize().map_err(|e| e.to_string())?;
    let mut base = path;
    let mut rest = Vec::new();
    // symlink_metadata, not exists: a dangling link must be canonicalized (and fail), not written through.
    while fs::symlink_metadata(base).is_err() {
        let name = base.file_name().ok_or("path has no existing folder")?;
        rest.push(name);
        base = base.parent().ok_or("path has no existing folder")?;
    }
    if path.components().any(|c| c == Component::ParentDir) && !rest.is_empty() {
        return Err("path leaves the folder".into());
    }
    let mut resolved = base.canonicalize().map_err(|e| e.to_string())?;
    resolved.extend(rest.iter().rev());
    match resolved.starts_with(&root) {
        true => Ok(resolved),
        false => Err("path is outside the session folder".into()),
    }
}

pub fn read(cwd: &Path, params: &Value) -> Result<Value, String> {
    let text = fs::read_to_string(confine(cwd, params)?).map_err(|e| e.to_string())?;
    let from = params["line"].as_u64().map_or(0, |n| n.saturating_sub(1)) as usize;
    let limit = params["limit"].as_u64().map_or(usize::MAX, |n| n as usize);
    let content: String = text.split_inclusive('\n').skip(from).take(limit).collect();
    Ok(json!({"content": content}))
}

pub fn write(cwd: &Path, params: &Value) -> Result<Value, String> {
    let path = confine(cwd, params)?;
    let content = params["content"].as_str().ok_or("content missing")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, content).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}
