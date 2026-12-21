use super::*;
use crate::model::Action;
use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::Path,
};

#[test]
fn xdg_path_requires_an_absolute_base() {
    let home = Some(Path::new("/home/test"));
    assert_eq!(
        path_for(Some(Path::new("/config")), home).unwrap(),
        Path::new("/config/neuzot-dial/desktop.json")
    );
    for xdg in [None, Some(Path::new("")), Some(Path::new("relative"))] {
        assert_eq!(
            path_for(xdg, home).unwrap(),
            Path::new("/home/test/.config/neuzot-dial/desktop.json")
        );
    }
    assert!(path_for(None, None).is_err());
    assert!(path_for(None, Some(Path::new("."))).is_err());
}

#[test]
fn missing_file_uses_disabled_defaults_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("desktop.json");
    let profile = load_from(&file).unwrap();
    assert_eq!(profile, Profile::default());
    assert!(profile.device.is_none());
    assert!(!file.exists());
}

#[test]
fn saving_replaces_the_file_atomically_and_privately() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("neuzot-dial/desktop.json");
    let mut p = Profile::default();
    save_to(&file, &p).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    let old = dir.path().join("previous");
    fs::hard_link(&file, &old).unwrap();
    p.layers[1].bindings.insert("ccw".into(), Action::Wheel(-1));
    p.layers[1].bindings.insert("b3".into(), Action::Pass);
    p.layers[1]
        .bindings
        .insert("tap-long".into(), Action::Ignore);
    save_to(&file, &p).unwrap();
    assert_eq!(load_from(&file).unwrap(), p);
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(load_from(&old).unwrap(), Profile::default());
}

#[test]
fn invalid_or_future_profiles_are_never_silently_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("desktop.json");
    let good = Profile::default();
    let future = Profile {
        version: 99,
        ..good.clone()
    };
    for source in [b"{".to_vec(), serde_json::to_vec(&future).unwrap()] {
        fs::write(&file, &source).unwrap();
        assert!(load_from(&file).is_err());
        assert!(save_to(&file, &good).is_err());
        assert_eq!(fs::read(&file).unwrap(), source);
    }
    fs::write(&file, serde_json::to_vec(&good).unwrap()).unwrap();
    assert!(save_to(&file, &future).is_err());
    assert_eq!(load_from(&file).unwrap(), good);
}

#[test]
fn dangling_symlink_does_not_count_as_first_run() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("desktop.json");
    symlink("absent", &file).unwrap();
    assert!(load_from(&file).is_err());
    assert!(save_to(&file, &Profile::default()).is_err());
    assert!(file.is_symlink());
}

#[test]
fn oversized_profile_cannot_replace_or_be_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("desktop.json");
    let mut p = Profile::default();
    p.layers[0].apps = (0..10_000).map(|i| format!("{i:0220}")).collect();
    assert!(save_to(&file, &p).is_err());
    assert!(!file.exists());
    fs::write(&file, serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(load_from(&file).is_err());
    assert!(save_to(&file, &Profile::default()).is_err());
}
