use std::{fs, process::Command};
fn isolated(dir: &tempfile::TempDir) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_neuzot-dial-desktop"));
    cmd.env("XDG_CONFIG_HOME", dir.path())
        .env("XDG_RUNTIME_DIR", dir.path());
    cmd
}
#[test]
fn daemon_without_a_selected_device_exits_before_discovery() {
    let temp = tempfile::tempdir().unwrap();
    assert!(isolated(&temp).arg("--daemon").status().unwrap().success());
    assert!(!temp.path().join("systemd").exists());
    let result = isolated(&temp).arg("--status").output().unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout).unwrap().contains("꺼짐"));
}

#[test]
fn bad_profiles_cannot_be_applied_or_replaced_by_default() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("neuzot-dial");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("desktop.json");
    fs::write(&path, b"broken").unwrap();
    for mode in ["--check-profile", "--daemon", "--stop"] {
        let output = isolated(&temp).arg(mode).output().unwrap();
        assert!(!output.status.success());
        assert!(!output.stderr.is_empty());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
    }
}

#[test]
fn ipc_check_does_not_report_ready_or_query_focus_when_locked() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::{UnixListener, UnixStream},
    };
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("mock");
    let listener = UnixListener::bind(&path).unwrap();
    let compositor = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        // The real compositor can return a valid app ID even during lock.
        if line == "focused\n" {
            stream.write_all(b"{\"app_id\":\"example\"}\n").unwrap();
        }
        line
    });
    let result = isolated(&temp)
        .env("NEUZOT_COMP_SOCK", &path)
        .arg("--check-ipc")
        .output()
        .unwrap();
    // If the CLI exited before opening IPC, unblock accept and fail the assertion.
    drop(UnixStream::connect(&path));
    assert_eq!(compositor.join().unwrap(), "hold-unlocked\n");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
}

#[test]
fn ipc_check_requires_one_uninterrupted_unlocked_interval() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::net::UnixListener,
    };
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("mock");
    let listener = UnixListener::bind(&path).unwrap();
    let compositor = std::thread::spawn(move || {
        let next_request = |expected: &str| {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            assert_eq!(line, expected);
            stream
        };
        let mut lease = next_request("hold-unlocked\n");
        lease.write_all(b"ok\n").unwrap();
        let mut focus = next_request("focused\n");
        drop(lease);
        focus.write_all(b"{\"app_id\":\"example\"}\n").unwrap();
    });
    let result = isolated(&temp)
        .env("NEUZOT_COMP_SOCK", path)
        .arg("--check-ipc")
        .output()
        .unwrap();
    compositor.join().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
}
