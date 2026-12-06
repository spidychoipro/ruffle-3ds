# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

이 저장소는 닌텐도 3DS용 네이티브 프런트엔드를 실험하는 [Ruffle](https://github.com/ruffle-rs/ruffle) 포크입니다. 공식 릴리스가 아닙니다. 버그나 요청은 [Issues 탭](https://github.com/spidychoipro/ruffle-3ds/issues)에 올려 주세요.

## 현재 상태

SWF를 실제로 그리는 Citro3D 벡터 렌더링과 소프트웨어 대체 경로가 있습니다.
기본 실행은 한글 파일명을 지원하는 파일 선택 화면으로 진입합니다.
버튼 매핑과 터치/마우스 이벤트가 연결되어 있지만 전체 게임 호환성,
오디오, 비디오, Flash 저장은 아직 지원하지 않습니다.

[프런트엔드 문서](../frontend-3ds/README.md)에 최신 제한 사항, CIA 생성 명령,
조작, 진단 옵션, 검증 결과를 정리했습니다. 에뮬레이터 성능과 실기 검증은
구분해야 하며, 실제 기기와 대화형 게임 진행은 아직 미검증입니다.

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

조작과 진단 옵션은 [프런트엔드 문서](../frontend-3ds/README.md)를 참고하세요.
`auto` 파일은 명시적인 `dev` 플래그가 있을 때만 사용하며 일반 실행에서는
파일 선택 화면을 건너뛰지 않습니다.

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
