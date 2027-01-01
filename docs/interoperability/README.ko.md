# Fast Explorer의 WPF·Rust 버전 간 상호 운용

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

[README](../../README.ko.md) · [설계와 로드맵](../architecture.ko.md) · [이전 Windows Reactor 버전 조사 기록](../reactor-limitations.ko.md)

이 문서 모음이 공통 사양의 기준입니다. Windows 11 x64에서 WPF `6dd0b8c`과 Rust `7e6308f`을 바탕으로 한 개발 버전을 대상으로 합니다.

**현재 단계에서는 격리된 프로필을 사용한 평가용입니다.** 일반 실행 시 Rust 제품 코드는 기존 WPF 버전의 설정과 데이터베이스를 읽고 씁니다. WPF 쪽 변경 사항은 FastExplorer 저장소에 반영됐습니다. [검증 재현용 패치](wpf.patch)는 기준 커밋에서 검증용 사본을 만들 때 사용합니다. 변경이 반영된 작업 트리에 다시 적용할 필요는 없습니다. 수정 전 WPF 버전은 공통 충돌 방지와 대기 관리에 참여하지 않습니다. 실제 데이터로 두 버전을 동시에 사용하기 전에 [배포 및 롤백](compatibility-policy.ko.md)을 확인하세요.

|목적|참고 자료|
|---|---|
|공통 기반의 초기 구현과 당시 테스트 및 측정 결과|[일본어 구현 및 검증 보고서](report.md)|
|저장 위치, 속성, 기본값, 알 수 없는 항목, 기록, 상호 배제|[설정 및 즐겨찾기](settings-schema.ko.md)|
|탭, 그룹, 화면 분할과 저장 충돌|[세션](session-schema.ko.md)|
|테이블, 형식, 제약 조건, 초기 데이터|[SQLite](sqlite-schema.ko.md), [태그 DDL](data-v1.sql), [열 너비 DDL](widths-v1.sql)|
|잠금, WAL, 연결 및 마이그레이션|[동시 사용](sqlite-concurrency.ko.md), [SQLite 빌드 정보](sqlite-options.txt)|
|구현 선택, 요청 형식, IPC 및 실패 처리|[실행](launch-protocol.ko.md)|
|창을 닫을 때의 동작, WPF에 알림, Windows 로그인|[Rust 종료와 WPF 대기](resident-process.ko.md)|
|테스트 재현 및 미검증 사례|[테스트 목록 (일본어)](test-matrix.md)|

## 실제 데이터를 사용하지 않고 실행하기

[빌드 및 검증 절차 (일본어)](test-matrix.md)에 따라 검증용 실행 파일을 준비한 뒤 다음과 같이 새 프로필을 만듭니다. 로컬의 검증용 빌드를 실행합니다. 개발용 실행기는 설정 화면이나 Windows 시작 프로그램 등록을 변경하지 않습니다.

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

세션 복원을 확인할 때는 `-Folder`를 생략합니다. Rust 버전은 `-NewWindow` 유무와 관계없이 독립적으로 실행되며 창을 닫으면 종료됩니다. WPF 버전에서 빠른 재시작을 켜도 Rust 버전은 대기하지 않습니다.

두 프로세스는 같은 FAST_EXPLORER_SETTINGS_DIR을 사용합니다. 파일 작업은 반드시 검증용 폴더 안에서만 하세요. 설정 저장 위치를 격리해도 운영 체제의 파일 접근 권한은 제한되지 않습니다.
