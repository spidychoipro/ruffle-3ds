# Ruffle 3DS

닌텐도 3DS에서 플래시(`.swf`) 파일을 실행하는 비공식·실험적 [Ruffle](https://github.com/ruffle-rs/ruffle) 포크입니다. 원본 SWF를 SD 카드 폴더에 넣고 실행하면 됩니다. 게임별 변환이나 조정은 하지 않습니다. 목표는 **범용 플래시 플레이어**이며, 수정은 개별 게임이 아니라 플래시 기능(렌더링, 입력, 저장) 단위로 합니다.

> **상태: 초기·실험 단계입니다.** 일부 SWF는 실행되지만, 아직 제대로 동작하지 않는 경우가 많습니다. 최근 머지된 수정들은 **실기기에서 검증되지 않았습니다.** [알려진 문제](#알려진-문제)를 참고하세요. 에뮬레이터(Azahar) 결과는 실기기 검증이 아닙니다.

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## 설치

### CIA (홈 메뉴, FBI QR)

현재 공개된 테스트 빌드는 [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test)입니다. FBI에서 **Remote Install → Scan QR Code**로 릴리즈 페이지의 QR 이미지를 찍거나, `ruffle_3ds.cia`를 받아 직접 설치하세요.

참고: 이 릴리즈는 이후 머지된 런처 스크롤 개선과 GPU 경로 수정보다 이전 빌드입니다. QR을 포함한 새 릴리즈는 준비됐지만 아직 공개되지 않았으니, 최신 코드는 [소스 빌드](#빌드)를 이용하세요.

### 3DSX (홈브류 런처)

같은 릴리즈에서 `ruffle_3ds.3dsx`를 받거나 직접 빌드해 `sdmc:/3ds/`에 복사한 뒤 홈브류 런처에서 실행합니다. 네트워크 전송도 가능합니다.

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## 사용법

SD 카드에 아래 폴더를 만들고 사용할 `.swf` 파일을 복사합니다.

```text
sdmc:/3ds/ruffle/
```

앱을 실행해 목록에서 파일을 고르고 **A**를 누르면 실행됩니다. 스테이지는 비율을 유지한 채 상단 화면 400x240에 맞춰 축소됩니다(찌그러뜨리지 않고 여백이 생깁니다). 한국어 게임과 영어 게임 모두 목표이며, 임베드 폰트 텍스트는 그려지지만 디바이스 폰트에 의존하는 동적 텍스트는 아직 나오지 않을 수 있습니다([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### 실기기에서 시작이 안 되면: `software` 우회법

실기기에서 앱이 시작되지 않거나 화면이 나오지 않으면, `sdmc:/3ds/ruffle/` 안에 `software`라는 빈 파일(또는 폴더)을 만드세요.

```text
sdmc:/3ds/ruffle/software
```

CPU 소프트웨어 렌더링을 강제하고 GPU(Citro3D) 초기화를 건너뜁니다. 수정이 아니라 우회법입니다. 소프트웨어 렌더링은 느리고 비트맵이 nearest 샘플링이라 축소된 이미지가 거칠게 보입니다. GPU 경로가 실기기에서 실패하는 문제는 [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24)에서 추적 중이며, 수정은 머지됐지만 **실기기 검증은 아직입니다.** 최신 빌드가 `software` 파일 없이 실행되는지, 가능하다면 `gpu_trace.log`와 함께 알려 주세요.

같은 폴더의 개발자 플래그: `dev`(개발자 모드, `auto` 활성화), `diag`(프레임버퍼 테스트 패턴), `capture`(프레임버퍼 PPM 저장). 로그는 `run.log`에 남습니다.

### 조작

파일 선택 화면:

| 입력 | 동작 |
|---|---|
| 방향키(D-pad) | 선택 |
| A | 폴더 열기 / SWF 실행 |
| B | 상위 폴더 |
| L / R | 이전 / 다음 페이지 |
| X | 새로고침 |
| START | 종료 |

게임 중:

| 3DS 입력 | 플래시 입력 |
|---|---|
| 방향키 / 서클패드 | 방향키 |
| A | Enter |
| B | Escape |
| X | X 키 |
| Y | Y 키 |
| L | Shift |
| R | Control |
| 터치(하단 화면) | 마우스 이동 / 클릭 |
| L + R | 마우스 클릭 |
| SELECT + START | 파일 목록으로 복귀 |

Space, Z, WASD는 **아직 매핑되지 않았습니다**([#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)). 이 키가 필요하거나 WASD와 방향키를 동시에 써야 하는 게임은 아직 제대로 플레이할 수 없습니다.

## 알려진 문제

확인된 사실만 적었습니다. 근거와 상세는 각 이슈를 참고하세요.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) GPU(Citro3D) 경로가 실기기에서 실패해 `software` 우회법이 필요합니다. 수정 머지됨, 실기기 검증 대기 중.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) 오프스크린 비트맵 캐시 기반(`render_offscreen`/`BitmapData`)이 없어 필터와 비트맵 중심 게임이 막힙니다.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) 필터(Blur/Glow 등)가 근사/무시 수준이라 필터 많은 게임은 화면이 깨지거나 느립니다.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) 일부 SWF는 흰 화면에 소리만 나옵니다.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) 일부 SWF는 로드 직후 콘솔이 프리즈됩니다.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) 스프라이트가 상하로 뒤집혀 나올 수 있습니다.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) 그라데이션이 정점 색상 근사라 방사형/반복 그라데이션이 틀어집니다.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) 디바이스 폰트 미등록으로 동적 한국어/영어 텍스트가 나오지 않을 수 있습니다.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Space/Z/WASD 입력 미매핑, 두 축(WASD+방향키) 동시 입력 미지원.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) 외부 파일, SharedObject 저장, 네트워크 백엔드 미연결.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) AVM2 동적 로딩(`loadBytes`)과 네트워크/프로젝터 의존의 우아한 실패 처리 필요.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask와 Blend 모드 불완전.

