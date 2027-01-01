# Estudio de Windows Reactor 0.100.0

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.es.md) · [Arquitectura y hoja de ruta](architecture.es.md) · [Especificación de los datos compartidos](interoperability/README.es.md)

> Este estudio corresponde a una versión anterior (`4826d90`) que usaba Windows Reactor. La versión actual usa [egui y eframe](architecture.es.md). Los requisitos de Windows App Runtime que se describen aquí solo se aplican a la versión anterior.

Fijamos la dependencia en `windows-reactor 0.100.0`, la versión publicada en Cargo. El archivo `.cargo_vcs_info.json` del paquete distribuido apunta al commit `a57cc321bfdbac6bb98c488ba49f399da8fcb98a` de Microsoft. La rama de desarrollo difiere de la publicada en funciones como `window_frame`. [API pública](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [Ejemplos del commit correspondiente](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| Componente | Decisión para 0.100.0 |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Se define un Message tipado en Component y se conectan los eventos de los controles desde ViewContext. |
| Trabajo en segundo plano | `spawn_background_with_rejection` y `CancellationToken` |
| WindowRef | La interfaz pública se centra en abrir y cerrar ventanas. No hay una API pública para obtener directamente el HWND ni cualquier objeto XAML. |
| TitleBar, TabView, barra de herramientas | El título y las pestañas usan controles nativos. La barra de herramientas combina Grid y Button con la misma distribución que WPF. En las filas y la barra se superponen los botones de clic a los iconos y al texto para evitar recortes por el margen interior del botón. |
| NavigationView, SplitView | Se optó por SplitView por la flexibilidad que ofrece para el contenido y el panel de navegación. |
| TreeView | La versión 0.100.0 permite detectar la activación de elementos. Los botones de expansión de cada nivel cargan las subcarpetas bajo demanda. |
| ListView, ItemsRepeater, VirtualSource | El ListView publicado no permite configurar VirtualSource. Se coloca ItemsRepeater dentro de un ScrollViewer de altura limitada. La aplicación gestiona la selección. |
| BreadcrumbBar | La barra de navegación nativa permite subir por la jerarquía. Como la notificación de clic de la API pública devuelve el texto visible, se distinguen los niveles homónimos mediante etiquetas y se usa el PathBuf original para navegar. |
| KeyAccelerator | Ctrl+R usa la API pública. Por las limitaciones de teclas y modificadores, atajos como Ctrl+T usan un enlace de interceptación de Win32 restringido al hilo de la interfaz de esta aplicación. |
| Menú contextual | En esta versión de Reactor los menús se abren con un clic normal. Para el clic derecho en las filas de archivos se usa un menú emergente de Win32. Se excluyen los menús adicionales de extensiones del Shell registrados por el Explorador. |
| Arrastrar y soltar | Los StorageItems recibidos por el Border de Reactor se pasan a la operación de copia del Shell. El prototipo acepta elementos soltados desde el Explorador y otras aplicaciones. |
| Modo claro u oscuro y Mica | Mica se configura con `WindowVisuals`. Con `on_color_scheme` se alternan los colores predeterminados de WPF. El fondo no afecta a las listas y barras de acciones opacas. |
| Distribución | Depende del marco de ejecución. Los metadatos incluidos en 0.100.0 exigen como mínimo Runtime 2.4.0 para x64. Para una distribución autónoma se puede usar `windows-reactor-setup::as_self_contained` de la misma versión. |

Para el trabajo en segundo plano y la virtualización consultamos `virtual/src/lib.rs` y `samples/examples/async_state.rs` del commit fijado. El marco distribuido limita la integración al no dar acceso a los elementos nativos. La hoja de ruta excluye las soluciones que dependen de enlaces COM propios o de la estructura interna de Windows Reactor. [Ejemplo de virtualización](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [Instrucciones para distribuir el entorno de ejecución](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Para igualar las funciones del Explorador aún hay que implementar y probar los menús contextuales de extensiones arbitrarias del Shell, las superposiciones y miniaturas por archivo y la lectura en voz alta de la selección. En un equipo real comprobamos el desplazamiento con Inicio y Fin, Ctrl+A, Ctrl+T, Ctrl+W, Ctrl+Tab y Esc al cambiar el nombre. Queda por verificar en un equipo real el ciclo completo de operaciones de portapapeles con el Explorador, envío a la papelera y arrastre y colocación.
