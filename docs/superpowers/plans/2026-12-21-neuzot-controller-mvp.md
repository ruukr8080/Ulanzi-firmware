# Neuzot 컨트롤러 MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 등록한 D100H가 폰 접힘·Bluetooth 재연결·PC 주소 변경 후에도 같은 PC를 제어하고, 사용자가 중지하거나 승인을 철회하면 전송을 멈춘다.

**Architecture:** Android 서비스가 제어 상태를 소유하고 화면은 설정과 관찰을 맡는다. 등록 정보, 이번 네트워크에서의 승인, 현재 입력 장치와 PC의 가용성을 분리한다. Rust 수신기가 지정 LAN에 자신을 알리고 폰은 기존 키로 인증한 PC만 채택한다.

**Tech Stack:** Java 8 소스, JDK 17, Android SDK 35 / minSdk 29, ZXing, Android Keystore, NSD, Rust 2021, Cargo, Python 3.

**Spec:** [승인된 MVP 설계](../specs/2026-12-21-neuzot-controller-design.md) · [용어집](../../../GLOSSARY.md) · [제외 범위](../../ROADMAP.md). 실행자는 설계와 계획을 함께 읽는다.

## Global Constraints

- 일반 APK에서 일반·전용 중계기 모드를 제공한다. PC 전용이 기본이며 자동 전환은 D100H의 원래 키를 통과시킨다.
- 여러 PC 프로필 중 한 대만 선택한다. 자동·요청 시·거부 정책과 사용자의 명시적 중지는 화면 상태와 독립적이다.
- 승인 전 10칸 회전은 승인 알림 1개, 실행 0건이다. 승인 대기 중에는 폰에도 전달하지 않는다. 이전 입력 재생과 불확실한 명령 재시도를 금지한다.
- 같은 LAN 체류 중 승인 유지, 이탈 또는 연속성 불명 시 만료. QR 형식 neuzot-dial-v1, 기존 ND1 인증과 TCP 39170, 동작 번호 1~6, 기존 10칸 매핑을 유지한다.
- 다른 장치와 미등록 입력은 통과시키고 저장하지 않는다. 진단 화면의 명시적 등록만 예외다. 키, QR, 원시 입력을 로그·백업·테스트 보고서에 넣지 않는다.
- 상시 CPU 잠금, 기기 초기화, OS 변경, 타 앱 알림 접근, 임의 명령, 후속 로드맵 기능은 제외한다. Z Flip5의 접힌 상태와 펼친 후 복구를 별도 판정한다.

## Review Focus

1. 장치 번호가 재사용되거나 동일한 후보가 둘이면 엉뚱한 키보드를 가로채지 않는다(T1).
2. 프로필 삭제·네트워크 교체 후 과거 승인과 늦은 인증 응답이 도착해도 제어를 재개하지 않는다(T2, T5, T6, T7).
3. 이전 IP를 다른 PC가 차지해도 명령을 보내지 않고 정상 후보를 계속 찾는다(T4, T5).
4. 키를 누른 채 폰을 접거나 제어 모드가 바뀌어도 한 동작이 두 번 실행되거나 키 해제가 유실되지 않는다(T3).
5. PC가 실행한 뒤 응답만 유실된 경우 결과 미확인으로 남기고 폰이나 PC에서 다시 실행하지 않는다(T7).

---

## 파일과 실행 순서

