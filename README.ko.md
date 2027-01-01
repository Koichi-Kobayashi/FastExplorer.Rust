<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

<p align="center">
  <img src="docs/readme/ko/cover.jpg" width="100%" alt="Fast Explorer — Rust로 만든 Windows 11용 파일 관리자">
</p>

<p align="center">
  <strong>자주 쓰는 폴더는 탭으로 정리하고, 복사할 때는 원본 폴더와 대상 폴더를 나란히 띄워 보세요.</strong><br>
  Fast Explorer는 Rust로 개발 중인 Windows 11용 파일 관리자입니다.
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT 라이선스"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>다운로드 및 빌드</strong></a> ·
  <a href="docs/guide.ko.md">사용 가이드</a> ·
  <a href="CHANGELOG.ko.md">업데이트 내역</a> ·
  <a href="docs/performance.ko.md">성능 측정</a> ·
  <a href="docs/feature-matrix.ko.md">WPF 버전 이식 현황</a>
</p>

> [!IMPORTANT]
> **WPF 버전 사용자 안내** 일반적인 방법으로 실행하면 Rust 버전과 WPF 버전이 설정, 즐겨찾기, 탭, 태그, 열 너비를 공유합니다. 이미 배포된 WPF 버전에는 동시 쓰기로 인한 충돌을 방지하는 기능이 없습니다. 백그라운드에서 대기 중인 WPF 버전을 포함해 두 버전을 모두 종료한 다음 설정과 데이터베이스를 백업하세요. 처음에는 [테스트용 설정으로 실행](#try-it)하는 것이 좋습니다.

상세 감사 보고서는 일본어로 제공됩니다.

## 작업별로 탭 묶기

촬영지별 폴더는 ‘신슈 여행’ 그룹에, 편집과 원고 제출에 쓰는 폴더는 ‘가을 사진집’ 그룹에 모아 보세요. 탭을 마우스 오른쪽 버튼으로 클릭해 그룹의 이름과 색상을 지정하면, 그룹 제목을 클릭하는 것만으로 탭을 한꺼번에 접을 수 있습니다.

<img src="docs/readme/ko/tabs.jpg" width="100%" alt="밝은 테마에서 파란색과 주황색 세로 탭 그룹 옆에 표시된 가미코치 사진 목록">

제목 표시줄의 화살표를 누르면 탭을 선택했던 순서대로 되돌아갈 수 있습니다. <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>T</kbd>를 누르면 닫은 탭이 필터 조건과 스크롤 위치까지 함께 복원됩니다. [탭 사용법](docs/guide.ko.md#guide-vertical-tabs)

## 두 폴더를 나란히 보기

왼쪽에 사진 목록을 띄워 둔 채 오른쪽에서 사진집 원고를 제출할 폴더를 찾을 수 있습니다. 왼쪽과 오른쪽의 탭, 이동 기록, 선택 상태는 각각 독립적으로 유지됩니다.

<img src="docs/readme/ko/split.jpg" width="100%" alt="어두운 테마의 Fast Explorer 분할 창. 왼쪽에는 가미코치 사진, 오른쪽에는 사진집 제작 파일이 보입니다.">

도구 모음의 분할 버튼으로 화면을 나누거나 다시 합칠 수 있습니다. 파일 이름을 반대쪽으로 끌 때 <kbd>Ctrl</kbd>을 누르면 복사되고, 같은 드라이브 안에서 <kbd>Shift</kbd>를 누르면 이동합니다. 다른 드라이브에서 Rust 버전의 파일 목록으로 끌면 <kbd>Shift</kbd>를 눌러도 복사됩니다. [좌우 분할과 별도 창](docs/guide.ko.md#guide-split-view)

## 키보드로 사용해 보기

| 작업 | 조작 방법 |
| --- | --- |
| JPG 사진만 표시하기 | <kbd>Ctrl</kbd> + <kbd>F</kbd>를 누르고 `*.jpg`를 입력합니다. <kbd>Esc</kbd>로 필터를 해제합니다. |
| 이미지나 텍스트 내용 확인하기 | <kbd>Alt</kbd> + <kbd>P</kbd>로 미리 보기를 열고 <kbd>↑</kbd> <kbd>↓</kbd>로 파일을 바꿉니다. |
| 자주 쓰는 폴더로 분류하기 | 항목 하나를 선택하고 <kbd>Space</kbd>를 두 번 누릅니다. 이동할 폴더를 선택하고 <kbd>Enter</kbd>를 누릅니다. |
| 확장자를 유지한 채 이름 바꾸기 | <kbd>F2</kbd>로 해당 행에서 이름을 편집합니다. <kbd>Enter</kbd>로 확정하고 <kbd>Esc</kbd>로 취소합니다. |
| ZIP 또는 7z 압축 풀기 | <kbd>Ctrl</kbd> + <kbd>E</kbd>로 압축을 풀 위치를 지정합니다. <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd>로 스마트 압축 풀기를 실행합니다. |
| 오른쪽만 수정한 날짜순으로 정렬하기 | 좌우 분할 상태에서 `/R sort date`를 실행합니다. 명령어 목록은 `/help`로 확인합니다. |

[전체 키보드 단축키](docs/guide.ko.md#guide-shortcuts) · [색상 태그](docs/guide.ko.md#guide-tags) · [Git 상태 표시](docs/guide.ko.md#guide-overlays) · [실행 취소와 다시 실행](docs/guide.ko.md#guide-history) · [테마와 배경 이미지](docs/guide.ko.md#guide-settings)

<a id="benchmarks"></a>

## 항목이 10만 개인 폴더 열기

파일 목록을 읽고 정렬하는 작업은 백그라운드에서 진행하고 화면에 보이는 행만 그립니다. 항목이 10만 개인 폴더를 열어 둔 세션을 복원하면서 성능을 측정했습니다.

<table align="center">
  <tr>
    <th>파일 목록 읽기</th>
    <th>정렬</th>
    <th>실행 요청부터 렌더링 로그 기록까지</th>
    <th>처음 그린 행 수</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24행</strong> / 전체 100,000개 항목</td>
  </tr>
</table>

Windows 11 x64에서 Rust 버전의 `2ff73ad` 커밋으로 만든 Release 빌드를 사용했습니다. 탭 하나를 자세히 보기로 열고 Shell 아이콘을 활성화했습니다. 표의 시간은 웜 스타트 5회의 중앙값입니다. 렌더링 로그는 그리기 명령 구성이 끝나는 시점에 기록합니다. 그 이후 화면에 실제로 표시되거나 사용자가 조작할 수 있을 때까지 걸리는 시간은 포함하지 않습니다.

앱 프로세스의 작업 집합(Working Set) 중앙값은 **151.4 MiB**였습니다. 최신 WPF 버전과 동일한 조건에서의 비교는 아직 끝나지 않았습니다. [측정 조건, 전체 결과 및 재현 방법](docs/performance.ko.md#100k) · [설정 공유 도입 전후의 측정 결과](docs/performance.ko.md#shared-settings)

<a id="try-it"></a>

## 사용해 보기

### [v0.4.0 미리 보기 버전](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

`FastExplorer.exe`를 다운로드한 폴더에서 새 PowerShell 창을 열고 아래 명령을 실행하세요. 테스트 설정은 따로 저장됩니다. 파일 작업은 실제 파일에 적용되므로 복사본으로 테스트하세요. 테스트를 마치면 이 PowerShell 창을 닫으세요.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### 개발 환경

- Windows 11 x64와 OpenGL을 지원하는 그래픽 드라이버
- Visual Studio Build Tools의 ‘C++를 사용한 데스크톱 개발’ 워크로드, MSVC x64 도구 집합, Windows SDK
- rustup과 [Rust 1.100.1](rust-toolchain.toml)
- 아래 절차와 측정 스크립트에는 PowerShell 7을 사용합니다.

### 빌드 및 첫 실행

저장소의 루트에서 다음 명령을 실행합니다. `measurements` 아래에 전용 설정 폴더와 빈 작업 폴더를 만든 다음 [개발용 실행기](scripts/Start-Interop.ps1)로 Rust 버전을 새 창에서 엽니다.

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "빌드 실패" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

같은 설정으로 다시 실행하려면 같은 PowerShell 창에서 마지막 줄을 한 번 더 실행하세요. 설정 저장 위치를 분리해도 앱에서 파일을 변경하면 실제 파일에 그대로 반영됩니다. [WPF 버전과 함께 사용하기 전에](docs/interoperability/README.ko.md)

<details>
<summary><strong>Windows 11을 새로 설치한 PC에서 실행하기</strong></summary>

OpenGL을 지원하는 그래픽 드라이버가 설치된 PC에 `target\release\FastExplorer.exe`를 복사하세요. 실행할 PC에 Windows App Runtime, .NET, Rust를 설치할 필요는 없습니다.

실행 파일을 두 번 클릭해 일반 모드로 시작하면 `%LOCALAPPDATA%\FastExplorer`의 공유 데이터를 읽고 씁니다. 처음 열 폴더를 지정하려면 PowerShell에서 `& .\FastExplorer.exe 'C:\작업'`를 실행하세요. 예시 경로는 실제 폴더 경로로 바꾸세요.

영문과 숫자는 Segoe UI로, 일본어는 Yu Gothic UI로 우선 표시합니다. 일본어 글꼴이 없다면 Windows 언어 설정에서 추가하세요. Yu Gothic UI가 없으면 Meiryo UI, MS UI Gothic 순서로 찾습니다. 이모지는 단색으로 표시됩니다.

</details>

<details>
<summary><strong>품질 검사 및 대상 플랫폼을 지정한 빌드</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

대상 플랫폼을 지정하면 `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`가 생성됩니다. 함께 제공되는 스크립트는 대상 플랫폼을 생략했을 때 생성되는 `target\release\FastExplorer.exe`를 사용합니다.

</details>

## 프로젝트

[릴리스 절차](docs/release.md) · [배포용 PowerShell 스크립트](scripts/Publish-Release.ps1)

[Fast Explorer WPF 버전](https://github.com/Koichi-Kobayashi/FastExplorer)의 조작 방식을 유지하면서 Rust로 이식하고 있습니다. 화면은 [egui](https://docs.rs/egui/0.38.1/egui/)와 [eframe](https://docs.rs/eframe/0.38.1/eframe/)의 OpenGL 렌더링을 사용하며 파일 작업과 마우스 오른쪽 버튼 메뉴는 Windows Shell과 연동합니다.

[설계와 로드맵](docs/architecture.ko.md) · [기능 목록](docs/feature-matrix.ko.md) · [공유 데이터 사양](docs/interoperability/README.ko.md) · [이전 Windows Reactor 버전 조사 기록](docs/reactor-limitations.ko.md)

[MIT 라이선스](LICENSE)
