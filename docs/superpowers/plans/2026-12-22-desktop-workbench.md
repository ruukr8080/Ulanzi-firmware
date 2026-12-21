# D100H Desktop Workbench Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fedora에서 선택한 Bluetooth D100H의 동작을 편집하고 PC에 적용하며 창을 닫은 뒤에도 유지한다.

**Architecture:** 독립 패키지 `desktop`에서 네이티브 편집기와 단일 사용자 백그라운드 프로세스가 검증된 JSON 프로필을 공유한다. 편집기는 초안과 시험을 격리하고 백그라운드는 장치 식별, 조작 판정, 허용한 PC 동작 실행을 분리한다.

**Tech Stack:** Rust 2021, eframe/egui 0.37, evdev 0.13, uinput, serde_json, zip, Neuzot IPC, XDG.

**Spec:** [MVP](../../desktop-keymap-mvp.md), [ADR](../../adr/0001-hybrid-keymap.md), [장치 관찰](../../d100h-onboard-keymap.md), [용어](../../../GLOSSARY.md), 승인 시안 `build/design/dial-workbench.html`.

## Global Constraints

- 작업 브랜치는 feature/desktop-keymap이다. Android와 폰 수신기의 여섯 동작을 유지한다.
- PC 적용과 장치 쓰기를 분리한다. D100H 내부 설정은 쓰지 않는다. 지원 후보와 신호 중복만 검토한다.
- 명시적으로 선택한 Bluetooth 장치만 처리한다. 일반 키보드·마우스 입력과 창 제목을 저장하지 않는다.
- 모의 입력 시험은 PC 동작을 실행하지 않는다. 미확인 물리 조작을 검증됐다고 표시하지 않는다.
- 가져온 명령 문자열을 실행하지 않는다. 앱 실행은 이 PC에서 직접 고른 앱만 허용한다.

## Review Focus

1. 이름이 같은 다른 장치 또는 재사용된 event 번호에서 원래 신호를 차단하지 않는다.
2. 누름 중 연결을 잃으면 보류 중인 동작과 임시 레이어가 사라진다.
3. 동일한 기본값을 직접 지정한 뒤 기본값을 수정해도 지정값은 유지된다.
4. 비교 열을 바꿔도 선택과 초안이 유지되고 시험에서 돌아오면 기존 선택을 복원한다.
5. 두 번째 프로세스, 손상된 설정과 입력 독점 실패가 이중 실행이나 설정 유실을 만들지 않는다.

---

### Task 1. 공통 계약과 독립 패키지

- [x] `desktop/tests/model.rs`에 `assert_eq!(profile.resolve(1, "b1"), Action::Shortcut("Ctrl+C".into()))` 및 직접 지정, 무시, 통과, 잘못된 키와 레이어 검증을 먼저 넣는다.
- [x] `cd desktop && cargo test --test model`에서 해석 실패를 확인한다.
- [x] `desktop/Cargo.toml`, `src/lib.rs`, `src/model.rs`를 만든다. Profile.layers는 Vec<Layer>, 각 Layer.bindings는 BTreeMap<String,Action>이다. 키는 cw/ccw/tap/b1..b7과 누름의 -dbl/-long/-cw/-ccw 조합이다. 상속은 항목 부재, Input 무시와 통과는 별도 값이다.
- [x] 같은 테스트 통과 후 아래 2~4를 병렬로 진행한다. 본문 내 src, tests 경로는 desktop 기준이다.

### Task 2. 조작과 레이어 엔진

- [x] `src/engine.rs`에서 단일 즉시 실행, 두 번, 길게, 누른 채 회전, 연결 해제, 고정과 앱 변경을 테스트한다. `assert!(engine.tick(900).is_empty())`로 해제 후 지연 실행을 금지한다.
- [x] `cargo test --lib engine` 실패를 확인한다.
- [x] `Engine::new(Profile)`, `feed(&mut self, Input, u64) -> Vec<Action>`, `tick(&mut self,u64) -> Vec<Action>`, `focus(&mut self,&str)`, `disconnect(&mut self)`를 구현한다. 시간 단위는 ms, 합성 입력과 반복을 분리한다.
- [x] 같은 테스트로 첫 회전, 개별 타이머와 임시 레이어 우선순위를 확인한다.

