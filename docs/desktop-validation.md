# 데스크톱 편집기 0.1.0 검증 기록

2026-12-22 · Fedora / Neuzot Wayland · [설계 범위](desktop-keymap-mvp.md) · [실행 방법](../desktop/README.md)

기본 빌드와 전체 기능 빌드에서 각각 테스트 112건을 통과했다. 서식 검사, 경고를 오류로 처리한 Clippy 검사와 릴리스 빌드도 통과했다.

## 이 PC에서 확인한 항목

| 항목 | 관측한 결과 |
| --- | --- |
| 네이티브 창 | 릴리스 실행 파일이 Neuzot에 `neuzot-dial-desktop`으로 표시됐다. 편집기만 열었을 때 프로필과 자동 시작 파일이 생성되지 않았다. |
| 화면 | 기기 배치, 레이어 비교, 임시 레이어 설정, 밝은 테마, 사용자 단축키, 모의 입력 시험, Studio 가져오기, 장치 쓰기 검토를 Wayland에서 캡처해 확인했다. |
| 편집 동작 | egui 모의 입력으로 클릭·드래그 배정, 실행 취소, 비교 전환과 시험 복귀를 확인했다. 실제 PC 동작은 출력하지 않았다. |
| 장치 발견 | Bluetooth 키보드와 마우스의 주소가 같은 Ulanzi Dial 한 쌍을 발견했다. 주소와 이벤트 번호는 기록하지 않았다. |
| Neuzot | 실행 중인 세션에서 `hold-unlocked` 승인과 `focused` 앱 ID 응답을 확인했다. 창 제어나 작업공간 이동은 실행하지 않았다. |
| Studio | 사용자 원본 한 페이지의 16개 항목 중 휠 위·아래와 다이얼 누름 Space를 후보로 제시했다. 나머지 13개는 입력 위치나 동작을 확인할 때까지 보류했다. |
| 설정과 서비스 | 임시 사용자 설정에 Studio 후보 3개를 새 레이어로 저장하고 다시 읽었다. 첫 회전이 휠로 판정됐고 이전 창의 덮어쓰기는 거부됐다. 생성한 유닛을 `systemd-analyze --user verify`로 검사했다. 서비스 등록·해제는 가짜 systemctl로 격리했다. |
| 잠금 전환 | 임시 프로필과 모의 Neuzot 소켓으로 잠금 → 해제 → 재잠금을 재현했다. 해제 응답을 받은 경우에만 합성 주소의 장치를 찾았다. 실제 잠금과 장치 동작은 별도 확인 대상이다. |
| 기존 폰 경로 | 수신기 테스트 10건, JVM·QR·LAN 연동 검사와 Android APK 빌드 및 v3 서명 검증을 통과했다. 폰 설치나 기기 시험은 수행하지 않았다. |

### 검사 재현

저장소 루트에서 실행한다. Android 빌드 도구는 [기존 빌드 절차](../README.md)를 따른다.

```sh
(cd desktop && cargo fmt --check && cargo clippy --locked --all-features --all-targets -- -D warnings && cargo test --locked && cargo test --locked --all-features)
./desktop/build.sh
./build/neuzot-dial-desktop --check-ipc
./build/neuzot-dial-desktop --devices
cargo test --locked
python3 tests/integration.py
bash build.sh
```

화면 확인용 빌드는 `cd desktop && cargo run --locked --features gui-check`로 실행한다. 실행 전에 `DIAL_CAPTURE`에 저장할 PNG 경로를 지정하면 앱 창 한 장만 저장하고 닫는다. `DIAL_VIEW`에 `device`, `matrix`, `layers`, `light`, `shortcut`, `trial`, `review`, `studio` 중 하나를 지정한다. Studio 화면은 `DIAL_STUDIO_PATH`에 로컬 파일 경로도 지정한다. 개인 설정이 포함되지 않도록 빈 임시 디렉터리를 `XDG_CONFIG_HOME`으로 사용한다. 일반 릴리스에는 캡처 기능이 없다.

## 실기에서 남은 확인

실제 세션의 키맵, xremap 설정과 자동 시작 항목은 변경하지 않았다. D100H 내부 쓰기는 지원하지 않는다. 아래는 **실기 미검증** 항목이다.

1. 선택한 D100H의 원래 신호가 초기값과 맞는지 확인한다. 창 하단의 장치 독점이나 가상 입력 권한 오류를 먼저 확인한다.
2. 브라우저에서 양방향 스크롤을 지정한다. 한 칸에 스크롤이 한 번 실행되고 음량은 그대로여야 한다. 일반 키보드의 음량 키는 정상 작동해야 한다.
3. 다이얼과 버튼 7개의 눌림·해제가 각각 들어오는지 확인한다. 두 번, 길게, 누른 채 회전과 임시 레이어의 첫 회전을 따로 확인한다.
4. 임시 레이어를 쓴 채 Bluetooth를 끊고 다시 연결한다. 놓친 키나 지연 동작이 뒤늦게 실행되지 않아야 한다. 화면 잠금과 해제, 편집기 닫기, 재로그인도 각각 시험한다.
5. 테스트용 창에서 단축키와 미디어, 앱 실행, 창 배치와 작업공간 이동 결과를 눈으로 확인한다. 앱을 바꾸는 동안 이전 앱에 예약된 단축키가 새 창에 전달되지 않아야 한다.
