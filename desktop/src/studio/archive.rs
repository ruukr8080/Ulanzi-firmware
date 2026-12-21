//! Studio v2 stores a profile catalog and one manifest for each page.
//! Only referenced JSON is inflated. No archive paths touch the filesystem.
use super::{preview, Page};
use anyhow::{anyhow, ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{Cursor, Read},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};
use zip::ZipArchive;

const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_MANIFEST: u64 = 512 * 1024;
const TOTAL_MANIFESTS: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Catalog {
    #[serde(rename = "Pages")]
    pages: PageList,
}
#[derive(Deserialize)]
struct PageList {
    #[serde(rename = "Pages")]
    ids: Vec<String>,
}

fn component(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.len() <= 255
        && !s.contains(['/', '\\', ':'])
        && !s.contains(char::is_control)
}

fn manifest<T: DeserializeOwned>(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    remaining: &mut u64,
) -> Result<T> {
    let file = archive
        .by_name(name)
        .map_err(|_| anyhow!("Studio 매니페스트를 열 수 없습니다"))?;
    let limit = MAX_MANIFEST.min(*remaining);
    ensure!(
        file.is_file() && file.size() <= limit,
        "Studio 매니페스트가 잘못되었거나 너무 큽니다"
    );
    let mut bytes = Vec::new();
    let count = file.take(limit + 1).read_to_end(&mut bytes)? as u64;
    ensure!(count <= limit, "Studio 매니페스트가 너무 큽니다");
    *remaining -= count;
    serde_json::from_slice(&bytes).map_err(|_| anyhow!("Studio 매니페스트 형식 오류"))
}

pub fn read(path: &Path) -> Result<Vec<Page>> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    ensure!(file.metadata()?.is_file(), "일반 Studio 파일을 선택하세요");
    let mut bytes = Vec::new();
    ensure!(
        file.take(MAX_FILE + 1).read_to_end(&mut bytes)? as u64 <= MAX_FILE,
        "Studio 파일이 16 MiB를 넘습니다"
    );
    let payload = bytes
        .strip_prefix(b"#Version: 2\n")
        .or_else(|| bytes.strip_prefix(b"#Version: 2\r\n"))
        .context("Studio 버전 2 프로필을 선택하세요")?;
    let mut archive = ZipArchive::new(Cursor::new(payload))
        .map_err(|_| anyhow!("Studio 압축 파일을 열 수 없습니다"))?;
    ensure!(
        archive.len() <= 512
            && !archive.has_duplicate_names()
            && !archive.has_overlapping_entries()?,
        "Studio 압축 파일 구성을 확인하세요"
    );

    let mut root = None;
    for raw in archive.file_names_raw() {
        let name = std::str::from_utf8(raw).context("잘못된 Studio 파일 이름")?;
        let path = name.strip_suffix('/').unwrap_or(name);
        ensure!(path.split('/').all(component), "잘못된 Studio 파일 경로");
        if let Some(prefix) = name.strip_suffix("manifest.json") {
            if prefix.is_empty() || (prefix.ends_with('/') && prefix.matches('/').count() == 1) {
                ensure!(root.is_none(), "Studio 프로필이 여러 개 있습니다");
                root = Some(prefix.to_owned());
            }
        }
    }
    let root = root.context("Studio 프로필 목록을 찾을 수 없습니다")?;
    let mut remaining = TOTAL_MANIFESTS;
    let catalog: Catalog = manifest(
        &mut archive,
        &format!("{root}manifest.json"),
        &mut remaining,
    )?;
    let ids = catalog.pages.ids;
    ensure!(
        (1..=64).contains(&ids.len()),
        "Studio 페이지 수를 확인하세요"
    );
    let mut seen = HashSet::new();
    let mut pages = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        ensure!(
            component(id) && seen.insert(id),
            "잘못되거나 중복된 Studio 페이지입니다"
        );
        let name = format!("{root}Profiles/{id}/manifest.json");
        let page = manifest(&mut archive, &name, &mut remaining)?;
        pages.push(preview(page, i + 1)?);
    }
    Ok(pages)
}
