"""Exercise the extracted Linux release under a temporary home and stub systemd."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

PACKAGE = Path(sys.argv[1]).resolve()
APP = "neuzot-dial-desktop"


def verify_vendor_rule(profile, env):
    def generate(device):
        original = json.dumps({"device": device, "layers": [{"name": "기본"}]}).encode()
        profile.write_bytes(original)
        result = sp.run([sys.executable, PACKAGE / "vendor_rule.py"], cwd=profile.parent,
                        env=env, text=True, capture_output=True)
        assert profile.read_bytes() == original
        return result

    result = generate("02:00:00:ab:cd:ef")
    assert result.returncode == 0, result
    rule, = result.stdout.splitlines()
    assert 'SUBSYSTEM=="hidraw"' in rule and 'TAG+="uaccess"' in rule
    assert r'\nHID_NAME=Ulanzi Dial\n' in rule
    assert r'\nHID_UNIQ=02:00:00:AB:CD:EF\n' in rule
    assert rule.count("HID_UNIQ=") == 1
    for invalid in (None, "02:00:00:ab:cd", "00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff",
                    "02:00:00:ab:cd:**", '02:00:00:ab:cd:ef"\nTAG+="uaccess"'):
        result = generate(invalid)
        assert result.returncode != 0 and not result.stdout, result


def verify(root):
    home = root / "테스트 Home"
    config = root / "config"
    data = root / "data"
    binary = home / ".local/bin" / APP
    launcher = data / "applications" / (APP + ".desktop")
    unit = config / "systemd/user" / (APP + ".service")
    calls = root / "calls"
    systemctl = root / "systemctl"
    systemctl.write_text("""#!/bin/sh
echo "$*" >> "$CALLS"
if [ "$FAIL" = "early-exit" ] && [ "$2" = "is-active" ] && grep -q try-restart "$CALLS"; then
    exit 3
fi
[ "$2" != "$FAIL" ]
""")
    systemctl.chmod(0o755)
    env = dict(HOME=str(home), XDG_CONFIG_HOME=str(config), XDG_DATA_HOME=str(data),
               XDG_RUNTIME_DIR=str(root), CALLS=str(calls), PATH=f"{root}:/usr/bin")

    def install(success=True, fail=""):
        result = sp.run([sys.executable, PACKAGE / "install.py"], cwd=root,
                        env=dict(env, FAIL=fail), text=True, capture_output=True)
        assert (result.returncode == 0) == success, result

    install()
    assert binary.read_bytes() == (PACKAGE / APP).read_bytes()
    app, version = sp.check_output([binary, "--version"], env=env, text=True).split()
    assert app == APP
    assert f"{APP}-{version}-linux-x86_64.tar.gz" in (PACKAGE / "README.md").read_text()
    assert f'Exec="{binary}"' in launcher.read_text()
    assert (data / "icons/hicolor/scalable/apps" / (APP + ".svg")).is_file()
    assert (data / "doc" / APP / "THIRD-PARTY-NOTICES.txt").stat().st_size
    sp.run(["desktop-file-validate", launcher], check=True)
    assert not calls.exists() and not unit.exists()
    install()
    assert not calls.exists() and not (config / "neuzot-dial/desktop.json").exists()

    unit.parent.mkdir(parents=True)
    unit.write_text("unmanaged unit\n")
    install(False)
    assert unit.read_text() == "unmanaged unit\n" and not calls.exists()

    old = sp.check_output([PACKAGE / APP, "--print-service"], env=env)
    unit.write_bytes(old)
    binary.write_bytes(b"previous build")
    profile = config / "neuzot-dial/desktop.json"
    profile.parent.mkdir(parents=True)
    verify_vendor_rule(profile, env)
    profile.write_text("invalid profile")
    install(False)
    assert profile.read_text() == "invalid profile" and not calls.exists()
    profile.unlink()
    for failure in ("try-restart", "early-exit"):
        install(False, failure)
        assert binary.read_bytes() == b"previous build" and unit.read_bytes() == old
        assert calls.read_text().endswith(f"--user restart {APP}.service\n")
        calls.unlink()
    install()
    assert unit.read_bytes() == sp.check_output([binary, "--print-service"], env=env)
    active = f"--user is-active --quiet {APP}.service"
    assert calls.read_text().splitlines() == [
        active, "--user daemon-reload", f"--user try-restart {APP}.service", active
    ]
    calls.unlink()
    install()
    assert not calls.exists()
    unit.write_bytes(old)
    install(fail="is-active")
    assert calls.read_text().splitlines() == [active, "--user daemon-reload"]
    calls.unlink()
    binary.unlink()
    binary.symlink_to(unit)
    install(False)
    assert binary.is_symlink() and not calls.exists()


with tempfile.TemporaryDirectory() as folder:
    verify(Path(folder))
print("Package version, vendor rule, install, upgrade, rollback and file protection passed")
