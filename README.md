# CrBrowser

Rust + Win32 + WebView2 기반의 초경량·초고속 Windows 네이티브 웹 브라우저입니다.

## 주요 특징
- **초고속 실행**: 약 1.5 MB 순수 Rust 네이티브 바이너리 — .NET 런타임/JIT 없이 즉시 창 표시
- **GitHub Releases 자동 업데이트**: 시작 시 백그라운드 체크 + 설정/메뉴 수동 확인 + 원클릭 자동 다운로드·설치 (`stickmongus/CrBrowser`)
- **모던 Chrome/Edge 스타일 UI**: 둥근 상단 탭, 실시간 파비콘, 탭 드래그 순서 변경, 탭 고정(Pin), 다크/미드나잇/라이트 테마 & 강조 색상
- **완벽한 다크모드 호환**: 외부 사이트 표준 캔버스 + 공식 `prefers-color-scheme` 동기화 + Chromium 네이티브 강제 다크모드(Auto Dark) 토글
- **화면 분할 (Split View)**: `Ctrl+Shift+S` 또는 툴바 버튼으로 좌우 동시 브라우징 (경계선 드래그 크기 조절 및 좌우 전환)
- **내장 광고 · 트래커 차단기 & 스마트 팝업 차단**: 네트워크 요청 차단 + 화면 광고 요소 숨김 + 사이트별 예외 관리
- **세션 & 창 상태 복원**: `Ctrl+Shift+T` 닫은 탭 복원, 이전 세션(백그라운드 탭 지연 로딩) 및 창 크기·위치·최대화 상태 자동 기억
- **자체 내부 페이지**: `crbrowser://newtab`, `crbrowser://bookmarks`, `crbrowser://history`, `crbrowser://downloads`, `crbrowser://settings`, `crbrowser://changelog`
- **편의 기능**: 영상 PiP, 우클릭·드래그 방지 해제, 모바일 뷰, 한글 번역, 창 항상 위(`Alt+T`), 개별·전체 음소거(`Ctrl+Shift+M`), 수동 메모리 최적화(`Ctrl+M`), 백그라운드 탭 자동 절전, 시크릿 창(`Ctrl+Shift+N`), 검색엔진 빠른 전환(`Alt+S`), 선택 텍스트 검색(`Ctrl+Shift+F`), 주소창 자동완성 화살표 탐색

## 빌드 및 설치파일 생성
```powershell
cargo build --release
iscc installer\CrBrowser.iss
```
- 실행 파일: `dist\CrBrowser.exe`
- 설치 파일: `dist\CrBrowser_setup2.0.1.exe`
