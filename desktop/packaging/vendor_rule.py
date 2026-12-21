#!/usr/bin/env python3
"""Emit the optional udev rule for the selected Bluetooth D100H, without sudo."""
import json
import os
from pathlib import Path
import re
import sys


def rule(address):
    if (not isinstance(address, str)
            or not re.fullmatch(r"[0-9A-Fa-f]{2}(:[0-9A-Fa-f]{2}){5}", address)
            or address.upper() in ("00:00:00:00:00:00", "FF:FF:FF:FF:FF:FF")):
        raise ValueError("앱에서 D100H 한 대를 선택한 뒤 PC에 적용해 주세요.")
    return (
        'ACTION=="add|change", SUBSYSTEM=="hidraw", KERNEL=="hidraw*", '
        'SUBSYSTEMS=="hid", KERNELS=="0005:0000:0000.*|0005:FFF1:0082.*", '
        r'ATTRS{uevent}==ei"*\nHID_NAME=Ulanzi Dial\n*\nHID_UNIQ='
        + address.upper() + r'\n*", TAG+="uaccess", SYMLINK+="neuzot-dial/%k"'
    )


if __name__ == "__main__":
    if os.geteuid() == 0:
        sys.exit("현재 사용자의 프로필을 읽으므로 sudo 없이 실행하세요.")
    base = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
    try:
        data = json.loads((base / "neuzot-dial/desktop.json").read_bytes())
        print(rule(data.get("device")))
    except (OSError, ValueError, AttributeError) as error:
        sys.exit(f"전용 모드 규칙 생성 실패 · {error}")
