# Windows Reactor 0.100.0 조사

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.ko.md) · [설계와 로드맵](architecture.ko.md) · [공유 데이터 사양](interoperability/README.ko.md)

> Windows Reactor를 사용하던 이전 버전(`4826d90`)의 조사 기록입니다. 현재 버전은 [egui와 eframe](architecture.ko.md)을 사용합니다. 아래 Windows App Runtime 요구 사항은 이전 버전에만 적용됩니다.

Cargo에 게시된 `windows-reactor 0.100.0`으로 버전을 고정했습니다. 배포된 크레이트의 `.cargo_vcs_info.json`이 가리키는 Microsoft 커밋은 `a57cc321bfdbac6bb98c488ba49f399da8fcb98a`입니다. 개발 브랜치의 `window_frame` 등은 공개 버전과 다릅니다. [공개 API](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [해당 커밋의 예제](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| 항목 | 0.100.0에서 선택한 방식 |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Component에 형식이 지정된 Message를 정의하고 ViewContext에서 컨트롤 이벤트를 연결 |
| 백그라운드 처리 | `spawn_background_with_rejection`과 `CancellationToken` |
| WindowRef | 공개 인터페이스는 주로 창 열기와 닫기를 지원함. 원시 HWND나 임의의 XAML 개체를 가져오는 공개 API는 없음 |
| TitleBar, TabView, 도구 모음 | 제목과 탭은 네이티브 컨트롤을 사용. 도구 모음은 WPF 버전 배치에 맞춰 Grid와 Button으로 구성. 행과 도구 모음에서는 아이콘이나 글자와 클릭용 버튼을 겹쳐 버튼 안쪽 여백으로 내용이 잘리는 것을 방지 |
| NavigationView, SplitView | 콘텐츠와 탐색 창을 자유롭게 구성할 수 있어 SplitView를 사용 |
| TreeView | 0.100.0에서는 항목 호출 이벤트를 받을 수 있음. 계층마다 펼치기 버튼을 두고 펼칠 때 하위 폴더를 불러옴 |
| ListView, ItemsRepeater, VirtualSource | 공개 버전의 ListView에 VirtualSource를 설정할 수 없어 높이가 제한된 ScrollViewer 안에 ItemsRepeater를 배치. 선택은 앱이 관리 |
| BreadcrumbBar | 네이티브 이동 경로 표시줄로 상위 계층으로 이동. 공개 API의 클릭 알림이 표시 문자열을 반환하므로 이름이 같은 계층은 표시 레이블로 구분하고 실제 이동에는 원래 PathBuf를 사용 |
| KeyAccelerator | Ctrl+R은 공개 API를 사용. 키와 보조 키 종류에 제한이 있어 Ctrl+T 등에는 이 앱의 UI 스레드에만 적용하는 Win32 후크를 사용 |
| 상황에 맞는 메뉴 | 이 버전의 Reactor 메뉴는 일반 클릭으로 열리므로 파일 행의 오른쪽 클릭에는 Win32 팝업 메뉴를 사용. 파일 탐색기가 등록하는 추가 Shell 확장 메뉴는 제외 |
| 끌어서 놓기 | Reactor의 Border가 받은 StorageItems를 Shell 복사 작업에 전달. 시제품에서는 파일 탐색기 등에서 끌어온 항목을 받도록 구현 |
| 밝은 테마와 어두운 테마, Mica | `WindowVisuals`로 Mica를 지정. `on_color_scheme`으로 WPF 버전의 기본 색을 전환. 불투명한 목록과 작업 모음은 배경에 영향을 받지 않음 |
| 배포 | 프레임워크 종속 방식. 0.100.0에 포함된 메타데이터의 최소 요구 사항은 x64 Runtime 2.4.0. 같은 버전의 `windows-reactor-setup::as_self_contained`로 자체 포함 배포를 선택할 수 있음 |

백그라운드 처리와 가상화 방식은 고정한 커밋의 `virtual/src/lib.rs`와 `samples/examples/async_state.rs`을 참고했습니다. 배포된 프레임워크에서는 네이티브 요소에 접근할 수 없어 연동 범위가 제한됩니다. 자체 COM 바인딩이나 Windows Reactor 내부 구조에 의존하는 방식은 로드맵에 포함하지 않았습니다. [가상화 예제](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [런타임 배포 절차](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

파일 탐색기와 같은 수준으로 지원하려면 임의의 Shell 확장이 제공하는 상황에 맞는 메뉴, 파일별 오버레이와 축소판, 선택 상태 읽어 주기 기능을 추가로 구현하고 검증해야 합니다. Home/End 스크롤, Ctrl+A, Ctrl+T/W/Tab, 이름 변경 중 Esc는 실제 기기에서 확인했습니다. 파일 탐색기와의 클립보드 작업, 휴지통, 끌어서 놓기의 전체 흐름은 실제 기기에서 검증하지 못했습니다.