| 책임 | 파일 | 선행 작업 |
|---|---|---|
| 데모 보존과 테스트 진입점 | 기존 소스, tests/integration.py | T0 |
| 장치 식별 및 매핑 | android/DialRegistry.java, Mapping.java | T1 ← T0 |
| 승인과 제어 대상 결정 | android/ControlPolicy.java | T2 ← T0 |
| 입력 단일화 | android/KeyRouter.java, RotationService.java, Main.java | T3 ← T1, T2 |
| LAN 서비스 공지 | src/main.rs, src/lan.rs, src/discovery.rs | T4 ← T0 |
| 등록 PC 저장 | android/ProfileStore.java, ProfileKeys.java, Wire.java | T5 ← T2 |
| LAN 감지·승인·탐색 | android/NetworkVisit.java, PcDiscovery.java, Approval.java | T6 ← T2, T4, T5 |
| 전송과 상태 통합 | android/Controller.java, Sender.java, TransferStatus.java | T7 ← T3, T6 |
| 전용 기기 복구 | android/Startup.java, RotationService.java, Main.java | T8 ← T7 |
| 출시 판정 | tests/integration.py, docs/mvp-validation.md, README.md | T9 ← T8 |

아래 순서로 통합한다. T4는 독립 검증 가능하다. 같은 파일을 동시에 편집하지 않는다. 모든 경로는 저장소 루트 기준이다. 서명 키와 SDK는 원본 작업공간에만 있으므로 격리 환경에서는 명시적으로 경로를 설정하고 기존 서명과 비교한다. build.sh는 .tools/debug.jks가 없으면 키를 새로 생성하므로 업데이트용 빌드는 기존 키가 있는 원본에서 수행한다. SDK와 서명 키는 커밋하지 않는다.

### T0. v0.1.5 기준선 보존

**Files:** 현재 미추적 .gitignore, Cargo.toml, Cargo.lock, src/main.rs, android/, pc/ShowQR.java, tests/, licenses/ZXing.txt, build.sh, pair.sh, zxing.sh와 수정된 README.md.
**Interfaces:** 기존 `python3 tests/integration.py`와 `./build.sh`를 계속 사용한다.

- [ ] 현재 체크아웃에서 `git ls-files -o --exclude-standard`와 `git diff README.md`를 대조한다. 설계 시점에는 데모 소스가 미추적이었다. 새 작업 트리를 만들기 전에 원본에서 보존하며 이미 추적된 경우 중복 커밋하지 않는다.
- [ ] `cargo test --locked && python3 tests/integration.py && ./build.sh`에서 Rust 2건, QR 및 TCP 통합 OK, 서명 Verifies를 확인한다. 기존 build/neuzot-dial-0.1.5.apk와 .tools/debug.jks는 보존한다.
- [ ] `git add -- .gitignore Cargo.toml Cargo.lock src/main.rs android pc/ShowQR.java tests licenses/ZXing.txt build.sh pair.sh zxing.sh README.md` 후 `git diff --cached --name-only`로 데모 파일만 확인한다. SDK·APK·키·무관한 변경을 제외하고 `git commit -m "Preserve verified v0.1.5 demo baseline"`을 실행한다.

### T1. 등록 다이얼과 현재 장치 분리

**Files:** 생성 android/DialRegistry.java, tests/DialProbe.java. 수정 android/Main.java, android/Mapping.java, tests/integration.py.
**Interfaces:** `DialRegistry.resolve(String descriptor, Device[] devices): int`. 내부 Device는 id, descriptor, external, virtual을 받는다. 양수는 유일한 후보, 0은 없음, -1은 모호함이다.

- [ ] DialProbe에 `assert resolveAfterReplug(14,21)==21;`, `assert reusedIdWithOtherDescriptor()==0;`, `assert duplicateDescriptors()==-1;`를 작성한다. 테스트 헬퍼는 지정한 입력 목록으로 resolve를 호출한다. 내부·가상 장치도 0이다.
- [ ] integration.py의 javac 목록과 java -ea 실행에 새 순수 Java 클래스와 Probe를 넣는다. 이후 각 JVM 테스트에도 같은 방식을 쓴다. `python3 tests/integration.py`에서 DialRegistry 미정의로 실패함을 확인한다.
- [ ] resolve를 구현한다. Main의 기존 dial-UUID 저장소와 s0…s9, a0…a9를 유지하고 마지막 명시적 선택만 별도 저장한다. 단순 후보 소실과 사용자의 등록 해제를 분리한다.
- [ ] `python3 tests/integration.py && ./build.sh`에서 DialProbe와 10칸 회귀 통과, 서명 성공을 확인한다.
- [ ] `git add -- android/{DialRegistry,Main,Mapping}.java tests/{DialProbe.java,integration.py} && git commit -m "Resolve registered dials independently of device IDs"`

