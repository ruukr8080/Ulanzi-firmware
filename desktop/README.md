# Neuzot Dial 데스크톱 키맵 편집기

Bluetooth로 Fedora에 직접 연결한 D100H를 위한 Rust 앱이다. 편집과 입력 시험은 장치가 없어도 된다. 실제 입력 변환은 사용자가 선택한 D100H 한 대에만 적용한다. 폰용 APK, LAN 연결 키, PC의 폰 수신기는 기존대로 사용할 수 있다.

## Fedora 45 x86_64에 설치

[Desktop 0.1.0 릴리스](https://github.com/ruukr8080/Ulanzi-firmware/releases/tag/desktop-v0.1.0)에서 `.tar.gz`와 `SHA256SUMS`를 같은 폴더에 받는다. 기존 편집 창은 저장 후 닫고 해당 폴더에서 일반 사용자로 실행한다.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf neuzot-dial-desktop-0.1.0-linux-x86_64.tar.gz &&
python3 neuzot-dial-desktop-0.1.0-linux-x86_64/install.py
```

앱 메뉴에서 **Neuzot Dial**을 실행한다. 터미널에서는 아래 예시의 `./build/neuzot-dial-desktop` 대신 `~/.local/bin/neuzot-dial-desktop`을 사용한다. 배포 파일은 glibc 2.43 이상이 필요하다. [설치 환경과 제거 방법](packaging/README.md)을 참고한다.

설치기는 기존 프로필과 자동 시작 여부를 유지한다. 이 앱이 만든 서비스가 있으면 실행 경로를 설치 위치로 옮기고 실행 중일 때만 재시작한다. 처음 설치한 경우 장치 선택과 **PC에 적용**을 마쳐야 서비스가 시작된다.

## 소스에서 빌드와 실행

저장소 루트에서 다음 두 명령을 실행한다. Rust/Cargo, Python 3, Wayland와 OpenGL이 필요하다. 파일 선택에는 Zenity를 사용한다. 한글은 fontconfig에서 IBM Plex Sans KR, Noto Sans CJK KR 등을 찾는다.

```sh
./desktop/build.sh
./build/neuzot-dial-desktop
```

빌드 스크립트는 Cargo에서 지정한 출력 경로를 확인해 실행 파일을 위 위치로 복사한다. 서비스가 이 파일의 절대 경로를 기억하므로 설치 경로를 옮긴 경우 새 위치에서 다시 적용한다.

배포 파일은 GNU/Linux x86_64에서 `./desktop/package.sh`로 만든다. Rust, Python 3, GNU tar, gzip, coreutils와 desktop-file-utils가 필요하다. 빌드 경로를 치환하고 의존성 고지를 생성한 뒤 임시 사용자 환경에서 설치와 복구를 검사한다. 결과물은 `build/dist/`의 압축 파일과 `SHA256SUMS`다.

이전 버전에서 업데이트할 때는 편집 중인 변경을 저장하고 창을 닫은 뒤 빌드한다. PC 제어를 사용 중이었다면 빌드 후 `systemctl --user try-restart neuzot-dial-desktop.service`로 입력 서비스도 한 번 갱신한다. 구버전 서비스는 사이드 버튼과 마우스 보조 키 조합이 들어간 새 프로필을 읽을 수 없다.

## 다이얼을 스크롤로 쓰기

1. **브라우저**에서 시계 방향을 선택하고 **양방향 스크롤로 지정**을 누른다. 다른 앱에서도 같은 레이어를 유지하려면 **고정**을 누른다. 모든 레이어에 기본으로 적용하려면 **기본**에서 지정한다.
2. 버튼이나 **레이어 비교**의 셀을 고른 뒤 동작을 누른다. 동작을 셀이나 버튼으로 끌어도 된다. **사용자 단축키**에서 키보드나 마우스 동작을 조합할 수 있다. **앱 실행 지정**은 이 PC에서 선택한 실행 파일을 인자 없이 실행한다.
3. **입력 시험**에서 장치 그림을 눌러 편집안을 확인한다. 이 시험은 모의 입력으로 동작 판정만 수행한다. 실제 다이얼을 돌리면 현재 PC에 적용된 설정 또는 원래 장치 동작이 작동할 수 있다.
4. **D100H · 장치 선택**에서 Bluetooth 장치 주소를 확인한다. 필요하면 **장치가 보내는 원래 신호 편집**을 펼쳐 수정하고 **편집안에 반영**을 누른다. 조작 신호의 초기값은 음량 증가·감소, 음소거와 폰에서 관찰한 버튼 1~7의 Ctrl+C, Ctrl+V, 이전 곡, 재생, 다음 곡, Ctrl+Y, Ctrl+Z다. 현재 장치의 설정을 읽어 온 값은 아니다.
5. **PC에 적용** 또는 Ctrl+S로 저장한다. 하단에 **PC 적용 중**과 현재 레이어가 표시되는지 확인한다. 장치를 선택하지 않았다면 프로필만 저장한다. 적용하기 전에는 Ctrl+Z로 편집을 되돌릴 수 있다.
6. 중지하려면 장치 설정에서 **선택 해제**를 고른 뒤 편집안에 반영하고 PC에 적용한다. 터미널에서 `./build/neuzot-dial-desktop --stop`을 실행해도 된다. 저장된 레이어와 동작은 유지한다.

### 마우스 단축키

버튼이나 회전 방향을 고르고 **＋ 사용자 단축키 → 마우스**에서 왼쪽·오른쪽·가운데 클릭, 휠 위·아래, 사이드 버튼 1~4 중 하나를 선택한다. 단독으로 쓰거나 Ctrl, Alt, Shift, Super를 함께 지정할 수 있다. **이 조합 지정**을 누른 뒤 **PC에 적용**으로 저장한다. 보조 키가 필요 없으면 **동작 보관함 → 마우스**에서도 바로 지정할 수 있다.

브라우저 확대·축소에는 시계 방향에 **Ctrl+휠 위**, 반시계 방향에 **Ctrl+휠 아래**를 지정한다. 사이드 버튼 1~4는 Linux에서 순서대로 `BTN_SIDE`, `BTN_EXTRA`, `BTN_FORWARD`, `BTN_BACK`으로 보낸다. 각 버튼에 반응하는 동작은 대상 앱의 설정에 따라 달라진다.

### 레이어와 조작 판정

**앱 전환**에서 레이어 이름과 앱 ID를 편집하고 레이어를 추가한다. 초기 앱 규칙은 Firefox와 Chromium 계열, VS Code, Spotify다. Neuzot의 포커스 앱 ID로 자동 전환한다. 수동 선택은 같은 앱에 머무는 동안 유지하고 미등록 앱으로 이동하면 기본 레이어로 돌아간다. **고정**을 켜면 자동 전환을 멈춘다.

미지정 동작은 기본 레이어를 상속한다. 직접 지정하면 같은 값이라도 나중에 기본값이 바뀔 때 따라가지 않는다. **입력 무시**는 출력하지 않고 **장치 신호 그대로**는 원래 신호를 한 번 보낸다. 같은 장치 신호를 여러 조작에 연결하면 그 신호에서 버튼별 변환은 중단된다.

한 번 누르기만 지정하면 즉시 처리한다. 두 번 누르기는 첫 해제 후 300ms 미만, 길게 누르기는 500ms 이상이다. 누른 채 회전에 지정한 동작이 임시 레이어보다 우선한다. 둘 중 하나로 다른 입력을 처리했다면 놓을 때 단독 누름은 생략한다. 연결이 끊기면 보류 중인 입력과 임시 레이어를 취소한다.

기본 레이어에서 지정한 임시 레이어도 상속된다. 브라우저에서만 임시 레이어를 끄려면 해당 버튼에서 **임시 레이어 해제**를 선택한다. **임시 기본값 상속**을 고르면 다시 기본 레이어를 따른다. 다른 앱으로 이동하면 이전 앱에서 기다리던 단독 누름과 긴 누름은 취소한다.

### Studio와 장치 검토

**가져오기**에서 Studio 버전 2의 `.ulanziDeckProfile` 파일을 연다. 새 레이어가 기본이며, 병합하려면 대상과 변경 전후를 보고 가져올 행만 체크한다. 좌표 대응이 불확실한 버튼, Windows 단축키, 순서가 불명확한 조합과 플러그인은 직접 검토한다. 가져온 파일의 프로그램이나 명령은 실행하지 않는다. **D100H에 쓰기**는 PC에 저장한 설정을 기준으로 후보와 신호 중복을 보여 주는 검토 화면이다. 기기 내부 설정을 읽거나 쓰지 않는다.

## 실제 입력과 로그인 서비스

Neuzot의 systemd 사용자 세션과 선택한 D100H의 키보드·마우스 evdev 읽기 권한 및 `/dev/uinput` 쓰기 권한이 필요하다. 앱을 root로 실행할 필요는 없다. 입력 목록에서 같은 Bluetooth 주소를 가진 `Ulanzi Dial Keyboard`와 `Ulanzi Dial Mouse`가 모두 확인돼야 한다. 연결과 페어링은 Fedora의 Bluetooth 설정에서 처리한다.

PC에 적용할 때 선택한 장치가 있으면 `neuzot-dial-desktop.service`를 활성화한다. 이 서비스가 창을 닫은 뒤에도 입력을 처리하고 다음 Neuzot 로그인 때 다시 시작한다. 꺼진 장치는 같은 주소로 돌아올 때까지 기다린다. 변환에 실패하면 독점을 풀고 재시도한다. 장치 선택을 해제해 적용하면 서비스와 자동 시작을 해제한다.

- 프로필은 `$XDG_CONFIG_HOME/neuzot-dial/desktop.json`에 저장한다. 기본 위치는 `~/.config/neuzot-dial/desktop.json`이다. 입력 이력과 창 제목은 기록하지 않는다.
- `D100H 독점 실패`가 보이면 기존 xremap이 이 장치의 키보드를 처리하는지 확인한다. 함께 쓰려면 xremap의 실행 옵션에서 `--ignore "Ulanzi Dial Keyboard"`로 해당 키보드를 제외한다. 가상 출력까지 다시 매핑된다면 `--ignore "Neuzot Dial Keyboard"`도 추가한다. 이 옵션은 같은 이름의 모든 장치에 영향을 준다. 편집기가 다른 입력 서비스나 그 설정을 변경하지는 않는다.
- PC 제어에는 Neuzot의 `hold-unlocked` 지원이 필요하다. 화면 잠금 또는 IPC 연결 단절로 잠금 해제 상태를 확인할 수 없으면 입력 변환을 중지하고 다시 연결할 때까지 기다린다. 원래 D100H 신호는 시스템에서 처리할 수 있다.
- Neuzot 창 동작은 최대화 전환과 좌우 타일 교환이다. 작업공간은 이전·다음 또는 1~9번으로 이동한다.

```sh
./build/neuzot-dial-desktop --devices
./build/neuzot-dial-desktop --status
./build/neuzot-dial-desktop --check-profile
./build/neuzot-dial-desktop --check-ipc
./build/neuzot-dial-desktop --inspect-studio layer1.ulanziDeckProfile
```

## 검증

[검증 기록과 실기 확인 항목](../docs/desktop-validation.md)에 이번 빌드의 결과와 GUI 캡처 방법을 정리했다.

```sh
cd desktop
cargo fmt --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo test --locked
```

테스트는 합성 입력과 임시 설정, 모의 IPC, 격리한 사용자 서비스 명령을 사용한다. 실제 D100H에서는 [실기 시험 절차](../docs/desktop-keymap-mvp.md)에 따라 회전 한 칸에 스크롤만 한 번 실행되는지, 일반 키보드의 음량 키는 정상인지, 버튼별 눌림과 해제 및 누른 채 회전이 구분되는지 확인해야 한다. 창 닫기, 재연결과 재로그인 후의 동작도 별도 확인 대상이다.
