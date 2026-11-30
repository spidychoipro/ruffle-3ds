# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

이 저장소는 닌텐도 3DS용 네이티브 프런트엔드를 실험하는 [Ruffle](https://github.com/ruffle-rs/ruffle) 포크입니다. 공식 릴리스가 아닙니다. 버그나 요청은 [Issues 탭](https://github.com/spidychoipro/ruffle-3ds/issues)에 올려 주세요.

## 현재 상태

**코어 연동 마일스톤**이며, 아직 플레이 가능한 이식은 아닙니다.

컴파일로 확인한 것:

- `ruffle_3ds.3dsx`가 `cargo-3ds`로 크로스 컴파일됩니다.
- 호스트에서 `cargo check`와 `cargo fmt --check`가 통과합니다.

코드에 구현됐고 Azahar 2127.0.1에서 실행 확인했지만, 화면 확인과 실기 검증은 아직 안 한 것:

- 앱이 하단 화면에 홈브루 런처에서 영감을 받은 텍스트 타일 격자를, 상단 화면에 파일 정보를 표시하면서 `sdmc:/3ds/ruffle/`의 `.swf` 파일을 고를 수 있게 합니다.
- 파일을 고르면 SD 카드에서 읽어 `ruffle_core`로 파싱하고 null 백엔드 플레이어를 만든 뒤 프레임을 진행합니다. 루프 시간과 애플리케이션 메모리를 상단 화면에 출력합니다.
- 파서, 타임라인, ActionScript, 백엔드 추상화는 upstream 코드를 그대로 재사용합니다.

아직 안 되는 것:

- 화면에 SWF가 그려지지 않습니다. 렌더러가 `NullRenderer`라서 렌더 명령을 버립니다.
- 오디오, 비디오 디코딩, 저장, 네트워크, Stage3D, 필터, PixelBender는 없습니다.
- Citro3D는 아직 없습니다. 현재는 `libctru`만 링크합니다.
- 컴파일 성공을 실기 동작으로 주장하지 않습니다. Azahar에서 `.3dsx`가 부팅되고 창 제목이 뜨는 것까지만 확인했고, 화면 출력과 실기 결과는 없습니다.
- 임의의 Flash 게임이 동작한다고 보장하지 않습니다. AVM2를 기능 플래그로 끌 수 없습니다.

첫 목표 기기는 New 3DS / New 2DS XL입니다. 구형 모델은 첫 렌더러 단계에서는 우선순위가 낮습니다.

## 설치와 실행

SD 카드에 이 폴더를 만듭니다.

```text
sdmc:/3ds/ruffle/
```

사용할 `.swf` 파일을 복사합니다. 작은 오리지널 테스트 파일이 필요하면 다음을 실행합니다.

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

생성된 `frontend-3ds/fixtures/tiny.swf`를 `sdmc:/3ds/ruffle/`에 복사합니다. 네트워크 전송은 다음 명령을 사용합니다.

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

### Azahar 에뮬레이터

여기서는 Azahar만 사용합니다. Windows 가상 SD 기본 경로는 `%APPDATA%\Azahar\sdmc`입니다. 빌드 파일을 복사한 뒤 `.3dsx`를 바로 엽니다.

```powershell
$copy = "$env:APPDATA\Azahar\sdmc\3ds"
New-Item -ItemType Directory -Force -Path "$copy\ruffle" | Out-Null
Copy-Item target\armv6k-nintendo-3ds\release\ruffle_3ds.3dsx "$copy\ruffle_3ds.3dsx"
Copy-Item target\armv6k-nintendo-3ds\release\ruffle_3ds.smdh "$copy\ruffle_3ds.smdh"
Copy-Item frontend-3ds\fixtures\tiny.swf "$copy\ruffle\tiny.swf"
& 'C:\Program Files\Azahar\azahar.exe' "$copy\ruffle_3ds.3dsx"
```

Azahar 로그에 `3dsx` 경고가 나오는 건 정상입니다. 창 제목이 `Azahar ... | ruffle_3ds`로 바뀝니다.

조작:

- 십자키 / 서클 패드: 선택 이동
- A: 선택한 SWF 실행
- B / L: 이전 페이지, 실행 중에는 목록으로 복귀
- R: 다음 페이지
- X: 목록 새로고침
- START: 종료

## 빌드

3DS 타깃은 Tier 3이라 나이틀리 Rust와 `build-std`가 필요합니다. Ruffle 코드 자체는 upstream의 안정채널 정책을 따릅니다.

필요한 것:

- devkitPro의 `devkitARM`, `libctru`, `3dslink`, `3dsxtool`, `smdhtool`
- `rustfmt`가 포함된 Rust 나이틀리
- `cargo-3ds`
- Java (`ruffle_core`가 AVM1/AVM2 player global을 빌드할 때 필요)

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Windows에서는 빌드 전에(devkitPro 설치 경로에 맞게) 설정합니다.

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

빌드:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

결과물은 `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`입니다. devkitPro 없이 호스트 검사만 하려면 다음을 실행합니다.

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## 라이선스

Ruffle는 Apache-2.0 또는 MIT 이중 라이선스입니다. `frontend-3ds/vendored/ctru-sys`는 rust3ds/ctru-rs 코드이며 zlib 라이선스를 유지합니다. 자세한 내용은 [LICENSE.md](../LICENSE.md)를 참고하세요.
