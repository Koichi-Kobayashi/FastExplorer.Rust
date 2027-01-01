# Acceso simultáneo a SQLite

<p align="center">
  <a href="sqlite-concurrency.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-concurrency.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

Las operaciones habituales no usan el mutex de configuración. La base data.db utiliza [WAL de SQLite](https://sqlite.org/wal.html) y [transacciones](https://sqlite.org/lang_transaction.html). Guarde la base compartida en un disco local del mismo equipo. No copie solo el archivo db en uso ni borre manualmente los archivos -wal o -shm.

- Microsoft.Data.Sqlite 10.0.16 y SQLitePCLRaw.lib.e_sqlite3 2.1.14 (SQLite 3.54.0 observado). WPF usa el grupo de conexiones existente. El tiempo de espera predeterminado es de 30 segundos para etiquetas y 2 para anchos de columnas. La conexión de inicialización conserva synchronous=NORMAL. Las conexiones normales de etiquetas compartidas activan las claves externas.
- rusqlite 0.44.0 con libsqlite3-sys 0.41.0 incluido (SQLite 3.55.0 observado). Rust reutiliza una conexión de etiquetas por hilo de configuración con busy_timeout de 2 segundos, claves externas en ON y sincronización predeterminada. Cierra la conexión de anchos después de cada operación.
- Ambas usan THREADSAFE=1, DEFAULT_FILE_FORMAT=4, DEFAULT_PAGE_SIZE=4096 y DEFAULT_WAL_SYNCHRONOUS=2. Las diferencias se detallan en las [opciones de compilación observadas](sqlite-options.txt). Compruebe la compatibilidad compartiendo archivos, revirtiendo operaciones y verificando la integridad.
- Active WAL solo al inicializar y vuelva a comprobar meta tras obtener acceso de escritura. Incluya DDL inicial, versión y datos iniciales en la misma transacción. Solo al activar WAL durante una creación simultánea, Rust reintenta BUSY o LOCKED hasta 3 veces a intervalos de 25 ms. Las escrituras normales usan transacciones inmediatas sin reintentos ilimitados.
- Rust lee las etiquetas actuales y escribe solo las asignaciones modificadas en una única transacción. Con muchas asignaciones preocupan el consumo de memoria y la duración del bloqueo. Al recuperar el foco se comprueban la hora de modificación y el tamaño de la base y del WAL. Se usan los puntos de control predeterminados de SQLite.
- Rust deja de guardar si detecta un esquema desconocido. La inicialización de WPF también rechaza versiones futuras, aunque algunas llamadas SQL directas podrían aceptarlas. Pruebe el inicio de las implementaciones antiguas antes de introducir otra versión.
- Evite las migraciones destructivas. Dentro de una transacción de escritura, verifique la versión anterior, aplique cambios aditivos, compruebe la integridad y actualice la versión, en ese orden. Para cambios incompatibles, detenga ambas aplicaciones, cree una copia recuperable con la API de copia de seguridad de SQLite o equivalente y obtenga autorización específica.
