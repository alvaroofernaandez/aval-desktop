//! Download, verify and install an update (#37, #38). Blocking: run it off
//! the UI thread. The bundle on disk changes only after the archive matches
//! `SHA256SUMS`, and a failed swap puts the old bundle back.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aval_desktop_core::update::{
    Event, Failure, Latest, SUMS_ASSET, asset_name, download_url, verify,
};
use sha2::{Digest, Sha256};

use super::feed::{Feed, curl_failure};

/// The folder the archive holds, as `scripts/bundle-macos.sh` names it.
const BUNDLE_NAME: &str = "aval desktop.app";

/// The bundle to replace.
pub struct Target {
    pub bundle: PathBuf,
    /// Ask `codesign` whether the new bundle is whole before swapping.
    pub check_signature: bool,
}

/// Downloads `latest`, and when its SHA-256 matches installs it over
/// `target`. Reports each step as an event of the update machine; after a
/// `Downloaded` that does not match, nothing follows.
pub fn run(feed: &Feed, latest: &Latest, target: &Target, mut emit: impl FnMut(Event)) {
    let parent = target.bundle.parent().unwrap_or(Path::new("."));
    // Beside the bundle, so both renames below stay on one volume.
    let work = parent.join(format!(".aval-update-{}", std::process::id()));
    let result = fs::create_dir_all(&work)
        .map_err(|_| Failure::CannotReplace)
        .and_then(|()| fetch_and_install(feed, latest, target, &work, &mut emit));
    let _ = fs::remove_dir_all(&work);
    if let Err(why) = result {
        emit(Event::Failed(why));
    }
}

fn fetch_and_install(
    feed: &Feed,
    latest: &Latest,
    target: &Target,
    work: &Path,
    emit: &mut impl FnMut(Event),
) -> Result<(), Failure> {
    let asset = asset_name(&latest.version);
    let url = |name: &str| download_url(&feed.repo, &latest.version, name);
    let sums = String::from_utf8_lossy(&get(&url(SUMS_ASSET))?).to_string();
    let archive = work.join(&asset);
    let sha256 = download(&url(&asset), &archive, latest.size, emit)?;
    let matches = verify(&asset, &sha256, &sums);
    emit(Event::Downloaded {
        asset,
        sha256,
        sums,
    });
    if !matches {
        return Ok(());
    }
    let staged = extract(&archive, work)?;
    if target.check_signature && !signature_ok(&staged) {
        return Err(Failure::CannotReplace);
    }
    swap(&target.bundle, &staged)?;
    emit(Event::Installed);
    Ok(())
}

fn curl(url: &str) -> Command {
    let mut command = Command::new("curl");
    command
        .args(["-fsSL", "--connect-timeout", "15", "--max-time", "900"])
        .args(["-H", "User-Agent: aval-desktop", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

/// A small file, whole.
fn get(url: &str) -> Result<Vec<u8>, Failure> {
    let out = curl(url)
        .output()
        .map_err(|_| Failure::Check("curl".into()))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(curl_failure(out.status.code()))
    }
}

/// Streams `url` into `to`, hashing as it goes; returns the SHA-256 in hex.
fn download(
    url: &str,
    to: &Path,
    size: u64,
    emit: &mut impl FnMut(Event),
) -> Result<String, Failure> {
    let mut child = curl(url)
        .spawn()
        .map_err(|_| Failure::Check("curl".into()))?;
    let mut out = child.stdout.take().ok_or(Failure::Check("curl".into()))?;
    let mut file = File::create(to).map_err(|_| Failure::CannotReplace)?;
    let (mut hash, mut got, mut shown) = (Sha256::new(), 0u64, 0u8);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = out
            .read(&mut buf)
            .map_err(|_| Failure::Check("read".into()))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])
            .map_err(|_| Failure::CannotReplace)?;
        got += n as u64;
        let percent = (got * 100).checked_div(size).map_or(0, |p| p.min(99) as u8);
        if percent != shown {
            shown = percent;
            emit(Event::Progress(percent));
        }
    }
    let status = child.wait().map_err(|_| Failure::Check("curl".into()))?;
    if !status.success() {
        return Err(curl_failure(status.code()));
    }
    emit(Event::Progress(100));
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Unpacks the archive under `work/extract` and returns the bundle in it.
fn extract(archive: &Path, work: &Path) -> Result<PathBuf, Failure> {
    let into = work.join("extract");
    fs::create_dir_all(&into).map_err(|_| Failure::CannotReplace)?;
    let done = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(&into)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let staged = into.join(BUNDLE_NAME);
    match done {
        Ok(status) if status.success() && staged.is_dir() => Ok(staged),
        _ => Err(Failure::CannotReplace),
    }
}

fn signature_ok(bundle: &Path) -> bool {
    Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bundle)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Puts `staged` where `bundle` is: the old one moves aside first and comes
/// back if the new one cannot be moved in.
fn swap(bundle: &Path, staged: &Path) -> Result<(), Failure> {
    let aside = bundle.with_extension(format!("app.old-{}", std::process::id()));
    fs::rename(bundle, &aside).map_err(|_| Failure::CannotReplace)?;
    if fs::rename(staged, bundle).is_err() {
        let _ = fs::rename(&aside, bundle);
        return Err(Failure::CannotReplace);
    }
    let _ = fs::remove_dir_all(&aside);
    Ok(())
}
