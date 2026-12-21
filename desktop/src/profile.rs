//! The editor writes complete snapshots. The daemon never sees a partial update.
use crate::model::Profile;
use anyhow::{ensure, Context, Result};
use std::{
    env,
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 2 * 1024 * 1024;

pub fn path() -> Result<PathBuf> {
    let xdg = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let home = env::var_os("HOME").map(PathBuf::from);
    path_for(xdg.as_deref(), home.as_deref())
}

fn path_for(xdg: Option<&Path>, home: Option<&Path>) -> Result<PathBuf> {
    let base = match xdg.filter(|p| p.is_absolute()) {
        Some(dir) => dir.to_owned(),
        None => home
            .filter(|p| p.is_absolute())
            .context("사용자 설정 폴더를 찾을 수 없습니다")?
            .join(".config"),
    };
    Ok(base.join("neuzot-dial/desktop.json"))
}

pub fn load() -> Result<Profile> {
    load_from(&path()?)
}

fn load_from(path: &Path) -> Result<Profile> {
    let file = match File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Profile::default()),
        Err(e) => return Err(e).context("프로필 파일을 열 수 없습니다"),
    };
    ensure!(file.metadata()?.is_file(), "일반 프로필 파일이 아닙니다");
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_BYTES, "프로필이 너무 큽니다");
    let profile: Profile = serde_json::from_slice(&bytes).context("프로필 형식을 확인하세요")?;
    profile.validate()?;
    Ok(profile)
}

pub fn save(profile: &Profile) -> Result<()> {
    save_to(&path()?, profile)
}

fn save_to(path: &Path, profile: &Profile) -> Result<()> {
    profile.validate()?;
    let bytes = serde_json::to_vec_pretty(profile)?;
    ensure!(bytes.len() <= MAX_BYTES, "프로필이 너무 큽니다");
    let dir = path.parent().context("잘못된 프로필 경로입니다")?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    // A damaged or newer file must survive even if the editor started earlier.
    load_from(path).context("기존 프로필을 확인할 수 없어 저장하지 않았습니다")?;
    temp.persist(path)?;
    File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