### T2. 제어 정책을 순수 Java로 고정

**Files:** 생성 android/ControlPolicy.java, tests/PolicyProbe.java. 수정 tests/integration.py.
**Interfaces:** ControlPolicy 내부 Mode {PC_ONLY, AUTO_SWITCH}, Policy {AUTO, ASK, DENY}, Decision {PASS, DROP, PROMPT, SEND}. `configure(String profileId, Mode mode, Policy policy)`, `enable(boolean on)`, `visit(long id)`, `answer(long token, boolean allow)`, `availability(boolean ready)`는 void. `input(): Decision`, `canProbe(): boolean`, `epoch(): long`을 제공한다.

- [ ] PolicyProbe에서 `assert promptsForTenTurns()==1;`, `assert actionsBeforeApproval()==0;`, `assert staleApprovalCanSend()==false;`를 검증한다. 프로필 교체·네트워크 이탈·중지 각각에 이전 토큰을 적용한다. 거부 및 거절 후 PC_ONLY는 DROP, AUTO_SWITCH는 PASS다.
- [ ] `python3 tests/integration.py`가 ControlPolicy 미정의로 실패하는지 확인한다.
- [ ] 상태 변경을 단일 스레드에서 처리한다. 첫 ASK 입력만 PROMPT, 대기 중 DROP, 승인 후 인증 전 DROP, 인증 성공 뒤 새 입력만 SEND다. 중지는 PASS, DENY는 탐색 금지, 거절은 사용자가 재개할 때까지 재질문 금지다. 복구 실패가 확인된 후에만 자동 전환한다. 프로필·정책·체류·중지 변경마다 epoch를 갱신한다. 요청마다 새 토큰을 발급하고 pendingToken(): long으로 꺼낸다. 대기가 끝나거나 epoch가 바뀌면 폐기한다.
- [ ] `python3 tests/integration.py`에서 두 모드 × 세 정책, 재승인, 거절, 동일 네트워크 장치 재연결이 모두 통과해야 한다.
- [ ] `git add -- android/ControlPolicy.java tests/{PolicyProbe.java,integration.py} && git commit -m "Define approval lifetime and input routing policy"`

### T3. 접힘 전후 입력을 한 경로로 처리

**Files:** 생성 android/KeyRouter.java, tests/RouterProbe.java. 수정 android/RotationService.java, android/Main.java, android/LockedKeys.java, tests/integration.py.
**Interfaces:** T1 resolve, T2 input을 사용한다. PROMPT는 소비하고 승인 콜백을 한 번만 발생시킨다. `KeyRouter.route(int deviceId, int code, int scan, int mods, boolean down, boolean repeat): int`는 0 통과, -1 소비, 1~6 전송이다. `reset(): void`는 장치 교체 시 눌림 상태를 지운다.

- [ ] RouterProbe에 `assert sendsAcrossFold()==1;`, `assert releaseAfterModeChange()==-1;`, `assert phoneVolumeKey()==0;`, `assert unregisteredKey()==0;`를 추가한다. 통과시킨 down의 up도 통과한다. 같은 장치의 속성 변경만으로 승인이 해제되지 않는다.
- [ ] `python3 tests/integration.py`에서 KeyRouter 누락을 확인한다.
- [ ] LockedKeys의 눌림·반복 처리 규칙을 공유한다. 음량 증감만 반복 허용한다. 변경·추가·제거 때마다 T1로 재평가한다. 활성 제어 키는 접근성 경로 한 곳에서 결정하고 Activity는 통과된 키를 재전송하지 않는다. 진단·등록은 사용자가 선택한 장치와 앱 화면에만 허용한다. 기존 스크롤 축 등록은 앱 화면에서 유지한다.
- [ ] `python3 tests/integration.py && ./build.sh`에서 통과·소비·중복 방지 테스트와 빌드를 확인한다. 이 단계에서는 기존 전송기를 사용한다. T7 통합 전에는 이미 인증된 데모 세션에만 AUTO와 PC_ONLY를 적용한다.
- [ ] `git add -- android/{KeyRouter,RotationService,Main,LockedKeys}.java tests/{RouterProbe.java,integration.py} && git commit -m "Keep one input owner across device changes"`

