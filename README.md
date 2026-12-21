# Ulanzi-firmware · Neuzot Dial

Ulanzi D100H의 다이얼과 버튼 7개로 Neuzot PC를 제어한다. Bluetooth가 있는 PC에는 **데스크톱 앱**을 설치한다. 폰을 거쳐 LAN으로 제어하려면 [Android 중계 앱과 Rust 수신기](#android-중계-앱-020)를 사용한다.

## Neuzot Dial Desktop 0.1.1

[릴리스 노트](https://github.com/ruukr8080/Ulanzi-firmware/releases/tag/desktop-v0.1.1) · [Fedora x86_64 패키지](https://github.com/ruukr8080/Ulanzi-firmware/releases/download/desktop-v0.1.1/neuzot-dial-desktop-0.1.1-linux-x86_64.tar.gz) · [SHA256SUMS](https://github.com/ruukr8080/Ulanzi-firmware/releases/download/desktop-v0.1.1/SHA256SUMS) · [설치와 키맵 편집](desktop/README.md)

**그냥 돌리면 스크롤, 누르고 돌리면 작업공간 전환.** 0.1.1에서는 D100H 전용 모드로 두 조작을 구분한다. [누른 채 돌려도 스크롤만 되던 문제](https://github.com/ruukr8080/Ulanzi-firmware/issues/3)를 해결했다.

![Neuzot Dial 편집기에서 휠 위, 휠 아래, 다음 작업공간, 이전 작업공간을 차례로 선택한 화면](docs/images/dial-mappings.gif)

위 GIF는 예시 프로필을 연 실제 편집기 화면 네 장을 이어 붙였다. 다음과 같이 방향별로 다른 동작을 지정할 수 있다.

| 조작 | 시계 방향 | 반시계 방향 |
| --- | --- | --- |
| 일반 회전 | 휠 위 | 휠 아래 |
| 가운데를 누른 채 회전 | 다음 작업공간 | 이전 작업공간 |

### 설치와 업데이트

Fedora 45 x86_64에서 빌드했다. glibc 2.43 이상과 Neuzot Wayland 세션이 필요하다. 편집 창이 열려 있다면 저장 후 닫는다. 위의 패키지와 `SHA256SUMS`를 같은 폴더에 내려받고 그 폴더에서 일반 사용자로 실행한다.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf neuzot-dial-desktop-0.1.1-linux-x86_64.tar.gz &&
python3 neuzot-dial-desktop-0.1.1-linux-x86_64/install.py
```

1. Fedora에서 D100H를 Bluetooth로 연결하고 앱 메뉴에서 **Neuzot Dial**을 연다.
2. **D100H · 장치 선택**에서 한 대를 선택한다. **기본** 레이어에서 **양방향 스크롤로 지정**을 누르고 **PC에 적용**한다.
3. 누른 채 회전도 사용하려면 [선택한 장치의 전용 포트 권한](desktop/packaging/README.md#다이얼-누른-채-회전)을 한 번 설정한다. 앱 하단에 **D100H 전용 모드**가 표시되면 **다이얼 누름**에서 방향별 동작을 지정하고 다시 **PC에 적용**한다.

업데이트하면 기존 키맵과 자동 시작 설정이 유지된다. 설치기는 전용 포트 권한을 자동으로 추가하지 않는다. 모든 매핑은 PC에 저장하며 D100H 내부 설정은 변경하지 않는다.

### 키맵 편집 화면

| 레이어 비교 | 마우스 단축키 |
| --- | --- |
| [![기본·브라우저·코드·음악 레이어 비교](docs/images/layer-comparison.png)](docs/images/layer-comparison.png) | [![브라우저의 시계 방향 회전에 Ctrl과 휠 위를 함께 지정하는 화면](docs/images/mouse-shortcut.png)](docs/images/mouse-shortcut.png) |
| 앱별로 바꾼 동작과 기본값을 상속한 동작을 한눈에 확인한다. | 클릭, 휠, 사이드 버튼 1~4에 보조 키를 조합한다. |

[Studio 프로필 가져오기](desktop/README.md#studio와-장치-검토) · [입력 권한과 서비스 문제 해결](desktop/README.md#실제-입력과-로그인-서비스) · [실기 검증 기록](docs/desktop-validation.md)

## Android 중계 앱 0.2.0

Ulanzi D100H → Bluetooth → Android 중계 앱 → LAN → Linux PC의 Rust 수신기

폰과 Bluetooth로 연결한 Ulanzi D100H로 같은 LAN의 Neuzot PC 한 대를 제어하는 Android 10 이상 테스트 앱이다. **Z Flip5 접힘 중 제어와 펼친 후 복구는 모두 미검증**이다. [검증 기록](docs/mvp-validation.md)에서 항목별 상태를 확인할 수 있다.

### 설치와 다이얼 등록

1. 아래 빌드 절차로 만든 `build/neuzot-dial-debug.apk`를 설치한다. 이 버전의 보관본은 `build/neuzot-dial-0.2.0.apk`다. 0.1.5에서 업데이트할 때는 기존 앱과 데이터를 지우지 말고 같은 서명의 APK를 사용한다.
2. **권한과 절전**에서 접근성의 **Neuzot Dial 다이얼 제어**를 켠다. 0.1.5에서 회전 진단에 쓰던 서비스가 이제 PC 제어에 필요하다. Android가 다른 장치의 키도 전달할 수 있다. 폰 자체 키와 다른 장치, 미등록 키는 통과시킨다. 입력 등록 중에는 선택 장치의 새 신호를 받을 수 있다.
3. **외부 장치 선택**에서 D100H를 선택한다. 업데이트했다면 기존 10칸의 등록과 동작을 먼저 확인한다. 같은 식별자의 장치가 여러 개면 하나만 연결하고 다시 선택한다.
4. 왼쪽에서 시계 방향, 반시계 방향, 누름, 버튼 1~7을 하나씩 누르고 해당 조작을 한 번 한다. 다시 누르면 등록 취소, 길게 누르면 삭제한다. 중복 신호는 기존 등록을 유지한다. 오른쪽에서 동작을 고른다. 처음에는 음량 증가·감소·음소거만 활성화된다.

새 권한은 네트워크 상태 확인과 앱 자체 승인 알림에 사용한다. **승인 알림 설정**에서 알림을 켜거나 앱 안에서 승인한다. 다른 앱의 알림 접근은 필요 없다. 카메라는 QR 스캔에만 사용한다. 절전 중 끊김이 잦으면 배터리 최적화 설정을 확인한다. 전송할 때만 일시적으로 CPU 잠금을 요청한다.

### PC에서 모의 실행

아래 빌드 절차로 수신기를 먼저 만든다. `ip -4 -brief address`에서 폰과 같은 LAN에 연결된 인터페이스 이름과 사설 IPv4를 찾는다. 예시의 `wlp2s0`와 `192.168.1.10`을 바꾼다. 지정 인터페이스가 동작 중이고 사설 IPv4가 정확히 하나일 때 수신을 시작한다. 조건이 맞지 않으면 기다린다.

```bash
mkdir -p ~/.config/neuzot-dial
key=~/.config/neuzot-dial/phone.key
# 키가 없을 때만 최초 한 번 생성한다.
test -e "$key" || ./build/neuzot-dial init "$key"
./build/neuzot-dial check-lan wlp2s0 "$key"
```

1. PC 터미널에 수신 주소가 보이면 다른 터미널에서 `./pair.sh 192.168.1.10`을 실행한다. 다른 키 파일은 두 번째 인자로 지정한다. QR 창은 5분 뒤 닫혀도 키는 유효하다. QR과 키를 공유하지 않는다.
2. 앱의 **PC QR 코드 스캔**으로 읽거나 내부 IPv4와 **새 PC 키 직접 입력**으로 64자리 키를 입력한다. 동작 없이 인증한 뒤 **PC 인증 완료**에서 이름을 정하고 **저장**한다. 연결 키는 Android Keystore에 저장한다. 여러 PC를 등록할 수 있으며 새 PC는 자동 연결로 선택된다.
3. **PC 전송 시작**을 누르고 인증 후 다이얼을 돌린다. 터미널의 `dry-run`과 앱의 **모의 실행**을 확인한다. **즉시 중지** 후 PC에서 Ctrl+C로 수신기를 끝낸다.
4. 실제 제어는 첫 터미널에서 `./build/neuzot-dial run-lan wlp2s0 "$key"`로 시작하고 앱에서 다시 전송을 켠다. 고정 주소만 필요하면 `check` 또는 `run`에 인터페이스 대신 `192.168.1.10:39170`을 준다. 이 경우 자동 주소 변경과 서비스 공지는 없다.

수신기는 일반 사용자 세션의 PATH에서 GNU timeout과 다음 두 도구를 사용한다.

- 1~3은 `neuzot-drawer ipc volume` 뒤에 up, down, mute 중 하나를 전달한다.
- 4~6은 기존 Neuzot의 `neuzot-d100h`에 previous, play-pause, next 중 하나를 전달한다. MPRIS 플레이어가 필요하다.

### 승인과 중지

- **자동 연결**은 전송을 켜면 선택한 PC를 인증한다. **요청 시 연결**은 첫 조작에서 승인을 요청한다. **이번 네트워크에서 허용**을 누르고 인증한 뒤 새로 조작한다. 첫 입력과 대기 중 입력은 폰과 PC 모두에서 무시한다. 네트워크 이탈이나 서비스 재시작 후에는 다시 승인한다.
- **거절**하면 중지 후 다시 시작할 때까지 묻지 않는다. **거부** 정책은 탐색과 인증도 하지 않는다. PC 선택이나 정책을 바꾸면 제어가 중지되므로 다시 시작한다. **선택한 PC 삭제**는 폰의 프로필과 키를 지운다. 키가 노출되면 PC 수신기도 중지하고 새 키 파일로 다시 등록한다.
- 기본 **PC 전용**은 PC가 응답하지 않거나 승인을 거절했을 때와 거부 정책에서 등록된 활성 입력을 무시한다. **자동 전환**은 이때 다음 입력부터 원래 키를 폰으로 통과시킨다. PC 연결이 복구되면 새 입력부터 PC로 보낸다.
- **일반**은 직접 시작한다. **전용 중계기**는 제어를 켠 상태였다면 재부팅 후 첫 잠금 해제와 접근성 서비스 연결 뒤 재개를 시도한다. 모드는 중지한 뒤 바꾼다.
- 제어를 켜면 다른 앱이나 잠금 화면에서도 다이얼을 가진 사람이 PC를 조작할 수 있다. 스크롤 축은 앱에 포커스가 있을 때만 처리한다. Android가 전달하지 않는 키는 차단할 수 없다.
- **즉시 중지** 또는 **자동 재개 중지**로 전송과 자동 재개를 끈다. 이미 보낸 명령은 취소되지 않는다. 자동 재개 설정 저장 실패 경고가 뜨면 접근성 설정에서 다이얼 제어를 끈다.

### 연결이 끊겼을 때

수신기는 지정 LAN에서 주소 변경을 감시하고 mDNS로 서비스를 알린다. 폰은 저장된 주소와 탐색 후보를 기존 키로 검증한다. 연결이 복구되지 않으면 같은 LAN, 수신 주소, TCP 39170과 mDNS(UDP 5353) 통신 가능 여부를 확인한다. 제어 중 연결 정책과 승인이 허용한 상태에서 **PC 다시 탐색**을 누른다. 탐색이 차단됐다면 내부 IPv4를 입력하고 **기존 키로 주소 인증 후 변경**을 누른다.

**PC 실행 성공**은 실행한 프로그램의 정상 종료를 뜻한다. 효과까지 보장하지 않는다. 미디어 동작 미지원은 실행 실패로 표시될 수 있다. **결과 미확인**인 명령은 자동으로 다시 보내지 않는다. ND1은 HMAC-SHA256으로 인증하며 동작 번호와 결과를 암호화하지 않는다. 신뢰하는 LAN에서만 사용하고 인터넷에 포트를 공개하지 않는다.

### 빌드와 테스트

Rust와 Cargo, Python 3, JDK 17, Android SDK Platform 35 및 Build Tools 35.0.0을 사용한다. 이 작업공간에는 JDK와 SDK가 .tools 아래에 있다. 다른 환경에서는 JAVA_HOME, BUILD_TOOLS(실행 파일 디렉터리), ANDROID_JAR(android.jar 전체 경로)를 지정한다. Gradle은 필요 없다. 첫 빌드 또는 QR 실행 시 zxing.sh가 Maven Central에서 ZXing Core 3.5.3을 내려받고 SHA-256을 확인한다. QR 창에는 그래픽 환경을 지원하는 JDK가 필요하다. 테스트 서명 키는 .tools/debug.jks에 생성하며 배포용으로 사용하지 않는다.

```bash
./build.sh
cargo fmt --check
cargo build --locked --release --target-dir build/cargo
cp build/cargo/release/neuzot-dial build/neuzot-dial
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 tests/integration.py
```

통합 테스트는 JVM의 실제 매핑·통신 코드와 Rust 수신기를 루프백에서 연결한다. 실제 명령 대신 임시 실행 파일로 인자를 검증한다. Android 프레임워크의 입력 전달과 LAN 통신은 폰에서 별도로 확인해야 한다.
