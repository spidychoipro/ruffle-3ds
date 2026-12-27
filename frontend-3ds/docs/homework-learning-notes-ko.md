# Homework 학습 노트: ActionScript · Flash Player · SWF · Nintendo 3DS

> 목적: "안 된다 → 코드 고친다 → 또 안 된다" 반복을 끊기 위한 기초 학습 정리.
> 원칙: 게임별 조정이 아니라 범용 플레이어. 성인/악성 콘텐츠는 테스트하지 않는다.
> 작성: 2026-12-27. 공식/신뢰 문서 근거, 확인된 사실과 추측 분리.

## 0. 한눈에 보는 결론

- Flash 게임 실행은 네 층이다: **SWF 파일(태그 스트림) → 타임라인/디스플레이 리스트 → AVM(스크립트 VM) → 렌더러/호스트(화면·입력·저장)**.
- AS1/AS2는 **AVM1**, AS3는 **AVM2**. 엔진은 사실상 두 개다.
- Adobe Flash Player 전체 소스는 비공개. 공개된 것은 SWF 명세, AVM2 핵심(Tamarin), Flex 컴파일러 등 일부다. 그래서 Ruffle 같은 재구현이 기준이다.
- 우리 부족분은 대부분 Ruffle 코어가 아니라 **3DS 프론트엔드 백엔드**(GPU, 오프스크린, 입력, 폰트, 저장)다.
- 3DS는 ARM11 268MHz(구형)/최대 804MHz(New), PICA200 GPU, 상단 400x240(눈당), 하단 320x240 터치. 앱 메모리 구형 64MB / New 124MB 수준이 설계 상한이다.

## 1. ActionScript 1 / 2 / 3

| 항목 | AS1 | AS2 | AS3 |
|---|---|---|---|
| 등장 | Flash 5 전후 | Flash MX 2004 | Flash Player 9 (2006) |
| VM | AVM1 | AVM1 | AVM2 |
| 성격 | 프로토타입 기반, 동적 타입, 타임라인/버튼에 코드 부착 | 클래스/타입 표기는 컴파일 시점 층, 바이트코드는 AVM1 | 사실상 새 언어, 클래스 기반, 강한 타입, ABC 바이트코드 |
| 디스플레이 | `_root`, `_parent` 경로 중심 | 동일 | 명시적 디스플레이 리스트, 이벤트 전파 |
| SWF 구분 | DoAction | DoAction (소스 구분 불가) | FileAttributes AS3 비트 + DoABC |

학습 포인트:
- AS2 파일이라고 별도 엔진이 필요한 게 아니다. AVM1 하나를 잘 구현하면 AS1/AS2가 같이 열린다.
- AS3는 언어+VM+API가 모두 커서, 3DS에서는 렌더링보다 **스크립트 연산**이 먼저 병목일 수 있다. Adobe AVM2에는 JIT가 있었지만 Ruffle은 인터프리터 재구현이다.
- AS4는 명세 아카이브만 있고 컴파일러/런타임이 출시된 적 없어 지원 불필요.

공식/신뢰 자료:
- Adobe SWF File Format Specification v19 (최종판, 2012/2013): https://ia902806.us.archive.org/20/items/swf-file-format-spec/swf-file-format-spec_djvu.txt
- Ruffle 호환성 (AVM1 언어 99%/API 82%, AVM2 언어 90%/API 82% 표기): https://ruffle.rs/compatibility

## 2. Adobe Flash Player와 다른 플레이어들

Flash Player는 SWF를 읽어 타임라인을 재생하고, AVM으로 스크립트를 실행하고, 벡터/비트맵/텍스트/사운드를 렌더링하는 **런타임**이다. 2020-12-31 지원 종료, 2021-01-12부터 콘텐츠 실행 차단.

