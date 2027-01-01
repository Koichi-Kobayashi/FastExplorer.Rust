# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.ko.md) · [공유 데이터 사양](README.ko.md)

두 파일을 같은 데이터 디렉터리에 둡니다. 저장소 루트의 FastExplorer.sqlite3는 이번 런타임 접근 대상에서 제외합니다. 아래 SQL은 WPF 초기화 코드에서 추출했으며 Rust의 include_str!로 가져와 실행합니다. 변경 시 두 언어로 각각 데이터베이스를 만들어 테이블, 열, 인덱스, 외래 키를 대조합니다.

- [data-v1.sql](data-v1.sql)에는 data.db의 DDL과 초기 시스템 태그 5개가 있습니다. meta에는 schema_version=1, app_name=FastExplorer, app_version=1.0.0, created_utc를 별도로 등록합니다. WPF의 schema_version은 TEXT 형식의 "1"입니다. user_version은 사용하지 않습니다. meta의 rust_tags_v1은 이전 Rust 태그를 가져왔다는 표시입니다.
- [widths-v1.sql](widths-v1.sql)은 folder_column_widths.db에 해당합니다. folder와 column_id가 복합 기본 키이고 너비는 REAL, modified와 accessed는 UTC 틱입니다. WPF는 폴더 수를 10,000개로 제한합니다. Rust는 첫 설정 알림 후에 읽고 알려진 열만 갱신합니다. 일반 드라이브 경로와 UNC가 대상입니다. WPF의 환경 변수 확장 및 경로 별칭 처리와 완전히 일치하는지는 확인하지 않았습니다.

## 데이터 해석

|대상|규칙|
|---|---|
|tag_keys|INTEGER 형식의 tag_key_id, UNIQUE 제약이 있는 key, 표시 이름은 각각 별개임. 색은 #RRGGBB, 순서는 정수, is_system은 0/1. 시스템 태그와 할당된 태그의 삭제는 거부|
|tags|tag_key_id를 참조함. owner가 SQL NULL인 행만 공유 태그임. 소유자가 있는 연결을 일괄 삭제하지 않음|
|tag_assignments|path와 tag_id가 복합 기본 키임. 할당 시각은 CURRENT_TIMESTAMP의 UTC 표현을 사용. 태그 이름을 바꿔도 할당 시각은 변경하지 않음|
|folder_stats, keyword_rules, move_penalties|기존 열, 데이터, 제약 조건을 유지함. Rust의 통계 학습 처리는 범위에서 제외|
|날짜|meta.created_utc는 UTC 왕복 형식. 기존 태그의 created_utc와 assigned_utc는 SQLite UTC 문자열|
|데이터 정렬|DDL 키의 기본 정렬 규칙은 BINARY. 필요한 SQL을 실행할 연결에 WINDOWS_PATH와 ORDINAL_NOCASE를 등록함. C#은 OrdinalIgnoreCase, Rust는 CompareStringOrdinal을 사용함. OS별 예외적인 대소문자 변환은 추가 검증 필요|
|열거형과 GUID|v1 SQL 열에 별도 표현 형식이 없음. 프로세스 내부의 열거형 값을 자체 정수로 추가하지 않음|

외래 키와 인덱스는 SQL을 참고하세요. v1에는 트리거, 뷰, FTS 가상 테이블, 자체 CHECK 제약 조건이 없습니다. SQLite 확장 로드도 필수가 아닙니다. 이전 Rust의 tags-v1.txt 파일은 그대로 두고 이름을 대조해 태그와 연결 정보를 한 번만 가져옵니다. 같은 이름의 태그에서 색상 등이 충돌하면 기존 데이터베이스를 우선합니다.
