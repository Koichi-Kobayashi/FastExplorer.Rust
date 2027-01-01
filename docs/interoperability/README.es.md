# Interoperabilidad entre WPF y Rust en Fast Explorer

<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="README.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Arquitectura y hoja de ruta](../architecture.es.md) · [Estudio de la antigua versión con Windows Reactor](../reactor-limitations.es.md)

Este es el documento de referencia de las especificaciones compartidas. Se aplica a Windows 11 x64 y a las versiones de desarrollo basadas en WPF `6dd0b8c` y Rust `7e6308f`.

**Por ahora, usa un perfil aislado para las pruebas.** En un inicio normal, el código de producción de Rust lee y escribe la configuración y las bases de datos existentes de WPF. Los cambios de WPF ya están en el repositorio FastExplorer. El [parche para reproducir las pruebas](wpf.patch) sirve para preparar una copia de prueba a partir del commit de referencia. Si los cambios ya están en tu copia de trabajo, no vuelvas a aplicarlos. Las versiones anteriores a la corrección de WPF no participan en la gestión compartida de conflictos y del estado de espera. Consulta las [instrucciones de distribución y reversión](compatibility-policy.es.md) antes de usar las dos versiones a la vez con datos reales.

|Objetivo|Referencia|
|---|---|
|Primera implementación de la base común y resultados de las pruebas y mediciones de entonces|[Informe de implementación y verificación en japonés](report.md)|
|Ubicaciones, propiedades, valores predeterminados, campos desconocidos, historial y exclusión mutua|[Configuración y favoritos](settings-schema.es.md)|
|Pestañas, grupos, vista dividida y conflictos al guardar|[Sesiones](session-schema.es.md)|
|Tablas, tipos, restricciones y datos iniciales|[SQLite](sqlite-schema.es.md), [DDL de etiquetas](data-v1.sql), [DDL de anchos de columna](widths-v1.sql)|
|Bloqueos, WAL, conexiones y migraciones|[Acceso simultáneo](sqlite-concurrency.es.md), [Datos de compilación de SQLite](sqlite-options.txt)|
|Selección de implementación, formato de solicitud, IPC y gestión de errores|[Inicio](launch-protocol.es.md)|
|Comportamiento al cerrar una ventana, notificación a WPF e inicio de sesión en Windows|[Cierre de Rust y espera de WPF](resident-process.es.md)|
|Reproducción de pruebas y casos sin verificar|[Matriz de pruebas (en japonés)](test-matrix.md)|

## Inicio sin usar datos reales

Prepara los ejecutables de prueba según las [instrucciones de compilación y verificación (en japonés)](test-matrix.md) y crea un perfil nuevo con estos comandos. Se ejecutarán las compilaciones de prueba locales. El lanzador de desarrollo deja intactas la pantalla de configuración y la inscripción en el inicio automático de Windows.

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Para probar la restauración de la sesión, omite `-Folder`. Tanto si indicas `-NewWindow` como si lo omites, Rust se inicia en un proceso independiente y termina al cerrar la ventana. Aunque actives el reinicio rápido de WPF, Rust no queda en espera.

Ambos procesos usan el mismo valor de FAST_EXPLORER_SETTINGS_DIR. Limita siempre las operaciones con archivos a la carpeta de prueba. Aislar la ubicación de la configuración no restringe los permisos de acceso a los archivos del sistema operativo.
