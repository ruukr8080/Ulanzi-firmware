import hashlib
import hmac
import os
from pathlib import Path
import socket
import subprocess as sp
import tempfile
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]
os.chdir(root)
manifest = ET.parse("android/AndroidManifest.xml").getroot()
package = manifest.attrib["package"]
version_code = int(manifest.attrib["{http://schemas.android.com/apk/res/android}versionCode"])
assert package == "org.neuzot.dial"
assert version_code > 6

java = Path(os.environ.get("JAVA_HOME", root / ".tools/jdk")) / "bin"
target = root / "build/cargo"
sp.run(["cargo", "build", "--locked", "--target-dir", target], check=True)
binary = target / "debug/neuzot-dial"

sp.run(["bash","zxing.sh"],check=True)
with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    key = folder / "pair.key"
    log = folder / "calls"
    sp.run([binary, "init", key], check=True)
    assert key.stat().st_mode & 0o777 == 0o600
    assert sp.run([binary, "init", key], capture_output=True).returncode != 0
    # Neither loopback nor a missing interface may fall back to another LAN.
    for interface in ["lo", "no-such-dial-if"]:
        proc = sp.Popen([binary, "check-lan", interface, key], stdout=sp.PIPE, stderr=sp.PIPE)
        try:
            proc.wait(timeout=0.7)
            raise AssertionError("receiver did not wait for a private address")
        except sp.TimeoutExpired:
            pass
        finally:
            proc.terminate()
            assert proc.communicate(timeout=3) == (b"", b"")
    sp.run([java / "javac", "-cp", ".tools/zxing.jar", "-d", folder, "android/DialRegistry.java", "android/Mapping.java", "android/LockedKeys.java", "android/TransferStatus.java",
            "android/Wire.java", "android/Pairing.java", "pc/ShowQR.java",
            "android/ControlPolicy.java", "tests/PolicyProbe.java",
            "android/Startup.java", "tests/StartupProbe.java",
            "android/ProfileStore.java", "tests/ProfileProbe.java",
            "android/KeyRouter.java", "tests/RouterProbe.java",
            "android/Controller.java", "android/Sender.java", "tests/ControllerProbe.java",
            "android/CandidateSet.java", "android/NetworkVisit.java", "tests/DiscoveryProbe.java",
            "tests/DialProbe.java", "tests/QRProbe.java", "tests/Probe.java"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.DialProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.PolicyProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.StartupProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.ProfileProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.RouterProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.ControllerProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.DiscoveryProbe"], check=True)
    sp.run([java / "java", "-ea", "-cp", f"{folder}:.tools/zxing.jar",
            "org.neuzot.dial.QRProbe","192.168.1.7",key], check=True)
    for name in ["neuzot-drawer", "neuzot-d100h"]:
        stub = folder / name
        stub.write_text('#!/bin/sh\necho "${0##*/} $*" >> "$LOG"\n')
        stub.chmod(0o700)
    for mode, status in [("check", "2"), ("run", "1")]:
        env = dict(os.environ, PATH=tmp + ":/usr/bin", LOG=str(log))
        proc = sp.Popen([binary, mode, "127.0.0.1:0", key], stdout=sp.PIPE, env=env, text=True)
        try:
            port = int(proc.stdout.readline().strip().split(":")[-1])
            sp.run([java / "java", "-ea", "-cp", folder, "org.neuzot.dial.Probe",
                    key, str(port), status], check=True, timeout=15)
            if mode == "check":
                assert not log.exists()
                continue
            def exchange(action, replay=None):
                with socket.create_connection(("127.0.0.1", port), timeout=3) as sock:
                    reader = sock.makefile("rb")
                    hello = reader.read(64)
                    body = b"ND1" + hello[:32] + bytes([1, action])
                    frame = replay or bytes([action]) + hmac.digest(
                        bytes.fromhex(key.read_text()), body, hashlib.sha256)
                    sock.sendall(frame)
                    return frame, reader.read(33)
            valid, reply = exchange(1)
            assert len(reply) == 33
            assert exchange(1, valid)[1] == b""
            assert exchange(255)[1] == b""
            assert log.read_text().splitlines() == [
                "neuzot-drawer ipc volume up", "neuzot-drawer ipc volume down",
                "neuzot-drawer ipc volume mute", "neuzot-d100h previous",
                "neuzot-d100h play-pause", "neuzot-d100h next",
                "neuzot-drawer ipc volume up"]
        finally:
            proc.terminate()
            proc.wait(timeout=3)
print("OK: device filters, 10 slots, collisions, Java/Rust TCP, dry run, command arguments, authentication, replay, unknown action")
