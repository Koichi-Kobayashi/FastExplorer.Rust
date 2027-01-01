# 설정 및 즐겨찾기

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.ko.md) · [공유 데이터 사양](README.ko.md)

[열 파일 선택](#locations) · [공유 및 일회성 마이그레이션](#migration) · [형식과 읽기](#format) · [WPF 속성 목록](#properties) · [저장 프로토콜](#save) · [즐겨찾기](#favorites)

<a name="locations"></a>

## 열 파일 선택

|실행 방법|window_settings.json과 favorites.json의 저장 위치|
|---|---|
|로컬에서 실행하는 WPF 버전, 패키지 외부의 Rust 버전|일반적으로 %LOCALAPPDATA%\FastExplorer|
|Microsoft Store의 WPF 버전|논리 경로는 동일함. 실제 파일은 일반 위치와 %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer 두 곳에 있을 수 있음|
|Rust 버전에서 환경 변수 FAST_EXPLORER_SETTINGS_DIR을 지정|지정한 절대 경로. Rust 전용 txt와 데이터베이스 참조 위치도 함께 전환됨|

Windows 11에서는 MSIX 가상화로 인해 새 파일이 패키지 전용 영역에 만들어질 수 있습니다. 읽을 때는 전용 영역을 우선하고 그곳에 없는 파일은 일반 위치에서 찾습니다. 기존 파일을 직접 갱신할 때와 임시 파일을 만들어 교체할 때 결과가 다를 수 있습니다. 설치 순서만으로 판단하지 말고 **파일별로** 실제 위치를 확인하세요. [Microsoft 가상화 사양](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization)도 참고하세요.

두 버전이 같은 실제 파일을 열면 설정을 공유할 수 있습니다. 일반 실행한 Rust 버전은 패키지 전용 영역을 찾지 않습니다. 양쪽에 JSON이 있어도 수정 시각으로 고르거나 자동으로 병합하지 않습니다. 설정 위치를 바꾸는 명령줄 인수는 없습니다. 폴더를 실행 인수로 넘기면 그 위치가 열리므로 세션을 확인할 때는 인수 없이 새로 실행하세요.

<a name="migration"></a>

### 공유 및 일회성 마이그레이션

- 설정을 **공유**하려면 실제 파일과 상호 배제에 쓰이는 경로를 모두 맞춰야 합니다. 호환 작업을 마친 두 구현은 파일별로 이름이 지정된 뮤텍스(Mutex)를 사용합니다. 패키지 내부의 논리 경로와 외부에서 지정한 리디렉션 대상은 잠금 이름이 다릅니다. 이미 배포된 이전 버전의 저장 처리도 공통 상호 배제와 변경분 저장에 참여하지 않을 수 있습니다. 동시 쓰기를 피하려면 트레이에서 대기 중인 WPF 또는 이전 Rust 버전까지 한쪽을 종료한 뒤 전환하세요. 이미 열린 화면의 변경이 다른 쪽에 즉시 반영된다는 보장은 없습니다.
- **한 번만 이전**할 때는 두 버전을 모두 종료하고 원본과 대상을 백업하세요. 전용 영역과 일반 위치를 파일별로 대조하고 선택한 JSON의 사본을 별도의 빈 디렉터리에 둡니다. 필요한 Rust 전용 보조 설정은 보존하고 실행할 프로세스에만 환경 변수를 지정합니다. Store 버전의 원본을 직접 가리키면 Rust 종료 시 원본에 다시 씁니다. 사용자 전체에 적용되는 환경 변수는 바꾸지 마세요. StoreProfile은 사용자가 지정할 수 있는 이름의 한 예이며 별도로 처리하지 않습니다.
- 세션은 분할 여부, 좌우 탭의 순서·선택·잠금·그룹 ID를 함께 검증합니다. 즐겨찾기와 기록은 따로 대조합니다. 정상 종료와 재시작을 확인할 때까지 백업을 유지합니다. 태그와 위치별 열 너비 데이터베이스는 JSON 마이그레이션에 포함되지 않습니다.

향후 두 구현을 MSIX에 함께 넣을 때는 같은 패키지 ID와 가상화 설정에서 양쪽의 읽기·쓰기와 갱신 전후의 실제 파일을 검증합니다. 저장 위치를 바꿀 때는 사용자가 이전을 선택한 경우에만 후보를 조사하고 양쪽에 데이터가 있으면 요약을 보여 주고 선택을 요청합니다. 별도 영역에서 검증한 뒤 전환하고 실패 시 복원할 수 있게 합니다.

<a name="format"></a>

## 형식과 읽기

기본 공유 위치는 `%LOCALAPPDATA%\FastExplorer`입니다. 검증할 때는 두 프로세스에서 `FAST_EXPLORER_SETTINGS_DIR`에 같은 절대 경로를 지정합니다. 상대 경로는 거부됩니다. 기존 WPF 버전의 `window_settings.json`은 UTF-8로 인코딩된 개체이며 키는 대소문자를 구분합니다. 버전 번호를 추가하지 않습니다. 읽을 때 BOM, 주석, 후행 쉼표를 허용합니다. 날짜와 시각의 표시 형식은 열거형 값이고 기록의 시각은 UTC 틱입니다. 경로는 Windows 문자열에 JSON 이스케이프를 적용합니다. 기존 WPF의 시스템 설정이나 사용자의 실제 파일을 검색해 데이터를 보완하지 않습니다.

Rust는 `%LOCALAPPDATA%\FastExplorer.Rust`의 preferences-v1, library-v1, columns-v1, session-v1 txt 파일을 로컬 보조 데이터로 유지합니다. 공유 설정에 명시된 항목을 우선합니다. 기존 미지원 항목과 향후 추가될 열거형 값은 다시 저장할 때 원래 노드를 그대로 둡니다. 알 수 없는 값과 UI 기본값을 구분하기 위해 불러온 UI 표현과 편집 후의 UI 표현을 비교해 변경분을 구합니다. 공백, 속성 순서, 주석 보존은 보장하지 않습니다. 중복 키가 있는 JSON은 지원하지 않습니다.

사이드 메뉴를 열었는지는 `IsNavigationPaneOpen`으로 공유합니다. WPF 버전에서는 펼친 너비가 `OpenPaneLength="250"`으로 고정되므로 Rust 버전에서는 펼친 너비만 `preferences-v1.txt`의 `sidebar_width`에 저장합니다. 세로 탭 너비는 계속 좌우에 각각 `LeftSideTabWidth`와 `RightSideTabWidth`를 사용합니다.

<a name="properties"></a>

## WPF 속성 목록

표의 기본값은 WPF에서 WindowSettings를 초기화할 때의 값입니다. 모든 속성은 생략할 수 있습니다. null 허용이 명시된 항목에만 null을 새로 출력합니다. 탭 배열 순서와 그룹 ID는 [세션](session-schema.ko.md)을 참고하세요.

|키|형식 및 기본값|Rust에서의 의미|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|복원 위치. 숫자가 아닌 값은 문자열로 표시|
|State|정수 0|0은 보통, 2는 최대화. 최소화 상태는 보통으로 복원|
|SettingsWindowPlacement|object? null|설정 대화 상자 위치는 구현별로 관리하며 WPF 값은 유지|
|ShowWindowBorder|bool true|다중 창 테두리|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|색 이름, 기본색, 막대 색, 강조색. 프리셋과 개별 RGB 값을 지원|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] 빈 배열|탭 순서|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] 빈 배열|잠금|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] 빈 배열|소속 그룹|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] 빈 배열|그룹 순서|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|선택한 탭|
|IsSplitPaneEnabled|bool false|좌우 분할|
|LeftSideTabWidth, RightSideTabWidth|double 180|세로 탭 너비|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|세로 탭 스크롤 위치|
|DisplayDensity|string Standard|Compact, Standard, Comfortable. 이전 정수 값 0,1,2도 읽음|
|SideTabInsertionPosition|int 0|맨 끝 0, 선택한 탭 바로 뒤 1|
|FolderSortMode|int 0|항상 폴더 우선 0, 파일 탐색기 순서 1|
|TabDisplayMode|int 0|위쪽 0, 옆쪽 세로 탭 1|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|눈금선|
|KeepRunningInBackground|bool false|[WPF 전용 빠른 재시작](resident-process.ko.md). Rust는 설정 및 저장 변경분에 포함하지 않고 true, false, 키가 없는 상태를 그대로 유지|
|IsTouchpadHistorySwipeEnabled|bool false|살짝 밀기|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|항상 0, 탭이 많을 때 1, 중지 2. 임곗값은 2~100|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|경로와 불투명도. Rust는 0.125와 같은 불투명도 소수 값을 유지|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|두 축 모두 Start(위·왼쪽), Center(가운데), End(아래·오른쪽)를 사용. 오른쪽 아래는 둘 다 End. 이전 Rust 버전의 Top/Bottom, Left/Right도 읽을 수 있음|
|LanguageCode|string ja-JP|언어 코드. 변경하지 않으면 알 수 없는 값도 유지|
|ContextMenuType|int 2|WPF 전용. UseFastExplorerContextMenu는 JsonIgnore|
|ContextMenuFavorites|string[] 빈 배열|지원하는 BuiltIn 식별자. 미지원 식별자도 유지|
|ShowLegacyContextMenu|bool true|기존 메뉴 표시 여부|
|DateFormat|int 0|App 0、System 1、Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|WPF의 개수 설정을 사용|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] 빈 배열|기록 및 이전 형식의 경로|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|홈의 각 섹션|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|명령 모음과 선택 범위|
|DetailsColumns|object[] 빈 배열|Id:string, Width:double, DisplayIndex:int, IsVisible:bool. 공통 열은 Name, Size, Extension, LastModified, CloudStatus, TagsText. FullPath는 태그 보기에, OriginalPath와 DeletedDate는 휴지통 보기에 적용. 만든 시각은 Rust 전용|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|탐색 창 열기와 닫기|