플레이어 분류:
- **재구현형**: Ruffle(Rust), Lightspark, Gnash, Shumway, AwayFL. 명세와 관찰로 다시 만든다. 우리 방식.
- **원본실행형**: Flashpoint 등 원본 플레이어를 보존 실행. 3DS 이식 불가.
- **미들웨어형**: Scaleform(GTA 5 UI 등). 게임 UI용 Flash 기술. 범용 게임 실행과 다름.
- **API 재구현형**: OpenFL 등. 소스 재컴파일 전제.

공통 파이프라인: 파싱 → 사전(정의 태그) → 타임라인(제어 태그, ShowFrame) → AVM 실행 → 디스플레이 리스트 → 렌더링(소프트웨어 래스터화 / GPU 테셀레이션 / 비트맵 캐시) → 호스트 연동(입력·저장·네트워크).

핵심 통찰: 필터, BitmapData, cacheAsBitmap, 알파 마스크, 일부 블렌드는 전부 **오프스크린 비트맵 캐시** 토대 위에 있다. 이게 없으면 게임마다 다른 증상(흰 화면, 깨짐, 느림)으로 나타난다.

## 3. SWF 파일 구조

- 헤더: 서명 FWS(무압축)/CWS(zlib)/ZWS(LZMA), 버전, 길이, 프레임 크기, 프레임레이트, 프레임 수.
- 본문은 **태그 스트림**: 정의 태그(도형·비트맵·폰트·사운드·스프라이트)와 제어 태그(배치·제거·스크립트·ShowFrame)가 섞여 있다.
- 좌표 단위는 twip(1/20 픽셀). 프레임은 차분 방식이라 이전 프레임 상태를 이어받는다.
- 스크립트는 텍스트가 아니라 바이트코드로 들어간다. AS1/AS2는 DoAction, AS3는 DoABC.
- 외부 의존: loadMovie/loadBytes, SharedObject, 네트워크, 프로젝터 API(mdm 등)는 파일 밖 환경을 기대하므로 플레이어가 우아하게 실패 처리해야 한다.

3DS 적용: SWF를 게임마다 네이티브로 변환하지 않는다. 플레이어 자체를 ARM11 실행 파일로 빌드하고, SWF는 런타임에 해석한다. AOT/게임별 포팅은 범용 목표와 충돌해 기각. 런타임 캐시(텍스처·오프스크린·정점)가 실용적 최적화다.

## 4. Nintendo 3DS 시스템

하드웨어 (3dbrew Hardware): https://www.3dbrew.org/wiki/Hardware
- 구형: ARM11 듀얼 268MHz(한 코어는 시스템), RAM 128MB, VRAM 6MB, PICA200 GPU 268MHz.
- New 3DS: 쿼드, 최대 804MHz, L2 캐시, RAM 256MB.
- 화면: 상단 800x240(눈당 400x240), 하단 320x240 저항식 터치.
- PICA200: 고정기능+프로그래머블 정점 셰이더, 텍스처 최대 1024x1024, TexEnv 콤바이너.

홈브류 스택:
- devkitPro/devkitARM: 크로스 컴파일 툴체인.
- libctru: 시스템 서비스(HID, 파일시스템, GPU, 오디오) C 라이브러리.
- Citro3D: PICA200 래퍼. 상태 관리, 렌더 타깃, 프레임 동기화. https://github.com/devkitPro/citro3d
- Citro2D: Citro3D 위 2D 레이어.
- Rust 경로: ctru-rs, citro3d-rs, cargo-3ds.

공식 게임에서 배울 것: 공식 타이틀은 메모리 예산, 텍스처 아틀라스, 프레임 예산을 엄격히 지킨다. 우리도 같은 예산 감각이 필요하다. 특히 구형 64MB 앱 영역, VRAM 6MB, 텍스처 1024 제한은 협상 불가 상한이다.

## 5. CIA와 3DSX

