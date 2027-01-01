# Rust 종료와 WPF 대기

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="resident-process.es.md">Español</a> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.ko.md) · [공유 데이터 사양](README.ko.md)

## Rust 실행 및 종료

Rust는 일반 실행, 폴더 지정, [실행 요청 v1](launch-protocol.ko.md)의 `Open`과 `NewWindow` 모두 독립된 프로세스에서 창을 엽니다. 기존 창에 실행 요청을 전달하지 않으며 각 창을 따로 닫을 수 있습니다. 창을 닫으면 [세션 저장 조건](session-schema.ko.md)에 따라 저장을 마친 뒤 해당 프로세스를 종료합니다. 알림 영역으로 최소화하거나 숨김 상태로 대기하거나 로그인할 때 미리 실행하지 않습니다.

`window_settings.json`의 `KeepRunningInBackground`는 WPF 전용입니다. Rust는 `true`, `false` 또는 키가 없는 상태를 그대로 유지합니다. 이전 Rust의 `preferences-v1.txt`에 `resident=true`가 남아 있어도 대기하지 않습니다.

## 같은 프로필로 대기 중인 WPF에 알림

1. 이 기능을 지원하는 WPF는 숨김 상태로 대기하는 동안에만 사용자, Windows 세션, 설정 저장 위치의 조합마다 Mutex 하나를 소유하고 종료 판단용 자동 재설정 이벤트를 만듭니다. 이벤트 이름은 `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF`입니다. SID는 사용자 SID의 이진 값을 대문자 16진수로 나타낸 값이고 hash는 [설정 저장](settings-schema.ko.md) 때와 같은 `window_settings.json`의 경로 식별자입니다.
2. Rust는 실행 후 기본 화면이 처음 정상적으로 표시될 때 딱 한 번 [기존 이벤트를 열어 알립니다](../../src/interop/launch.rs). 인수를 거부했거나 표시 전에 실패했을 때, 시작 시간을 측정할 때는 알리지 않습니다. 대기 중인 인스턴스나 알림 기능이 없어도 일반 실행을 계속합니다. Rust는 대기 권한을 획득하거나 이벤트를 새로 만들거나 WPF 종료를 기다리지 않습니다.
3. 알림을 받으면 WPF가 Dispatcher에서 같은 대기 권한을 소유하고 있는지와 숨김 상태인지를 다시 확인합니다. 여전히 대기 중이고 업데이트나 종료 절차에 들어가지 않았을 때만 WPF가 스스로 정상 종료합니다. 표시 중인 창, 이미 복귀한 창, 다른 대기 상태로 전환된 창은 종료하지 않습니다.

이 알림은 창 전송이나 쓰기 상호 배제를 보장하지 않습니다. 설정 경로가 다르거나 이벤트를 지원하지 않는 이전 WPF에서 전환할 때는 [호환성 정책](compatibility-policy.ko.md)을 참고하세요. 이전 WPF가 반대 방향의 `.Retire.Rust`를 찾아도 현재 Rust는 수신용 이벤트를 만들지 않습니다.

## WPF 빠른 재시작과 Windows 로그인

WPF의 `Open`은 같은 WPF의 대기 인스턴스에 연결할 수 있습니다. 창을 다시 표시하거나 트레이 등록에 실패하거나 종료하면 대기 권한을 해제합니다. 다시 표시한 뒤에도 미리 보기용 트레이 아이콘이 남을 수 있으므로 아이콘 수와 대기 권한 소유자 수는 별도로 셉니다.

WPF의 `FastExplorer.Msix/Package.appxmanifest`에 있는 `FastExplorerStartup`는 기본적으로 비활성화되어 있습니다. `--startup-task`와 사전 실행 예약은 WPF 전용이며 Rust는 이 인수를 거부합니다.
