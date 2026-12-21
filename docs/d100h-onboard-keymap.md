# D100H에 키맵을 저장할 수 있는 범위

2026-12-21 조사. 목표는 Windows에서 한 번 설정한 뒤 D100H를 껐다 켜고 다른 기기에 연결해도 같은 조작이 같은 신호를 보내는 것이다.

## Fedora에 직접 연결한 결과

Windows에서 내보낸 Studio 프로필의 회전 동작은 `com.ulanzi.ulanzideck.system.hotkey`이며 시계 방향은 마우스 휠 위, 반시계 방향은 마우스 휠 아래였다. D100H의 Bluetooth 2번 슬롯을 Fedora에 직접 연결하자 사용자는 **스크롤 없이 PC 음량만 바뀐다**고 확인했다. 이 연결에서 Studio 프로필의 휠 설정은 적용되지 않았다.

Fedora는 `Ulanzi Dial Keyboard`에 음량 키, `Ulanzi Dial Mouse`에 휠 기능이 있다고 보고했다. 현재 xremap의 D100H 규칙은 미디어 재생만 처리한다. 관찰 시간 동안 회전 이벤트를 직접 포착하지 못해 실제 키코드는 미확인이다.

이 결과는 Studio의 일반 단축키로 지정한 회전에 한정한다. [제조사 답변](https://bbs.ulanzistudio.com/forum.php?mod=viewthread&page=1&tid=159)처럼 Studio가 단축키를 처리하는 방식과 일치한다. 독립 모드로 따로 쓴 설정의 유지 여부, 같은 슬롯에서 Studio 종료 후의 동작, 다른 버튼은 아직 시험하지 않았다.

## 확인된 범위

- **기본 동작 변경** — Ulanzi의 [D100H 독립 모드 가이드](https://bbs.ulanzistudio.com/forum.php?action=printable&mod=viewthread&tid=145)는 버튼 7개에 지정할 동작 13개를 안내한다. 복사·붙여넣기, 실행 취소·다시 실행, 미디어 제어, 브라우저 이동 등이 포함된다. 다이얼에는 음량 조절과 미디어 탐색 예시가 있다. 이 경로로 지정한 기능은 Studio 종료 후에도 동작한다고 설명한다.
- **임의 단축키** — [제조사의 2026-02-08 답변](https://bbs.ulanzistudio.com/forum.php?mod=viewthread&page=1&tid=159)에 따르면 사용자 지정 단축키는 Studio가 실행 중일 때 처리한다. [Studio 3.5.10까지의 변경 이력](https://www.ulanzi.cn/software/ulanzi_studio/400.html)에서도 D100H의 독립 모드에 임의 단축키를 추가했다는 안내를 찾지 못했다. 일반 단축키로 `Ctrl+Shift+P`를 지정해 Windows에서 실행되더라도 장치에 저장됐다고 볼 수 없다.
- **공개 도구로 직접 쓰기** — [zored의 macOS 실기 시험](https://github.com/zored/d100h/blob/main/docs/experiments.md#L45-L51)은 Studio를 끈 상태에서 Bluetooth로 버튼 기능을 바꾸고, 같은 버튼의 실제 출력이 이전 곡 → 음소거 → 이전 곡으로 바뀌고 복구되는 것까지 확인했다. [bitboxx의 장치 설정 기록](https://github.com/bitboxx/ulanzi-d100h/blob/main/PROTOCOL.md#L52-L64)도 버튼 기능의 저장을 보고한다. [별도 단축키 항목](https://github.com/bitboxx/ulanzi-d100h/blob/main/PROTOCOL.md#L101-L113)에 대한 기록만으로 원하는 조합을 새로 쓰고 다른 기기에서 재현할 수 있는지는 알 수 없다. [zored가 Windows용으로 안내한 기능](https://github.com/zored/d100h#battery-windows-and-macos)은 배터리 조회다. Windows에서 임의 단축키를 장치에 저장하는 것으로 검증된 공개 도구는 찾지 못했다.

## Windows에서 버튼 하나로 확인하기

1. **연결 수단을 먼저 확인한다.** [제조사 사양](https://www.ulanzi.com/products/d100h-dial-creative-controller-i003)에 따르면 일반판은 Bluetooth 5.0으로 연결하고 듀얼 모드판은 USB 데이터 연결도 지원한다. 일반판이면 Bluetooth가 있는 PC나 어댑터가 필요하다. Galaxy에 연결된 Bluetooth 슬롯을 그대로 두고 Windows에는 빈 슬롯을 사용한다.
2. **기존 설정을 보존한다.** Galaxy에서 Neuzot Dial의 PC 전송을 중지한다. Windows 10 이상에서 [Ulanzi Studio For Windows](https://www.ulanzi.com/pages/ulanzi-app)를 실행한다. 장치 모델과 펌웨어 버전, 시험할 물리 버튼의 위치와 기존 독립 모드 기능을 확인한다. 원래 기능을 복구할 방법이 확인될 때만 다음 단계로 간다.
3. **한 버튼만 시험한다.** Studio에서 `Dial → Offline Mode (脱机模式)`를 선택한다. 예를 들어 평소 이전 곡으로 쓰던 버튼 하나에 재생/일시정지를 지정한다. 일반 Hotkey나 앱별 프로필로 지정하면 다른 시험이 된다.
4. **각 단계를 따로 판정한다.** Windows에서 음악을 재생한 뒤 Studio를 트레이에서도 완전히 종료하고 시험 버튼을 누른다. D100H 전원을 껐다 켠 뒤 같은 시험을 반복한다. 다음으로 Galaxy에 연결해 음악 재생 중 같은 버튼을 시험한다. 두 기기 모두에서 기존 재생/일시정지 버튼이 작동하는지도 대조한다. 시험할 때 Neuzot Dial에서 입력을 다시 등록하지 않는다.
5. **복원한다.** Windows에서 시험한 버튼만 원래 기능으로 되돌린다. Studio를 종료하고 Galaxy에서 원래 동작이 돌아왔는지 확인한 뒤 PC 전송을 재개한다. 공장 초기화나 펌웨어 교체는 필요하지 않다.

Studio 종료, 전원 재연결, 연결 기기 변경을 모두 통과하면 **시험한 기능**이 유지된다고 판단한다. 다른 단축키와 다른 버튼의 지원 여부는 별도로 확인해야 한다.

## Studio에서 내보낸 프로필을 읽을 때

실제 Dial용 `.ulanziDeckProfile` 한 건을 확인했다. 이 파일은 `#Version: 2` 헤더 뒤에 ZIP이 있고, 바깥쪽 `manifest.json`에는 프로필 이름과 페이지 목록이, 각 페이지의 `manifest.json`에는 조작별 동작이 들어 있다. 프로필 이름에 ‘layer’가 있어도 장치에 저장된 레이어 수를 뜻하지 않는다. 이 자료만으로는 D100H가 같은 설정을 기억하는지 판정할 수 없다.

- **다이얼과 버튼** — 이 표본에는 `Encoder` 한 개와 `Keypad` 버튼 일곱 개가 있다. Studio 좌표와 Android 앱에서 사용자가 등록한 버튼 번호의 대응은 확인이 필요하다.
- **누른 채 회전** — 다이얼 자체를 누른 채 돌리는 동작과 [주변 버튼을 누른 채 돌리는 동작](https://bbs.ulanzistudio.com/thread-146-1-1.html)은 별개다. 같은 방향이라도 누른 대상에 따라 동작이 다르다.
- **한 버튼의 여러 동작** — [공식 동작 트리거 설명](https://docs.ulanzistudio.com/ko/UlanziStudio-3-3-6.html)에 따르면 버튼은 한 번, 두 번, 길게 누르기를 구분한다. 표본의 `keylogic.combo`에는 세 동작이 배열로만 들어 있다. 순서가 확인되기 전에는 각 제스처에 임의로 배정하거나 세 동작을 연속 실행하지 않는다.
- **플러그인** — 창 배치처럼 Windows 환경에 의존하는 항목도 있다. 동작 이름과 저장된 매개변수가 달라 보일 때는 원래 동작을 확인한 뒤 대응하는 PC 동작을 정한다. 원본에는 장치와 모니터 식별자가 포함될 수 있어 저장소에는 넣지 않았다.

회전을 마우스 휠로 지정한 프로필이라면 Windows를 다시 부팅하지 않고도 첫 시험을 할 수 있다. Galaxy에서 Neuzot Dial의 PC 전송을 중지하고 긴 웹페이지에서 다이얼만 돌려 본다. 스크롤과 음량 변화를 구별하고, 아무 반응이 없으면 미확인으로 남긴다. 스크롤되면 D100H 전원을 껐다 켠 뒤 다시 확인한다. 이 결과는 회전에만 해당한다.

## Neuzot에서 달라지는 점

[하이브리드 키맵 설계 결정](adr/0001-hybrid-keymap.md)은 PC에 직접 연결한 D100H의 입력별로 장치와 PC의 역할을 구분한다.

[장치 키맵](../GLOSSARY.md)은 D100H가 연결 기기로 보내는 신호를 정한다. Android 앱의 [입력 등록](../android/Mapping.java)은 그 신호를 보고 사용자가 누른 버튼을 찾는다. 두 버튼이 같은 신호를 내면 둘 다 기존에 등록한 한 버튼으로 인식될 수 있다. 영구적으로 변경할 때는 신호 중복을 확인하고 달라진 입력만 다시 등록한다.

현재 0.2.0은 [폰](../android/Wire.java)에서 [PC 수신기](../src/main.rs)로 음량과 미디어 동작 여섯 가지를 요청한다. D100H가 Galaxy에 단축키를 보내더라도 그 조합이 PC로 그대로 전달되지는 않는다. 데스크톱 편집기에서는 장치가 직접 보내는 신호와 PC에서 실행할 동작을 구분해야 한다.
