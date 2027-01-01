# SQLite 동시 사용

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <strong>한국어</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.ko.md) · [공유 데이터 사양](README.ko.md)

일반 읽기·쓰기에는 설정용 Mutex를 사용하지 않습니다. data.db는 [SQLite의 WAL](https://sqlite.org/wal.html)과 [트랜잭션](https://sqlite.org/lang_transaction.html)을 사용합니다. 공유 데이터베이스는 같은 기기의 로컬 디스크에 둡니다. 사용 중인 데이터베이스의 db 파일만 복사하거나 -wal 또는 -shm을 수동으로 삭제하지 마세요.

- Microsoft.Data.Sqlite 10.0.16, SQLitePCLRaw.lib.e_sqlite3 2.1.14(실측 SQLite 3.54.0). WPF는 기존 연결 풀을 사용합니다. 기본 명령 제한 시간은 태그 서비스 30초, 열 너비 2초입니다. 데이터베이스 초기화 연결은 기존 synchronous=NORMAL 설정을 사용하고 공유 태그의 일반 연결은 외래 키를 활성화합니다.
- rusqlite 0.44.0, libsqlite3-sys 0.41.0의 bundled 버전(실측 SQLite 3.55.0). Rust는 설정 스레드별로 태그용 연결을 재사용합니다. busy_timeout은 2초, 외래 키는 ON이며 동기화 설정은 기본값입니다. 열 너비용 연결은 작업마다 닫습니다.
- 두 버전 모두 THREADSAFE=1, DEFAULT_FILE_FORMAT=4, DEFAULT_PAGE_SIZE=4096, DEFAULT_WAL_SYNCHRONOUS=2입니다. 기능 차이는 [실측 옵션](sqlite-options.txt)에 기록합니다. 파일 공유, 롤백, 무결성 검사로 라이브러리 호환성을 확인합니다.
- 처음에만 WAL을 활성화하고 쓰기 권한을 얻은 뒤 meta를 다시 확인합니다. 초기 DDL 실행, 버전과 초기 데이터 삽입을 같은 트랜잭션에 포함합니다. 동시에 생성하는 과정에서 WAL을 설정할 때만 Rust는 BUSY / LOCKED에 대해 25 ms 간격으로 최대 3회 재시도합니다. 일반 쓰기는 즉시 트랜잭션으로 수행하고 실패한 요청을 무제한으로 다시 보내지 않습니다.
- Rust는 같은 트랜잭션 안에서 현재 태그를 읽고 바뀐 연결 정보만 씁니다. 연결 정보가 많으면 메모리 사용량과 잠금 시간이 여전히 과제입니다. 포커스가 돌아오면 데이터베이스 본체와 WAL의 수정 시각과 크기를 확인합니다. 체크포인트는 SQLite 기본 동작에 맡깁니다.
- 알 수 없는 스키마를 감지하면 Rust는 저장을 중단합니다. WPF 초기화에서도 향후 버전을 거부합니다. 기존 WPF의 모든 직접 SQL 호출이 향후 버전을 거부한다고 보장할 수는 없습니다. 새 버전을 도입하기 전에 이전 구현의 실행까지 포함해 검증합니다.
- 파괴적 마이그레이션은 수행하지 않습니다. 향후 변경은 쓰기 트랜잭션 안에서 이전 버전 대조, 추가 방식의 갱신, 무결성 확인, 버전 갱신 순으로 진행합니다. 호환되지 않는 변경이 필요하면 양쪽을 중지하고 SQLite 백업 API 등으로 복구 가능한 사본을 만든 다음 별도 승인을 받습니다.
