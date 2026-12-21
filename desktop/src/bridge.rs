//! The editor does not own input devices or dispatch actions.
use crate::device;
pub use crate::model::{Page, Row};
pub use crate::profile::load;
pub use crate::runtime::{apply_if_current, status};
use crate::studio;
use anyhow::{ensure, Context, Result};
use std::{os::unix::fs::PermissionsExt, path::Path, process::Command};

pub fn devices() -> Vec<(String, String)> {
    device::discover()
        .unwrap_or_default()
        .into_iter()
        .map(|d| (d.id, d.name))
        .collect()
}

fn pick(title: &str, studio: bool) -> Result<Option<String>> {
    let mut cmd = Command::new("zenity");
    cmd.args(["--file-selection", "--title", title]);
    if studio {
        cmd.arg("--file-filter=Ulanzi Studio | *.ulanziDeckProfile")
            .arg("--file-filter=모든 파일 | *");
    } else {
        cmd.arg("--filename=/usr/bin/");
    }
    let result = cmd
        .output()
        .context("파일 선택기를 열 수 없습니다. zenity 설치를 확인하세요")?;
    if result.status.code() == Some(1) {
        return Ok(None);
    }
    ensure!(result.status.success(), "파일 선택기 오류");
    let text = String::from_utf8(result.stdout)?;
    Ok(Some(text.trim_end_matches('\n').to_owned()))
}
pub fn import() -> Result<Vec<Page>> {
    match pick("Studio 프로필 가져오기", true)? {
        Some(path) => studio::read(Path::new(&path)),
        None => Ok(Vec::new()),
    }
}
pub fn choose_app() -> Option<String> {
    let file = pick("실행 파일 선택", false).ok()??;
    let path = Path::new(&file);
    let metadata = path.metadata().ok()?;
    (path.is_absolute() && metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .then_some(file)
}
