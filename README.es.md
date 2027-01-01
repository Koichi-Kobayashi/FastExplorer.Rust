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

<p align="center">
  <img src="docs/readme/es/cover.jpg" width="100%" alt="Fast Explorer — Gestor de archivos en Rust para Windows 11">
</p>

<p align="center">
  <strong>Agrupa tus carpetas habituales en pestañas y coloca el origen y el destino de la copia uno junto al otro.</strong><br>
  Fast Explorer es un gestor de archivos para Windows 11 que estamos desarrollando en Rust.
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="Licencia MIT"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>Descargar o compilar</strong></a> ·
  <a href="docs/guide.es.md">Guía de uso</a> ·
  <a href="CHANGELOG.es.md">Historial de cambios</a> ·
  <a href="docs/performance.es.md">Rendimiento</a> ·
  <a href="docs/feature-matrix.es.md">Progreso de la migración desde WPF</a>
</p>

> [!IMPORTANT]
> **Si utilizas la versión WPF**, ten en cuenta que, al iniciar la aplicación de la forma habitual, ambas versiones comparten la configuración, los favoritos, las pestañas, las etiquetas y los anchos de columna. La versión publicada de WPF aún no evita los conflictos de escritura simultánea. Cierra por completo la versión WPF, incluso si está en espera en segundo plano, y haz una copia de seguridad de tu configuración. Para empezar, [usa un perfil de prueba](#try-it).

La especificación de los datos compartidos y los informes de auditoría detallados están en japonés.

## Agrupa las pestañas por proyecto

Por ejemplo, reúne las carpetas de cada lugar que fotografiaste en «Viaje a Shinshu» y las de edición y entrega en «Álbum de otoño». Haz clic con el botón derecho en una pestaña para asignar un nombre y un color al grupo. Luego basta con hacer clic en el encabezado para contraerlo.

<img src="docs/readme/es/tabs.jpg" width="100%" alt="Fast Explorer en modo claro con grupos de pestañas verticales en azul y naranja y la lista de fotos de Kamikochi">

Las flechas de la barra de título te permiten volver a las pestañas en el orden en que las visitaste. Con <kbd>Ctrl</kbd> + <kbd>Mayús</kbd> + <kbd>T</kbd> puedes recuperar una pestaña cerrada con su filtro y su posición de desplazamiento. [Cómo usar las pestañas](docs/guide.es.md#guide-vertical-tabs)

## Abre dos carpetas en paralelo

Mantén la lista de fotos a la izquierda mientras buscas a la derecha la carpeta donde vas a entregar el álbum. Cada panel tiene sus propias pestañas, su historial de navegación y su selección.

<img src="docs/readme/es/split.jpg" width="100%" alt="Fast Explorer con el tema oscuro y la vista dividida. A la izquierda aparecen fotos de Kamikochi y a la derecha, los archivos de producción del álbum">

Activa o desactiva la vista dividida con el botón de la barra de herramientas. Al arrastrar un archivo al otro panel, mantén pulsada la tecla <kbd>Ctrl</kbd> para copiarlo o <kbd>Mayús</kbd> para moverlo dentro de la misma unidad. Si lo sueltas en la lista de archivos de la versión Rust desde otra unidad, se copiará incluso con <kbd>Mayús</kbd>. [Vista dividida y ventanas independientes](docs/guide.es.md#guide-split-view)

## Prueba los atajos de teclado

| Acción | Cómo hacerlo |
| --- | --- |
| Mostrar solo las fotos JPG | Pulsa <kbd>Ctrl</kbd> + <kbd>F</kbd> y escribe `*.jpg`. Pulsa <kbd>Esc</kbd> para quitar el filtro. |
| Consultar una imagen o un archivo de texto | Abre la vista previa con <kbd>Alt</kbd> + <kbd>P</kbd> y recorre los archivos con <kbd>↑</kbd> y <kbd>↓</kbd>. |
| Clasificar archivos en carpetas habituales | Selecciona un elemento y pulsa dos veces la <kbd>barra espaciadora</kbd>. Elige el destino y pulsa <kbd>Intro</kbd>. |
| Cambiar el nombre sin tocar la extensión | Pulsa <kbd>F2</kbd> para editar el nombre en la propia fila. Confirma con <kbd>Intro</kbd> o cancela con <kbd>Esc</kbd>. |
| Extraer archivos ZIP o 7z | Pulsa <kbd>Ctrl</kbd> + <kbd>E</kbd> para elegir el destino o <kbd>Ctrl</kbd> + <kbd>Mayús</kbd> + <kbd>E</kbd> para la extracción inteligente. |
| Ordenar solo el panel derecho por fecha de modificación | En la vista dividida, ejecuta `/R sort date`. Consulta la lista de comandos con `/help`. |

[Todos los atajos](docs/guide.es.md#guide-shortcuts) · [Etiquetas de colores](docs/guide.es.md#guide-tags) · [Estado de Git](docs/guide.es.md#guide-overlays) · [Deshacer y rehacer](docs/guide.es.md#guide-history) · [Temas e imágenes de fondo](docs/guide.es.md#guide-settings)

<a id="benchmarks"></a>

## Abrir una carpeta con 100 000 elementos

Fast Explorer enumera y ordena los archivos en segundo plano y solo dibuja las filas que caben en pantalla. Para medir el rendimiento, restauramos una sesión en la que había una carpeta abierta con 100 000 elementos.

<table align="center">
  <tr>
    <th>Enumeración de archivos</th>
    <th>Ordenación</th>
    <th>Desde la solicitud de inicio hasta el registro del dibujo</th>
    <th>Filas incluidas en el primer dibujo</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 filas</strong> de 100 000 elementos</td>
  </tr>
</table>

Realizamos las pruebas en Windows 11 x64 con una compilación Release de la versión Rust `2ff73ad`, una pestaña en la vista Detalles y los iconos del Shell activados. Los tiempos son las medianas de cinco inicios en caliente. El registro se genera cuando se preparan las instrucciones de dibujo. Queda fuera de la medición el tiempo adicional que tarda la interfaz en aparecer en pantalla o en responder a las acciones del usuario.

La mediana de la memoria física utilizada por el proceso principal (conjunto de trabajo) fue de **151,4 MiB**. Aún queda por comparar la última versión WPF en las mismas condiciones. [Condiciones, resultados completos y pasos para reproducir las pruebas](docs/performance.es.md#100k) · [Mediciones antes y después de compartir la configuración](docs/performance.es.md#shared-settings)

<a id="try-it"></a>

## Prueba Fast Explorer

### [v0.4.0 Versión preliminar](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

Descarga `FastExplorer.exe`, abre una nueva ventana de PowerShell en la carpeta de descarga y ejecuta estos comandos. Los ajustes de prueba se guardarán por separado. Las operaciones afectan a los archivos reales, así que usa copias. Al terminar, cierra esta ventana de PowerShell.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### Entorno de desarrollo

- Windows 11 x64 y un controlador gráfico compatible con OpenGL.
- Visual Studio Build Tools con la carga de trabajo «Desarrollo para el escritorio con C++», el conjunto de herramientas MSVC x64 y el SDK de Windows.
- rustup y [Rust 1.100.1](rust-toolchain.toml).
- PowerShell 7 para los pasos siguientes y los scripts de medición.

### Compilación y primer inicio

Ejecuta estos comandos desde la raíz del repositorio. Crean una carpeta de configuración independiente y una carpeta de trabajo vacía dentro de `measurements`. A continuación, el [iniciador de desarrollo](scripts/Start-Interop.ps1) abre la versión Rust en una ventana nueva.

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "Error de compilación" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

Para volver a iniciar la aplicación con la misma configuración, repite la última línea en la misma sesión de PowerShell. Aunque uses un perfil independiente, los cambios que hagas en los archivos que abras desde la aplicación afectarán a los originales. [Antes de usar las dos versiones en paralelo](docs/interoperability/README.md)

<details>
<summary><strong>Ejecutar la aplicación en una instalación limpia de Windows 11</strong></summary>

Copia `target\release\FastExplorer.exe` a un equipo que tenga un controlador gráfico compatible con OpenGL. En ese equipo no necesitas instalar Windows App Runtime, .NET ni Rust.

Si haces doble clic en el ejecutable, la aplicación leerá y escribirá los datos compartidos de `%LOCALAPPDATA%\FastExplorer`. Para especificar la carpeta inicial, ejecuta `& .\FastExplorer.exe 'C:\Trabajo'` en PowerShell.

La aplicación da preferencia a Segoe UI para las letras latinas y los números y a Yu Gothic UI para el japonés. Si no tienes fuentes japonesas, añádelas en la configuración de idioma de Windows. Si falta Yu Gothic UI, la aplicación busca primero Meiryo UI y después MS UI Gothic. Los emojis se muestran en monocromo.

</details>

<details>
<summary><strong>Controles de calidad y compilación para un destino específico</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

Si especificas el destino, el ejecutable se genera en `target\x86_64-pc-windows-msvc\release\FastExplorer.exe`. Los scripts incluidos usan `target\release\FastExplorer.exe`, que se genera al omitir el destino.

</details>

## El proyecto

[Procedimiento de publicación](docs/release.md) · [Script de PowerShell para publicar versiones](scripts/Publish-Release.ps1)

Estamos migrando [Fast Explorer para WPF](https://github.com/Koichi-Kobayashi/FastExplorer) a Rust para conservar la experiencia de uso de la aplicación original. La interfaz se dibuja con OpenGL mediante [egui](https://docs.rs/egui/0.38.1/egui/) y [eframe](https://docs.rs/eframe/0.38.1/eframe/). Las operaciones con archivos y los menús contextuales se integran con el Shell de Windows.

[Arquitectura y hoja de ruta](docs/architecture.md) · [Lista de funciones](docs/feature-matrix.es.md) · [Especificación de los datos compartidos](docs/interoperability/README.md) · [Estudio de la antigua versión con Windows Reactor](docs/reactor-limitations.md)

[Licencia MIT](LICENSE)