### T4. PC 주소 변경과 서비스 광고

**Files:** 생성 src/lan.rs, src/discovery.rs. 수정 src/main.rs, Cargo.toml, Cargo.lock, tests/integration.py.
**Interfaces:** 기존 init/check/run 유지. `check-lan|run-lan INTERFACE KEYFILE` 추가. `lan::select(&[std::net::Ipv4Addr]) -> Option<std::net::Ipv4Addr>`와 `discovery::publish(&str, std::net::SocketAddrV4) -> std::io::Result<Advertisement>`를 제공한다. Advertisement 해제 시 광고를 철회한다.

- [ ] Rust 단위 테스트에 `assert_eq!(select(&[]), None);`, `assert_eq!(select(&[old,new]), None);` 및 가짜 광고기의 `assert_eq!(events, ["bind A","publish A","withdraw A","bind B","publish B"]);`를 작성한다. 바인드 실패 시 새 광고는 0건이다.
- [ ] `cargo test --locked`에서 누락된 함수로 실패하는지 확인한다.
- [ ] 인터페이스 주소 조회와 mDNS/DNS-SD용 Rust 의존성을 검토해 Cargo.lock에 고정한다. 지정 LAN의 단일 사설 IPv4만 채택한다. 변경 감시는 연결 수락과 분리한다. TCP 39170 준비 뒤 `_neuzot-dial._tcp.local.`을 해당 인터페이스에만 광고한다. 키·입력·사용자명은 광고하지 않는다. 광고 실패 시 직접 주소 접속은 유지한다.
- [ ] `cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && python3 tests/integration.py`에서 주소 교체, 기존 고정 주소 CLI와 인증·허용 목록 회귀가 통과해야 한다.
- [ ] `git add -- Cargo.toml Cargo.lock src/{main,lan,discovery}.rs tests/integration.py && git commit -m "Advertise the receiver on the selected LAN and rebind on address changes"`

### T5. QR 등록과 PC 프로필 관리

**Files:** 생성 android/ProfileStore.java, android/ProfileKeys.java, tests/ProfileProbe.java. 수정 android/Main.java, android/Wire.java, android/Pairing.java, tests/integration.py.
**Interfaces:** `ProfileStore.save(String id,String name,String host,ControlPolicy.Policy policy): void`, `select(String id): void`, `remove(String id): void`, `selected(): Profile`(없으면 null). Profile은 내부 불변 값이다. ProfileStore는 순수 Java로 유지하고 Main이 SharedPreferences 어댑터를 주입한다. `ProfileKeys.put(String id,byte[] key): void`, `get(String id): javax.crypto.SecretKey`, `delete(String id): void`. Wire에 `Wire(InetSocketAddress address, SecretKey key)` 추가.