원본 품질 그대로를 목표로 하지 않는 것: 무거운 AS3/Stage3D/동영상/네트워크 콘텐츠, 구형 3DS에서 복잡한 벡터 장면 60fps, 1024x1024 초과 단일 텍스처, 모든 블렌드/필터의 픽셀 단위 정확도. 네이티브 포팅이면 3DS에서 부드럽게 돌아갈 무거운 게임은 거부 대상이 아니라 최적화 대상입니다.

## 빌드

3DS 타깃은 Tier 3이라 나이틀리 Rust와 `build-std`가 필요합니다. Ruffle 코드 자체는 upstream의 안정채널 정책을 따릅니다.

필요한 것:

- devkitPro의 `devkitARM`, `libctru`, `3dslink`, `3dsxtool`, `smdhtool`
- `rustfmt`가 포함된 Rust 나이틀리
- `cargo-3ds`
- Java (`ruffle_core`가 AVM1/AVM2 player global을 빌드할 때 필요)
- Python 3 (테스트 SWF 재생성 시에만)

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Windows에서는 빌드 전에 devkitPro 경로를 설정합니다.

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Linux/macOS는 설치 경로에 맞춰 `DEVKITPRO`, `DEVKITARM`을 지정합니다.

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

3DSX 빌드:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

결과물은 `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`입니다.

Windows에서 CIA까지 빌드·패키징하려면(배너/SMDH 재생성 포함) 저장소 루트에서 실행합니다.

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

결과물은 `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`입니다.

devkitPro 없이 호스트 검사만 하려면:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Azahar 에뮬레이터

여기서는 Azahar만 사용합니다. Windows 가상 SD 기본 경로는 `%APPDATA%\Azahar\sdmc`입니다. 빌드 파일을 복사한 뒤 `.3dsx`를 바로 엽니다. Azahar 로그에 `3dsx` 경고가 나오는 건 정상입니다. 에뮬레이터 속도와 렌더링은 실기기 동작을 보장하지 않습니다.

## 문서

- [프런트엔드 문서](../frontend-3ds/README.md) — 구현 상세, 진단 옵션, 검증 기록
- [Flash 구조 학습 문서](../frontend-3ds/docs/flash-structure-ko.md) — SWF 태그, AVM1/AVM2, 렌더링 파이프라인, 오프스크린 캐시와 3DS 제약 연결

## 기여

버그나 요청은 [Issues 탭](https://github.com/spidychoipro/ruffle-3ds/issues)에 올려 주세요. 3DS 모델(구형/New), 펌웨어, 빌드 커밋 또는 릴리즈 태그, `software` 우회법 사용 여부, SWF 이름/출처, 기대한 동작을 포함해 주세요. 가능하면 `run.log` / `gpu_trace.log`도 첨부해 주세요.

수정은 개별 게임이 아니라 범용 플래시 기능을 대상으로 합니다. 게임이 깨지면 어떤 플래시 기능(마스크, 필터, BitmapData, 입력 키, 저장)을 쓰는지 알려 주는 보고가 가장 유용합니다. 그 기능을 고치면 같은 기능을 쓰는 모든 게임이 함께 열립니다.

upstream [AI 도구 정책](../CONTRIBUTING.md#ai-tool-use-policy)을 따릅니다. LLM 보조 패치는 표시해야 하며 테스트 안 된 코드를 쏟아내면 안 됩니다.

## 라이선스

Ruffle은 Apache-2.0 또는 MIT 이중 라이선스입니다. `frontend-3ds/vendored/ctru-sys`는 rust3ds/ctru-rs 코드이며 zlib 라이선스를 유지합니다. 자세한 내용은 [LICENSE.md](../LICENSE.md)를 참고하세요.
