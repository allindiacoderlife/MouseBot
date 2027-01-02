//! `MouseBot.app`. The release asset is a zip of the bundle.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(target_arch = "x86_64")]
pub const ASSET: &str = "MouseBot-macOS-x64.zip";
#[cfg(not(target_arch = "x86_64"))]
pub const ASSET: &str = "MouseBot-macOS-arm64.zip";
const BUNDLE: &str = "MouseBot.app";

/// The running bundle, or an error for a bare `mousebot` binary.
pub fn installed_path() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_owned)
        .context("Move MouseBot to Applications to install updates")
}

pub fn updates_dir() -> Result<PathBuf> {
    Ok(mousebot_core::paths::local_data_root()
        .context("Missing home folder")?
        .join("MouseBot-Computer")
        .join("Updates"))
}

/// Unpacks next to `target`, so the swap is two renames on one volume.
pub fn replace_bundle(target: &Path, archive: &Path) -> Result<()> {
    let folder = target.parent().context("Missing installation folder")?;
    let stage = folder.join(format!(".mousebot-update-{}", std::process::id()));
    fs::create_dir(&stage)
        .context("MouseBot cannot write to its folder. Move it to Applications.")?;
    let result = swap(target, archive, &stage);
    let _ = fs::remove_dir_all(&stage);
    result
}

fn swap(target: &Path, archive: &Path, stage: &Path) -> Result<()> {
    let status = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(archive)
        .arg(stage)
        .status()?;
    let next = stage.join(BUNDLE);
    ensure!(
        status.success() && next.is_dir(),
        "The update could not be unpacked"
    );
    let previous = stage.join("previous.app");
    fs::rename(target, &previous)?;
    if let Err(err) = fs::rename(&next, target) {
        fs::rename(&previous, target)?;
        return Err(err.into());
    }
    Ok(())
}

pub fn launch(bundle: &Path) -> Result<()> {
    let status = Command::new("/usr/bin/open")
        .arg("-n")
        .arg(bundle)
        .status()?;
    ensure!(status.success(), "MouseBot was updated. Open it again.");
    Ok(())
}

pub fn report_error(error: &anyhow::Error) {
    tracing::error!("{error:#}");
    let _ = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display alert \"MouseBot\" message (item 1 of argv)",
            "-e",
            "end run",
        ])
        .arg(format!("{error:#}"))
        .status();
}

#[test]
fn update_swaps_the_bundle_and_keeps_it_when_the_archive_is_bad() -> Result<()> {
    let root = std::env::temp_dir().join(format!("bua-bundle-{}", std::process::id()));
    let (installed, built) = (
        root.join("Applications").join(BUNDLE),
        root.join("build").join(BUNDLE),
    );
    for (bundle, data) in [(&installed, "old"), (&built, "new")] {
        fs::create_dir_all(bundle)?;
        fs::write(bundle.join("app"), data)?;
    }
    let zip = root.join(ASSET);
    fs::write(&zip, "broken")?;
    assert!(replace_bundle(&installed, &zip).is_err());
    assert_eq!(fs::read_to_string(installed.join("app"))?, "old");

    let status = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(&built)
        .arg(&zip)
        .status()?;
    ensure!(status.success(), "ditto failed");
    replace_bundle(&installed, &zip)?;
    assert_eq!(fs::read_to_string(installed.join("app"))?, "new");
    assert_eq!(fs::read_dir(root.join("Applications"))?.count(), 1);
    fs::remove_dir_all(root)?;
    Ok(())
}