- [ ] JVM용 메모리 저장소로 `assert restored.selected().id.equals("pc-b");`, `assert !metadata.contains(secret);`, `assert removedProfileCannotResume();`, `assert failedPairingKeepsOldKey();`를 검증한다.
- [ ] `python3 tests/integration.py`에서 ProfileStore 누락으로 실패하는지 확인한다. Android 전용 키 구현은 JVM 컴파일 목록에 넣지 않는다.
- [ ] 기존 QR 인증 probe 성공 후 저장 동의를 받고 프로필별 HMAC 키를 Android Keystore에 가져온다. 키 원문을 설정이나 뷰 복원 데이터에 쓰지 않는다. 메타데이터와 키 별칭은 분리한다. 삭제는 진행 중인 연결과 승인부터 취소한다. 수동 주소 수정은 기존 키로 확인한 뒤에만 반영한다.
- [ ] `python3 tests/integration.py && ./build.sh`에서 QR 호환성과 저장소 테스트를 확인한다. 실기에서 저장·재실행·삭제 후 재실행을 각각 시험해 재등록 필요 여부를 확인한다.
- [ ] `git add -- android/{ProfileStore,ProfileKeys,Main,Wire,Pairing}.java tests/{ProfileProbe.java,integration.py} && git commit -m "Persist authenticated PC profiles with protected keys"`

### T6. 네트워크 체류, 승인 알림과 인증된 탐색

**Files:** 생성 android/NetworkVisit.java, android/Approval.java, android/PcDiscovery.java, android/CandidateSet.java, tests/DiscoveryProbe.java. 수정 android/AndroidManifest.xml, android/Wire.java, tests/integration.py.
**Interfaces:** T2 canProbe/epoch/pendingToken/answer, T4 서비스 이름, T5 Profile·키를 사용한다. 순수 Java의 CandidateSet.accept(long epoch, InetSocketAddress address, boolean authenticated)와 unique(long epoch): InetSocketAddress는 해당 탐색 회차의 성공 후보를 모아 유일한 주소 또는 null을 반환한다. `NetworkVisit.changed(long networkHandle): long`은 체류 번호를 반환한다(0은 이탈). `Approval.show(String profileId,long token): void`, `cancel(): void`, `PcDiscovery.start(android.net.Network network,ProfileStore.Profile profile,long epoch): void`, `stop(): void`. 콜백 `onResolved(long epoch,InetSocketAddress address)`는 인증된 유일 후보만 전달한다.

- [ ] DiscoveryProbe에서 가짜 탐색·인증으로 `assert commandsToOldIp()==0;`, `assert selectedHost().equals("192.168.1.42");`, `assert ambiguousCandidatesStayPending();`, `assert probesWhileDenied()==0;`, `assert lateCallbackAfterStopIgnored();`를 검증한다. 같은 LAN의 인터넷 단절과 네트워크 재가입을 구분한다. JVM에서 시험할 체류 번호 계산은 NetworkVisit에 두고 Android 콜백 연결은 PcDiscovery가 맡는다.
- [ ] `python3 tests/integration.py`에서 순수 Java CandidateSet 누락을 확인한다.
- [ ] ConnectivityManager의 LAN 변경과 이탈을 구분하고, 요청 시에는 첫 활성 키에서만 승인·거절 알림을 한 번 띄운다. 프로필과 요청별 고유 토큰을 대조한다. 알림 권한이 없으면 앱에 승인 대기와 설정 경로를 제공한다. 알림 동작은 외부 앱이 임의 호출할 수 없게 한다.
- [ ] 마지막 확인 주소를 우선 시험하고 실패 시 Android NSD의 `_neuzot-dial._tcp.` 서비스 후보를 확인한다. 현재 LAN의 사설 IPv4 및 지정 포트만 채택하고 Wire 소켓을 해당 네트워크에 연결한다. 인증 확인은 send(0)만 쓴다. 동일 주소는 합치며 복수 인증 후보는 선택 보류한다. 차단·시간 초과 시 재시도와 수동 주소 입력을 표시한다.
- [ ] `python3 tests/integration.py && ./build.sh`가 성공하고 단절·재가입·중지 뒤 늦은 응답이 프로필을 갱신하지 않아야 한다.
- [ ] `git add -- android/{NetworkVisit,Approval,PcDiscovery,CandidateSet,Wire}.java android/AndroidManifest.xml tests/{DiscoveryProbe.java,integration.py} && git commit -m "Scope approval and authenticated discovery to one LAN visit"`

