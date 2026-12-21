# Neuzot Dial Desktop 0.1.1

Fedora 45 x86_64에서 Bluetooth로 연결한 Ulanzi D100H의 키맵을 편집하는 Neuzot용 앱입니다. Android 앱이나 수신기 없이 쓸 수 있습니다. D100H 내부 설정은 변경하지 않습니다.

## 설치

Fedora 45에서 빌드한 실행 파일은 glibc 2.43 이상, Wayland와 OpenGL을 사용합니다. 설치에 Python 3, 파일 선택에 Zenity, 한글 표시에 fontconfig와 한글 글꼴이 필요합니다. 실제 입력 변환에는 Neuzot의 `hold-unlocked` IPC, systemd 사용자 세션, 선택한 키보드·마우스의 evdev 읽기 권한과 `/dev/uinput` 쓰기 권한이 필요합니다.

기존 편집 창이 열려 있다면 변경 사항을 저장하고 닫아 주세요. GitHub 릴리스의 두 파일을 같은 폴더에 내려받은 뒤 그 폴더에서 일반 사용자로 실행하세요.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf neuzot-dial-desktop-0.1.1-linux-x86_64.tar.gz &&
python3 neuzot-dial-desktop-0.1.1-linux-x86_64/install.py
```

실행 파일은 `~/.local/bin/neuzot-dial-desktop`에 설치됩니다. 기존에 사용하던 앱 생성 서비스는 새 경로를 사용하고 실행 중이라면 재시작합니다. 새로 설치하면 **PC에 적용**하기 전까지 입력 서비스가 켜지지 않습니다.

## 사용

1. Fedora의 Bluetooth 설정에서 D100H를 연결한 뒤 앱 메뉴에서 **Neuzot Dial**을 엽니다.
2. **기본** 레이어에서 시계 방향을 선택하고 **양방향 스크롤로 지정**을 누릅니다. 앱별 레이어에서 따로 지정한 동작이 우선합니다.
3. **D100H · 장치 선택**에서 사용할 장치를 확인하고 **PC에 적용**을 누릅니다. **PC 적용 중**이 표시되면 창을 닫아도 설정이 유지됩니다. 다음 Neuzot 로그인 때 자동 시작합니다.

다른 매핑 도구가 같은 장치를 독점하면 제어할 수 없습니다. [사용 설명서](https://github.com/ruukr8080/Ulanzi-firmware/blob/desktop-v0.1.1/desktop/README.md)에서 권한, xremap 충돌 해결 방법과 Studio 가져오기 절차를 확인하세요. 터미널에서는 `~/.local/bin/neuzot-dial-desktop --status`로 상태를 확인합니다.

## 다이얼 누른 채 회전

이 조작에는 D100H 전용 모드가 필요합니다. 설치기는 이 권한을 자동으로 부여하지 않습니다. 앱에서 장치를 선택해 **PC에 적용**한 뒤, 압축을 푼 `neuzot-dial-desktop-0.1.1-linux-x86_64` 폴더 안에서 아래 명령을 한 번 실행하세요.

이 규칙은 활성 로컬 사용자에게 선택한 D100H 한 대의 hidraw 포트 읽기·쓰기 권한을 줍니다. 같은 이름의 기존 규칙을 교체합니다. 규칙 파일에는 Bluetooth 주소가 있으므로 공개하지 마세요.

```sh
(
  set -eu
  rule=$(mktemp)
  trap 'rm -f -- "$rule"' EXIT
  python3 vendor_rule.py > "$rule"
  sudo install -o root -g root -m 0600 "$rule" /etc/udev/rules.d/72-neuzot-dial.rules
  sudo udevadm control --reload-rules
)
```

D100H를 다시 연결하고 하단에 **D100H 전용 모드**가 표시되는지 확인하세요. 일반 회전은 기존 설정을 사용합니다. **다이얼 누름**에서 누른 채 시계 방향과 반시계 방향을 따로 지정한 뒤 **PC에 적용**을 누르세요. 이 앱은 연결 유지 신호만 전송합니다.

## 제거

전용 모드를 설정했다면 해당 규칙을 `sudo rm /etc/udev/rules.d/72-neuzot-dial.rules`로 제거하고 `sudo udevadm control --reload-rules`를 실행한 뒤 장치를 재연결하세요.

편집 창을 닫고 아래 명령을 실행합니다. 첫 명령이 실패하면 서비스를 확인한 뒤 진행하세요. 장치 선택은 해제되며 레이어와 키맵은 사용자 설정에 남습니다.

```sh
~/.local/bin/neuzot-dial-desktop --stop &&
data="${XDG_DATA_HOME:-$HOME/.local/share}" &&
rm -f ~/.local/bin/neuzot-dial-desktop \
  "$data/applications/neuzot-dial-desktop.desktop" \
  "$data/icons/hicolor/scalable/apps/neuzot-dial-desktop.svg" \
  "$data/doc/neuzot-dial-desktop/README.md" \
  "$data/doc/neuzot-dial-desktop/THIRD-PARTY-NOTICES.txt"
```

의존성 및 내장 글꼴에 대한 고지는 동봉된 `THIRD-PARTY-NOTICES.txt`에 있습니다.