### Task 3. 장치 식별과 신호 변환

- [x] `src/device.rs`에서 이름만 같은 장치, 다른 주소, Ctrl+C 조합과 음량 반복, 중복 신호를 테스트한다. `assert!(discover()?.iter().all(|d| !d.id.is_empty()))`와 합성 장치 자료로 필터를 확인한다.
- [x] `cargo test --lib device` 실패를 확인한다.
- [x] `discover() -> Result<Vec<DeviceInfo>>`, `Capture::open(&Profile) -> Result<Capture>`, `poll_ordered(&mut self, now_ms: u64) -> Result<Vec<(u64, Event)>>`로 sysfs의 Bluetooth 식별자를 열린 evdev와 대조한다. 독점에 실패하면 전부 해제한다. 출력은 uinput으로 격리한다.
- [x] 같은 테스트 후 실제 목록을 읽기 전용으로 확인한다.

### Task 4. 통합 편집기

- [x] `src/gui/`에서 양방향 지정 후 비교 전환, 입력과 셀 선택, 배정, 실행 취소, 시험 복귀를 테스트한다. `assert_eq!(draft.resolve(1,"cw"),Action::Wheel(1))`을 확인한다.
- [x] `cargo test --lib gui`에서 미구현 흐름을 확인한다.
- [x] `gui::run() -> anyhow::Result<()>`을 구현한다. 왼쪽은 기기와 비교, 오른쪽은 선택과 동작 보관함이다. 클릭과 드래그, 단축키, 확대·축소, 밝고 어두운 테마, 입력 시험, 가져오기 및 장치 쓰기 검토를 제공한다.
- [x] 같은 테스트 후 네이티브 창의 한글, 배치, 크기와 상호작용을 시안과 대조한다.

### Task 5. 프로필 저장과 Studio 변환

- [x] `src/profile.rs`, `src/studio.rs`에서 깨진 파일, 중복 후보, 모호한 플러그인, 일부 병합을 검사한다. `assert_eq!(p.resolve(1,"ccw"), Action::Wheel(-1))`과 미선택 항목 보존을 확인한다.
- [x] `cargo test --lib profile`, `cargo test --lib studio` 실패를 확인한다.
- [x] `profile::load() -> Result<Profile>`, `save(&Profile) -> Result<()>`로 버전 검증과 원자적 교체를 구현한다. `studio::read(&Path) -> Result<Vec<Page>>`로 크기가 제한된 ZIP을 메모리에서 해석하고 확인된 입력과 보류 이유를 반환한다. 새 레이어가 기본이다.
- [x] 같은 테스트와 사용자 원본 읽기 전용 검사로 검증한다. 원본과 식별자는 커밋하지 않는다.

### Task 6. 런타임과 배포

- [x] `src/runtime.rs`, `src/main.rs`와 `tests/`에서 IPC 명령 허용 목록, 단일 실행, 장치 미선택 시 동작 없음과 잘못된 설정 거부를 테스트한다. `assert!(second_lock.is_err())`를 확인한다.
- [x] `cargo test` 실패를 확인한다.
- [x] PC 적용에만 프로필을 저장하고 동일 바이너리의 `--daemon`을 시작한다. 잠금, 자동 시작, 프로필 갱신, 장치 재연결, 포커스 앱, Neuzot 창·작업공간 IPC, 로컬 실행 파일 선택, 진단 상태를 통합한다. README에 권한과 실행·중지법을 기록한다.
- [x] 독립 검토와 회귀 테스트를 진행한다. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --locked`, `cargo build --locked`, 루트 수신기 테스트, Android 빌드를 확인한다.
- [x] 테스트 전용 설정으로 앱을 실행해 GUI와 장치 감지를 확인한다. 실제 입력과 장치 설정에 영향을 주는 검증은 분리해 기록한다.