일반 창 설정에는 압축 형식, 확장자 숨기기, 숨김 파일, Windows 로그인 시 실행 등록을 나타내는 별도 키가 없습니다. 정의되지 않은 키는 만들지 않습니다. WPF는 위치별 데이터베이스와 DetailsColumns 두 단계로 열 너비를 관리합니다. Rust는 데이터베이스의 폴더별 너비, 공유 설정의 DetailsColumns.Width, 해당 열의 기본값 순으로 적용합니다.

상태 열은 OneDrive에서만 표시합니다. 새 설정, 열 초기화, 이전 5열 형식, CloudStatus 위치가 없는 WPF 설정에서는 이름 열 바로 뒤에 둡니다. 명시된 DisplayIndex와 Rust 7열 형식의 저장 순서는 이전 기본 순서와 같아도 그대로 따릅니다. 공유 설정에 명시된 값이 있으면 우선합니다. columns-v1.txt의 열 너비 순서는 표시 순서와 무관한 고정 순서이므로 바꾸지 않습니다.

<a name="save"></a>

## 저장 프로토콜

1. 대상 파일별로 절대 경로를 .NET의 Path.GetFullPath 및 ToUpperInvariant와 같은 방식으로 처리한 뒤 UTF-8 바이트열의 SHA-256을 구합니다. 이 값을 64자리 대문자 16진수로 `Local\FastExplorer.SettingsWrite.` 뒤에 붙입니다. 이름에는 확장자도 포함합니다. 짧은 경로는 기존 부모 디렉터리까지 긴 이름으로 확장합니다. 기호 링크는 해석하지 않습니다.
2. 소유권 획득은 최대 2초 기다립니다. 버려진 Mutex는 획득 성공으로 처리하고 [Windows 대기 결과](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject)에 따라 반드시 최신 파일을 다시 읽습니다. 획득한 스레드에서 finally 또는 Drop으로 해제합니다. Rust는 설정 스레드에서 저장하며 WPF 앱은 스냅샷을 만들어 순서가 보장된 백그라운드 대기열로 저장합니다. WPF 앱 외부에서 서비스를 이용하면 동기적으로 저장합니다. 종료 시 남은 작업을 기다립니다.
3. 변경한 항목만 최신 JSON에 반영합니다. 중첩된 항목은 현재 노드를 기반으로 하고 그룹과 열은 Id로 대응시킵니다. 같은 설정의 변경은 마지막으로 저장한 쪽을 채택합니다. 기록은 Path별로 AccessCount 증가분과 LastAccessedUtcTicks 최댓값을 반영합니다. Rust의 폴더 방문 수는 잠금 안에서 직접 더합니다.
4. 같은 디렉터리에 고유한 임시 파일을 만들고 기록한 뒤 버퍼를 비웁니다. WPF는 새 파일이면 Move, 기존 파일이면 Replace를 사용하고 Rust는 Windows의 rename으로 교체합니다. 공유 위반과 잠금 위반에만 10, 30, 60 ms 후 재시도합니다. 남아 있는 tmp는 본 파일로 읽지 않습니다.
5. JSON이 손상되면 Rust에서 덮어쓰지 않습니다. WPF는 잠금 안에서 손상 여부를 다시 확인한 뒤 .bak로 백업합니다. 백업할 수 없으면 원본 저장을 거부합니다. 알 수 없는 형식, 중복 키 또는 유니코드가 아닌 경로가 있으면 자동으로 복구하지 않고 조사합니다.

<a name="favorites"></a>

## 즐겨찾기

`favorites.json`은 배열입니다. Id는 GUID 문자열, Name과 Path는 문자열, NameResourceKey는 선택적 문자열, IsPinned는 bool이며 생략하면 true입니다. 이름이 지정된 Mutex 규칙을 파일별로 동일하게 적용합니다. Rust는 작업한 절대 경로의 레코드만 갱신하거나 삭제합니다. WPF는 저장 시점의 Id와 경로에 맞춰 갱신합니다. 일부 Shell 가상 항목과 지역화 키는 Rust에서 편집할 수 없습니다.