### T7. 서비스가 제어 상태와 전송을 소유하도록 통합

**Files:** 생성 android/Controller.java, android/Sender.java, tests/ControllerProbe.java. 수정 android/Main.java, android/RotationService.java, android/TransferStatus.java, tests/integration.py. 대체 후 android/LockedSession.java 삭제.
**Interfaces:** T1~T6 연결. `Controller.start(String profileId): void`, `stop(): void`, `snapshot(): Snapshot`, `onResolved(long epoch,InetSocketAddress address): void`. Snapshot에는 장치·승인·탐색·최근 인증·입력 경로·실행 결과를 분리한다. `Sender.submit(long epoch,int action): void`, `cancel(): void`.

- [ ] 가짜 시계와 전송기로 `assert sendsAfterLostReply()==1;`, `assert phoneReplays()==0;`, `assert reconnectsAfterUnsupportedMedia()==0;`, `assert attemptsAfterExplicitStop()==0;`, `assert screenRecreationKeepsSession();`를 추가한다.
- [ ] `python3 tests/integration.py`에서 Controller 누락으로 실패해야 한다. Android API는 어댑터에 두고 Controller와 Sender는 JVM에서 테스트한다.
- [ ] RotationService가 Controller 하나를 소유하고 Main은 명령과 관찰만 담당한다. T3의 PROMPT 콜백은 T6 승인 요청으로, SEND는 Sender로만 연결한다. 프로필 변경·삭제·중지·네트워크 이탈 시 세대 번호를 확인하고 큐와 오래된 콜백을 폐기한다. 화면 일시중지는 명시적 중지와 구분한다.
- [ ] 기존 직렬 큐 12건과 900ms 지연 한도를 유지한다. 미확인 전송은 재실행하지 않는다. PC 응답 0은 실행 실패, 1은 성공, 2는 모의 실행으로 표시한다. 복구는 동작 없는 인증만 1·2·4·8·16·30초 간격으로 재시도하고 성공 시 초기화한다. 앱 화면과 잠금 경로를 합친 뒤 이전 LockedSession 참조를 제거한다.
- [ ] `python3 tests/integration.py && ./build.sh`에서 단절·복구·프로필 변경·실행 실패를 확인하고 `git grep -n LockedSession -- android` 결과가 없어야 한다.
- [ ] `git add -- android/{Controller,Sender,Main,RotationService,TransferStatus,LockedSession}.java tests/{ControllerProbe.java,integration.py} && git commit -m "Keep controller state independent of the activity lifecycle"`

### T8. 전용 중계기 재개와 상태 UX

**Files:** 생성 android/Startup.java, tests/StartupProbe.java. 수정 android/Main.java, android/RotationService.java, android/AndroidManifest.xml, android/res/values/strings.xml, tests/integration.py.
**Interfaces:** T7 start/stop/snapshot. `Startup.shouldResume(boolean dedicated,boolean enabled,boolean unlocked,boolean permitted): boolean`. 제어 모드와 운용 모드는 별도 설정이다. Startup은 Android 의존성이 없는 판단 함수만 둔다.

- [ ] StartupProbe에서 네 조건의 16개 조합에 대해 `assert Startup.shouldResume(d,e,u,p)==(d && e && u && p);`를 검증한다. 명시적 중지 후 재부팅과 권한 철회 후 재개 요청을 포함한다.
- [ ] `python3 tests/integration.py`에서 Startup 미정의 실패를 확인한다.
- [ ] 첫 설치는 중지 상태로 둔다. 기기 재부팅 시 접근성 서비스 연결과 최초 잠금 해제 이후에만 재개 조건을 확인한다. 순서가 뒤바뀌어도 한 번만 시작한다. 중지는 먼저 영구 기록하고 필터·탐색·큐를 해제한다. 필요 시 짧은 전송 중에만 기존 CPU 잠금 기한을 유지하고 완료·중지 시 해제한다.
- [ ] 등록 장치와 PC 선택, 두 운용 모드, 두 제어 모드, 세 연결 정책, 접근성·알림·배터리 설정 안내, 즉시 중지를 제공한다. 진단은 장치 변경 사유·입력 경로·최근 인증·성공/실패 건수와 ‘입력 미확인’을 표시한다. 키 원문을 기록하지 않는다.
- [ ] `python3 tests/integration.py && ./build.sh`가 성공해야 한다. 실제 재부팅은 T9에서 따로 판정한다.
- [ ] `git add -- android/{Startup,Main,RotationService}.java android/AndroidManifest.xml android/res/values/strings.xml tests/{StartupProbe.java,integration.py} && git commit -m "Restore dedicated mode only after unlock and permission checks"`

