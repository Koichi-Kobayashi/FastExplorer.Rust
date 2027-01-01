# 실행 요청 v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="launch-protocol.es.md">Español</a> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.ko.md) · [공유 데이터 사양](README.ko.md)

[구현 선택과 인수](#launch) · [실행 인수 비교표](#arguments) · [구현별 통신](#ipc) · [보장 범위의 한계](#limits)

<a name="launch"></a>

## 구현 선택과 인수

개발용 [Start-Interop.ps1](../../scripts/Start-Interop.ps1)은 격리된 프로필의 `launch.json`에서 `{"DefaultImplementation":"WPF"}`를 읽습니다. 값은 WPF 또는 Rust이며 파일이 없으면 WPF를 사용합니다. 명시한 -Implementation이 우선합니다. 알 수 없는 구현을 exe 경로로 해석하지 않습니다. 일반 제품 실행 시 이 파일을 읽는 공통 실행기, 설정 화면, Store 배포는 범위에 포함되지 않습니다.

```text
--fast-launch-v1 WPF|Rust <32자리 16진수 GUID> Open|NewWindow [폴더 절대 경로]
```

- 인수는 하나씩 전달합니다. 요청 ID는 32자리 16진수 GUID이며 마지막에 폴더 절대 경로를 선택적으로 지정할 수 있습니다. 대상이 현재 구현과 다르거나, v1 인수가 잘못됐거나, 상대 경로이면 종료 코드는 2입니다. 요청 ID는 진단용이며 영구적인 중복 제거에는 사용하지 않습니다. 실행 대상을 다른 구현으로 자동 전환하지 않습니다.
- WPF의 `Open`은 대기 중인 WPF 인스턴스를 찾습니다. 요청을 수락하면 호출 프로세스가 종료되므로 시작한 프로세스와 창을 표시하는 프로세스의 ID가 다릅니다. 대기 중인 인스턴스가 없거나 요청이 거부되거나 통신에 실패하면 새 창을 표시합니다. `NewWindow`는 전달을 생략합니다.
- Rust는 `Open`과 `NewWindow` 모두 독립 프로세스에서 창을 엽니다. 인수 없이 일반 실행하거나 폴더를 지정해도 같습니다. 탭 전송이나 언어 변경 같은 내부 처리는 전용 진입점을 사용합니다. v1은 파일 실행, 파일 연결, 임의 명령, 업데이트 요청을 전달하지 않습니다.

<a name="arguments"></a>

## 실행 인수 비교표

| 용도 | WPF 버전 | Rust 버전 |
| --- | --- | --- |
| 일반 실행 | 인수 없이 실행하거나 폴더 지정. WPF 대기 창 재사용 가능 | 같은 인수로 항상 독립 실행 |
| 개발용 실행기 | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| 별도 창에서 탭 열기 | `--single-tab [위치] [--position X,Y]` | 이 형식도 허용. 위치를 생략하면 홈을 열며 저장된 일반 세션을 복원하거나 덮어쓰지 않음 |
| Rust 내부 탭 전송 | 사용하지 않음 | `--receive-tab [--position X,Y]` 및 표준 입력. 위치는 물리 픽셀 |
| Rust 내부 언어 변경 후 재시작 | 사용하지 않음 | `--restart-window` 및 표준 입력 |
| Store 업데이트 후 재개 | `--store-restart` | `--rust-store-restart-v1` 및 전용 재개 티켓. WPF용 티켓은 받지 않음 |
| 로그인 시 대기 | `--startup-task` | 이 인수는 거부 |
| 보조 프로세스 | `--shell-overlay-worker` | `--shell-icon-worker`, `--network-worker`. WPF용 인수는 거부 |

`--single-tab`은 WPF 내부 호출과의 호환성을 위한 인수입니다. Rust는 드라이브 및 UNC 절대 경로와 인식된 가상 경로만 허용합니다. 위치 중복, 알 수 없는 플래그, 장치 경로, 잘못된 좌표는 종료 코드 2로 거부합니다. 위치는 음수와 소수도 지원하며 WPF 논리 좌표를 시스템 DPI 기준으로 물리 픽셀로 바꾸고 가장 가까운 화면 안에 맞춥니다. `--position`만 단독으로 사용하면 거부합니다. 일반 실행에는 내부 인수가 필요하지 않습니다.

<a name="ipc"></a>

## 구현별 통신

두 구현은 실행 인수를 공유합니다. 시작할 때 대기 중인 창을 재사용하는 통신은 WPF 내부에서만 이루어집니다.

**WPF**는 이름과 세션이 같은 프로세스 중에서 `Local\FastExplorer.Resident.{scope}.{pid}` 이벤트가 신호 상태인 후보를 찾습니다. SID 문자열, 세션 번호, 대문자로 변환한 exe 절대 경로를 세로줄로 연결한 뒤 UTF-8 바이트열의 SHA-256을 구합니다. 대문자 16진수 결과의 첫 24자리가 scope입니다. 검증용 저장 위치를 지정한 경우에만 해시 계산 전에 세로줄과 대문자로 변환한 저장 위치의 절대 경로를 덧붙입니다.

파이프 이름은 `FastExplorer.Resident.{scope}.{pid}`입니다. CurrentUserOnly를 사용하며 연결 대기는 150 ms, 송신 측 전체 제한 시간은 2초, 수신 측은 1.5초입니다. 4바이트 리틀 엔디언 부호 있는 길이와 최대 32,768바이트의 페이로드로 구성됩니다. 페이로드의 처음 2바이트는 버전 1과 경로 유무 0/1이며 나머지는 UTF-8입니다. 1바이트 응답의 1은 수락, 0은 거부입니다. 기존 shell: 및 tag:는 WPF 내부에서만 처리합니다.

**Rust**는 기본 화면을 처음 표시하는 데 성공했을 때만 같은 프로필로 대기 중인 WPF에 [`.Retire.WPF` 이벤트](resident-process.ko.md)로 알립니다. 종료 여부는 WPF가 판단합니다. 이미 열린 Rust 창으로 탭을 옮기는 통신은 이 알림이나 실행 요청과 별개입니다.

<a name="limits"></a>

## 보장 범위의 한계

동일한 사용자, 세션, 프로필을 경계로 합니다. 이벤트 자체는 송신자의 서명을 입증하지 않습니다. 다른 사용자의 연결, 같은 사용자의 다른 프로세스에 의한 사칭, PID 재사용, 응답 손실은 포괄적으로 테스트하지 않았습니다. WPF 파이프에서는 수락 직후 응답이 사라지면 중복 처리가 발생할 수 있습니다. 정식 실행기에는 수신 측 요청 ID 기록, 결과 조회, 송신자 토큰·패키지 ID와 접근 권한 검사를 추가하고 기존 통신 방식 그대로 재전송하지 않습니다.