| 항목 | 3DSX | CIA |
|---|---|---|
| 실행 | Homebrew Launcher에서 SD 직접 실행 | HOME 메뉴에 설치되는 타이틀 |
| 설치 | 없음, 파일 복사 | FBI 등으로 설치, CFW 필요 |
| 메모리 | 런처 할당 안에서 실행 | 자기 타이틀로 앱 영역 요청 (구형 64MB/New 124MB) |
| 메타데이터 | SMDH(아이콘·제목) 동반 | 배너·아이콘·ExHeader 포함 |
| 용도 | 빠른 반복 테스트 | 배포, 전체 메모리/권한 |

- CIA = CTR Importable Archive. 인증서 체인, 티켓, TMD, APP(NCCH/CXI), 메타 순서. ExHeader가 메모리 모드, CPU 속도, SVC 접근, 서비스 접근을 선언한다. 선언이 틀리면 실행 즉시 죽거나 서비스 접근이 거부된다.
- SMDH: 아이콘(24x24, 48x48)과 언어별 제목/설명, 지역·등급 플래그. https://www.3dbrew.org/wiki/SMDH
- RomFS: 실행 파일 안에 읽기 전용 자산 내장. SDMC: SD 카드 읽기/쓰기. SWF와 저장은 SDMC, 내장 폰트/셰이더는 RomFS가 맞다.
- makerom/bannertool이 ELF+RSF+배너+아이콘을 CIA로 조립한다.

실용 결론: 개발 반복은 3DSX, 배포와 메모리 검증은 CIA. 두 경로 모두 같은 코드가 돌아야 하며, CIA에서만 되는/안 되는 차이는 ExHeader 선언 문제로 먼저 의심한다.

## 6. 게임 분석에서 얻은 공통점 (기능 단위)

분석 게임: 고향만두, 슈의 비밀화원, 감옥탈출, Bloxorz, Portal, Binding of Isaac, Happy Wheels.
- 대부분 AS1/2, Happy Wheels만 AS3.
- 막히는 축: 오프스크린 비트맵(필터/BitmapData), 입력(마우스 정밀도, WASD+방향키 동시, 텍스트 입력), 동적 텍스트 폰트, SharedObject/외부 의존, 메모리.
- 블렌드는 조사 게임에서 0곳이라 후순위.
- 벤치마크 축: Happy Wheels=AVM2/물리, Isaac=메모리/렌더링, Bloxorz=필터/마스크, 고향만두=기본 실행.

## 7. 실용 결론과 다음 구현 순서

1. **GPU 실기기 확인** (#24): 집 빌드로 software 파일 없이 실행, gpu_trace.log ready 확인. 이게 안 되면 나머지를 측정할 수 없다.
2. **오프스크린 캐시** (#32/#31, Draft PR #35): 필터·BitmapData·마스크를 한 번에 여는 토대.
3. **입력 완성** (#21, PR #38 swkbd): 두 축 동시 입력, Space/Z/WASD, 텍스트 입력.
4. **디바이스 폰트** (#26): 동적 한국어/영어 텍스트.
5. **SharedObject/샌드박스 파일** (#22).
6. **메모리 관리** (#13/#19/#20): 텍스처 캐시 상한/제거, 정점 캡, 대용량 SWF.
7. **AVM2 로딩/네트워크/프로젝터 우아한 실패** (#33).
8. **AVM2 성능 최적화**: Happy Wheels 벤치마크.

검증 순서: 최소 테스트 SWF(AS1/AS2/AS3 정사각형) → 고향만두 → 슈의 비밀화원/감옥탈출 → Bloxorz → Isaac → Happy Wheels.

작업 규칙:
- 새 문제는 게임 이름이 아니라 **기능 단위**로 이슈를 연다. 근거 수치와 코드 위치, 완료 기준 포함.
- 확인된 사실/추측 분리. 컴파일/실기기 미검증은 명시.
- 디컴파일 소스는 로컬 분석만, 재배포 금지. FFDec(GPL)는 분석용만, 코드 이식 금지.
- 실제로 쓰지 않을 참고 목록은 문서에 넣지 않는다.