### T9. 업그레이드와 실기 인수 검증

**Files:** 생성 docs/mvp-validation.md. 수정 tests/integration.py, README.md, android/AndroidManifest.xml.
**Interfaces:** T4의 check-lan/run-lan, T7 Snapshot, T8 운용 설정. 기존 org.neuzot.dial 및 v0.1.5 서명 유지.

- [ ] 통합 테스트에 `assert version_code > 6` 및 `assert package == "org.neuzot.dial"`을 추가하고 v0.1.5에서 첫 조건이 실패하는지 확인한다. 테스트는 AndroidManifest.xml을 XML로 읽는다.
- [ ] 다음 테스트 APK의 versionCode를 7로 올린다. README에 LAN 인터페이스 선택, 등록, 자동 탐색 실패 시 재시도, 수동 중지, 데모와 달라진 권한을 기록한다.
- [ ] `cargo fmt --check && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && python3 tests/integration.py && ./build.sh`에서 모두 종료 코드 0과 서명 Verifies를 확인한다. SDK의 `apksigner verify --print-certs`로 기존 APK와 새 APK의 인증서 SHA-256 일치를 검사한다.
- [ ] 실기 보고서에 모델·OS·앱 버전·조건·기대·관측·판정 칸을 둔다. 설계 1·2·6을 실행한다. 업데이트 전후 10칸, 펼침→접힘→커버→펼침, 화면 꺼짐, 다른 앱, 장시간 대기, 재부팅과 명시적 중지를 구분한다. 각 상태에서 폰 음량, 필터 감지, PC 수신, 실제 실행을 별도로 기록한다.
- [ ] 설계 3·4·5·8을 실행한다. 다이얼과 PC를 각각 재연결하고 폰 자체 키와 다른 키보드를 확인한다. 승인 전 10칸, 이전 알림 재사용, 두 제어 모드의 거절·거부, 이전 곡 미지원 응답을 시험한다.
- [ ] 설계 7을 격리된 시험 LAN에서 실행한다. 이전 IP를 다른 PC가 사용하고 등록 PC가 새 IP로 바뀌어도 수동 재시작·재등록 없이 복구되는지 확인한다. 동명 후보, 탐색 차단, 탐색 중 중지·네트워크 교체를 포함한다.
- [ ] 미실행은 미검증으로 남긴다. 접힘 중 미수신은 펼친 후 복구 성공으로 대체하지 않는다. S10은 확보 후 별도 기기 결과로 추가한다. 운영 PC의 주소 변경이나 기기 초기화는 하지 않는다.
- [ ] `git add -- docs/mvp-validation.md tests/integration.py README.md android/AndroidManifest.xml && git commit -m "Record MVP upgrade checks and device acceptance results"`

## 검토와 인계

설계 인수 항목 1→T1·T5, 2→T3·T7, 3→T1·T7, 4→T2·T6, 5→T2·T7, 6→T8, 7→T4·T6, 8→T2·T3이며 T9에서 전체를 재확인한다. 완료 보고에는 자동 테스트, 실기 결과, 제한 사항, 배포 여부를 구분한다. 이번 계획 작성 자체는 APK 생성·전송, 서비스 교체, 원격 게시를 포함하지 않는다.
