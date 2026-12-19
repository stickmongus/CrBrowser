# CrBrowser

[![Latest Release](https://img.shields.io/github/v/release/stickmongus/CrBrowser?style=flat-square&label=Release&color=4f8cff)](https://github.com/stickmongus/CrBrowser/releases/latest)
![Windows](https://img.shields.io/badge/Windows-10%2F11%20x64-0078D6?style=flat-square)
![Android](https://img.shields.io/badge/Android-8.0%2B%20(API%2026%2B)-3DDC84?style=flat-square)
![Desktop Stack](https://img.shields.io/badge/Desktop-Rust%20%2B%20WebView2-dea584?style=flat-square)
![Mobile Stack](https://img.shields.io/badge/Mobile-Kotlin%20%2B%20Jetpack%20Compose-7F52FF?style=flat-square)

**CrBrowser**는 **Windows(Rust + Win32 + WebView2)**와 **Android(Kotlin + Jetpack Compose + WebView)**를 하나의 버전 체계로 함께 제공하는 경량·고속 크로스플랫폼 네이티브 웹 브라우저입니다.

최신 Windows 설치 파일과 Android APK는 [GitHub Releases](https://github.com/stickmongus/CrBrowser/releases/latest)에서 함께 받을 수 있습니다.

---

## 플랫폼 및 다운로드

| 플랫폼 | 기술 스택 | 지원 환경 | 배포 파일 | 업데이트 |
| :--- | :--- | :--- | :--- | :--- |
| **Windows 데스크톱** | Rust · Win32 · WebView2 | Windows 10 / 11 (x64) | `CrBrowser_setup<버전>.exe` | 인앱 자동 확인 · 원클릭 설치 |
| **Android 모바일** | Kotlin · Jetpack Compose · WebView | Android 8.0+ (API 26+) | `CrBrowser_mobile_<버전>.apk` | 인앱 버전 확인 · APK 바로 다운로드 |

---

## 주요 기능

### 브라우징 & 멀티태스킹
- **초경량 네이티브 실행**: Windows 기준 순수 Rust 바이너리로 런타임 지연 없이 즉시 실행되며, 백그라운드 탭 지연 로딩·자동 절전으로 메모리 사용량을 최소화합니다.
- **크롬 스타일 탭 경험**: 실시간 탭 슬라이딩, 무재로드 창 분리·합치기(`SetParentWindow`), 탭 그룹, 세로 탭(Vertical Tabs), 좌우 분할 화면(Split View) 및 드래그 도킹, 워크스페이스 탭 세트, 멀티 프로필, 독립 앱 창(PWA)을 지원합니다.
- **스마트 주소창 (Omnibox)**: IANA 공식 1,441개 TLD 기반 정밀 도메인 판별, Google/Naver 실시간 검색어 자동 추천, Bang 빠른 검색(`!n`, `!yt`, `!gh`, `!w` 등), 인라인 수식 계산기를 Windows와 Android 모두에서 제공합니다.
- **모바일 최적화 UX (Android)**: 한 손 조작을 위한 하단/상단 전환 주소창, 무재로드 멀티 탭 풀, 데스크톱 사이트 모드, 시크릿 탭, 닫은 탭 복구, 다크/미드나잇/라이트 테마 및 6종 강조 색상을 지원합니다.

### 6중 ABP 광고 · 트래커 차단 & 프라이버시
- **6중 필터 자동 구독**: `EasyList` · `EasyPrivacy` · `List-KR(한국어)` · `Peter Lowe` · `HaGeZi Multi Normal` · `Fanboy Cookie Notices` 6개 필터 리스트를 자동 다운로드·갱신합니다.
- **네트워크 레벨 차단 & 미디어 특화 처리**: Windows CDP `ERR_BLOCKED_BY_CLIENT` 및 Android WebView 요청 인터셉트로 광고·트래커를 차단하며, Spotify 웹 오디오 광고 1초 무음 MP4 치환, YouTube 안전한 광고 음소거/스킵 및 Shorts 숨김, 요소 선택 차단기(Element Picker)를 내장했습니다.
- **강력한 개인정보 보호**: `ClearURLs` 추적 파라미터 자동 제거, 쿠키 배너 자동 거부, `HTTPS-First` 자동 승격, 시크릿 모드, 사이트별 권한 관리 및 기간·항목별 브라우징 데이터 삭제를 제공합니다.

### 내장 생산성 & 개발자 도구
- **확장 기능 & 사용자 스크립트**: Windows에서 Chrome/Edge 외부 확장 프로그램(웹 스토어·`.crx`/압축 해제 폴더)을 공식 지원하며, Windows·Android 모두에서 사이트별 사용자 JS/CSS 스크립트를 실행할 수 있습니다.
- **내장 코드 에디터 (`crbrowser://code`)**: 파일 탐색기, 멀티 탭, 구문 강조, HTML/CSS/JS 실시간 미리보기와 함께 PC의 Rust·C·C++·Python·Node.js 로컬 컴파일·실행 및 폴더 열기를 지원합니다.
- **페이지 도구 & 사이드 패널**: 전체 페이지/선택 텍스트 한국어 번역, 읽기 모드(Reader Mode) & 음성 읽기(TTS), 우측 도킹 사이드 패널(자동 저장 메모장 · 웹 스크랩북 · 북마크 · 기록), 원클릭 PDF 저장 · 스크린샷 · 오프라인 QR 공유, 작업 관리자(`crbrowser://tasks`)를 기본 제공합니다.

---

## 내장 페이지 (`crbrowser://`, Windows)

| 주소 | 설명 |
| :--- | :--- |
| `crbrowser://newtab` | 시계, 스피드 다이얼, 실시간 자동완성 검색창, 누적 차단 통계 |
| `crbrowser://bookmarks` | 북마크 폴더 관리, 검색, 중복 정리, Chrome/Edge·HTML 가져오기/내보내기 |
| `crbrowser://history` | 방문 기록 검색, 최근 닫은 탭 목록, 기간별 기록 삭제 |
| `crbrowser://downloads` | 실시간 속도·ETA, 일시정지/재개, 보안 확인 및 직접 다운로드 관리 |
| `crbrowser://extensions` | 내장 확장 기능 6종, Chrome/Edge 외부 확장, 사용자 JS/CSS 스크립트 관리 |
| `crbrowser://code` | VS Code 스타일 코드 에디터, 실시간 미리보기, 로컬 컴파일·실행 |
| `crbrowser://tasks` | 실시간 RAM 사용량 모니터, 개별 탭 절전·종료, 중복 탭 정리 |
| `crbrowser://settings` | 테마·강조 색상, 검색 엔진, 광고 차단 규칙, 다운로드 경로, 프로필·업데이트 |
| `crbrowser://changelog` | 버전별 상세 업데이트 내역 |

---

## 주요 단축키 (Windows)

| 단축키 | 동작 |
| :--- | :--- |
| `Ctrl+T` / `Ctrl+Shift+T` | 새 탭 열기 / 방금 닫은 탭 복원 |
| `Ctrl+Shift+N` | 새 시크릿 창 열기 |
| `Ctrl+Shift+S` | 좌우 화면 분할(Split View) 토글 |
| `Ctrl+K` | 통합 탭 · 북마크 · 명령 빠른 검색 팔레트 |
| `Alt+N` | 우측 사이드 패널(메모장 · 스크랩북 · 북마크 · 기록) 토글 |
| `Alt+S` | 기본 검색 엔진 빠른 전환 |
| `Alt+T` | 창 항상 위(Always on Top) 토글 |
| `Ctrl+M` | 비활성 탭 절전 및 수동 메모리 최적화 |
| `Shift+Esc` | 브라우저 작업 관리자(`crbrowser://tasks`) 열기 |
| `Ctrl+/` | 전체 단축키 치트시트 보기 |

---

## 프로젝트 구조

```text
CrBrowser/
├── src/                # Windows 데스크톱 브라우저 (Rust + Win32 + WebView2)
├── assets/             # 상단 UI(ui.html), 내부 페이지(pages.html), 아이콘, 리소스
├── installer/          # Inno Setup 6 Windows 설치 파일 스크립트 (CrBrowser.iss)
├── android/            # Android 모바일 브라우저 (Kotlin + Jetpack Compose + WebView)
├── dist/               # 빌드 산출물 (CrBrowser_setup*.exe, CrBrowser_mobile_*.apk)
└── Cargo.toml          # Windows & Android 단일 통합 버전 기준 (Single Source of Truth)
```

---

## 빌드 방법

Windows와 Android 모두 루트 `Cargo.toml`의 `version` 값을 단일 버전 기준으로 사용합니다. `android/app/build.gradle.kts`는 빌드 시 `../Cargo.toml`에서 버전을 자동으로 읽어 `versionName`과 `versionCode`를 동기화합니다.

### Windows 데스크톱
- **필수 도구**: Rust (`x86_64-pc-windows-gnu` 또는 `msvc`), Inno Setup 6 (`ISCC.exe`)

```powershell
cargo test
cargo build --release
iscc installer\CrBrowser.iss
```
- 실행 파일: `dist\CrBrowser.exe`
- 설치 파일: `dist\CrBrowser_setup<버전>.exe`

### Android 모바일
- **필수 도구**: JDK 17 (`JAVA_HOME`), Android SDK (API 36, `ANDROID_HOME`)

```powershell
cd android
.\gradlew.bat testDebugUnitTest assembleRelease
```
- 출력 APK: `android\app\build\outputs\apk\release\app-release.apk` → 배포명 `dist\CrBrowser_mobile_<버전>.apk`
