# Solicitudes de inicio v1

<p align="center">
  <a href="launch-protocol.md">日本語</a> &nbsp;·&nbsp;
  <a href="launch-protocol.en.md">English</a> &nbsp;·&nbsp;
  <a href="launch-protocol.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="launch-protocol.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="launch-protocol.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="launch-protocol.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="launch-protocol.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

[Elección de la implementación y argumentos](#launch) · [Referencia de argumentos](#arguments) · [Comunicación por implementación](#ipc) · [Límites de las garantías](#limits)

<a name="launch"></a>

## Elección de la implementación y argumentos

El lanzador de desarrollo [Start-Interop.ps1](../../scripts/Start-Interop.ps1) lee del perfil aislado el archivo `launch.json` con `{"DefaultImplementation":"WPF"}`. Admite WPF y Rust. Si falta el archivo, usa WPF. Un valor explícito de -Implementation tiene prioridad. Los valores desconocidos nunca se interpretan como rutas de ejecutables. Quedan fuera del alcance un lanzador común de producción que lea este archivo, su interfaz de configuración y la distribución en la Store.

```text
--fast-launch-v1 WPF|Rust <GUID de 32 dígitos hexadecimales> Open|NewWindow [ruta absoluta de carpeta]
```

- Pase los argumentos por separado. Un destino distinto de la propia implementación, argumentos v1 inválidos o una ruta relativa producen el código de salida 2. El ID de solicitud sirve para diagnóstico y no para eliminar duplicados de forma persistente. El destino no cambia automáticamente a otra implementación.
- En WPF, `Open` busca una instancia de WPF en espera. Si acepta, el proceso solicitante termina y su ID difiere del que muestra la ventana. Si no hay instancia, la solicitud se rechaza o falla la comunicación, se abre una ventana nueva. `NewWindow` omite el reenvío.
- Rust inicia un proceso independiente con `Open` y `NewWindow`, igual que sin argumentos o con una carpeta. Las operaciones internas, como transferir pestañas o cambiar de idioma, tienen puntos de entrada propios. La versión 1 no reenvía ejecuciones de archivos, asociaciones, comandos arbitrarios ni solicitudes de actualización.

<a name="arguments"></a>

## Referencia de argumentos

| Uso | WPF | Rust |
| --- | --- | --- |
| Inicio normal | Sin argumentos o con una carpeta. Puede reutilizar una ventana de WPF en espera. | Mismos argumentos, siempre en un proceso independiente. |
| Lanzador de desarrollo | `--fast-launch-v1 WPF …` | `--fast-launch-v1 Rust …` |
| Abrir una pestaña en otra ventana | `--single-tab [ubicación] [--position X,Y]` | También se admite. Sin ubicación abre Inicio. No restaura ni sobrescribe la sesión normal guardada. |
| Transferencia interna de pestañas de Rust | Sin uso | `--receive-tab [--position X,Y]` y entrada estándar. Coordenadas en píxeles físicos. |
| Reinicio por idioma en Rust | Sin uso | `--restart-window` y entrada estándar |
| Reanudar tras actualizar desde la Store | `--store-restart` | `--rust-store-restart-v1` con un identificador de reanudación propio. Rechaza el de WPF. |
| Espera al iniciar sesión | `--startup-task` | Se rechaza |
| Procesos auxiliares | `--shell-overlay-worker` | `--shell-icon-worker` y `--network-worker`. Rechaza el argumento de WPF. |

`--single-tab` mantiene la compatibilidad con llamadas internas de WPF. Rust solo admite rutas absolutas de unidad o UNC y rutas virtuales reconocidas. Ubicaciones repetidas, opciones desconocidas, rutas de dispositivos o coordenadas inválidas producen el código 2. La posición admite coordenadas negativas y decimales. Los DPI del sistema convierten coordenadas lógicas WPF en píxeles físicos y la ventana se ajusta a la pantalla más cercana. Se rechaza `--position` por sí solo. El inicio normal no requiere opciones internas.

<a name="ipc"></a>

## Comunicación por implementación

Ambas implementaciones comparten argumentos. Solo WPF se comunica con una ventana en espera para reutilizarla al iniciar.

**WPF** busca procesos con igual nombre y sesión de Windows que tengan el evento `Local\FastExplorer.Resident.{scope}.{pid}` señalado. Para calcular scope, una la cadena SID, el número de sesión y la ruta absoluta del ejecutable en mayúsculas con barras verticales. Solo si hay directorio de pruebas, añada otra barra y su ruta absoluta en mayúsculas. Use los primeros 24 dígitos hexadecimales en mayúsculas del SHA-256 de los bytes UTF-8.

La canalización se llama `FastExplorer.Resident.{scope}.{pid}`. Usa CurrentUserOnly, con 150 ms para conectarse, 2 segundos en total para el emisor y 1,5 segundos para el receptor. Una longitud de cuatro bytes con signo en little-endian precede a un máximo de 32.768 bytes de carga. Los dos primeros indican versión 1 y presencia de ruta (0/1). El resto es UTF-8. La respuesta de un byte vale 1 al aceptar y 0 al rechazar. El tratamiento existente de shell: y tag: en este protocolo se limita a WPF.

**Rust** usa el [evento `.Retire.WPF`](resident-process.es.md) para avisar a WPF en espera con el mismo perfil solo tras mostrar correctamente la ventana principal por primera vez. WPF decide si termina. La transferencia de pestañas a una ventana Rust abierta es independiente de este aviso y de la solicitud de inicio.

<a name="limits"></a>

## Límites de las garantías

El límite es el mismo usuario, sesión y perfil. El evento por sí solo no acredita la firma del emisor. Falta probar exhaustivamente conexiones de otros usuarios, suplantación por otro proceso del mismo usuario, reutilización de PID y pérdida de respuestas. Perder la respuesta justo después de la aceptación en WPF puede generar duplicados. Un lanzador de producción requiere registrar los ID en el receptor, consultar resultados y comprobar el token del emisor, la identidad del paquete y los permisos. No reintente con el protocolo antiguo sin modificar.
