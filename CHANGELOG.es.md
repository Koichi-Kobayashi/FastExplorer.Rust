# Historial de cambios de Fast Explorer

<p align="center">
  <a href="CHANGELOG.md">日本語</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.en.md">English</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="CHANGELOG.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.hi.md">हिन्दी</a>
</p>

[README](README.es.md) · [Guía de uso](docs/guide.es.md) · [Progreso de la migración desde WPF](docs/feature-matrix.es.md)

Estos son los principales cambios de la versión Rust, del más reciente al más antiguo. Las fechas indican hitos del desarrollo.

## 0.4.0 — 2027-01-01

### Antes de probar la versión preliminar

- Esta versión es para pruebas. Haz una copia de seguridad de la configuración y usa copias de los archivos importantes.
- Si compartes la configuración con la versión WPF publicada, ciérrala antes de iniciar esta versión, aunque esté en segundo plano.

Al iniciar la aplicación de forma habitual, se comparte la configuración con la versión WPF. Cierra ambas aplicaciones y copia en otra ubicación las carpetas completas de configuración y bases de datos compartidas (normalmente `%LOCALAPPDATA%\FastExplorer`) y de ajustes propios de Rust (normalmente `%LOCALAPPDATA%\FastExplorer.Rust`). La versión de Microsoft Store puede usar otra ruta. Los datos no se migran automáticamente.

Para probar la aplicación con un perfil independiente, abre PowerShell en la carpeta del ejecutable descargado y ejecuta los siguientes comandos. Las operaciones se aplican a los archivos reales.

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

Al cerrar esta ventana de PowerShell se deja de usar la ruta temporal para los próximos inicios.

### Pestañas y configuración

- La versión Rust se cierra al cerrar la ventana. Se conserva la configuración de ejecución en segundo plano de la versión WPF.
- Las pestañas se restauran más rápido al iniciar. En ambos paneles también se restauran las pestañas de etiquetas con nombres en japonés.
- Arrastra una pestaña a otra ventana para moverla. Puedes volver a abrir las pestañas cerradas en su panel original.

### Operaciones con archivos

- Puedes ver el progreso de las copias y los traslados y cancelarlos. Cuando otra aplicación mueve un archivo, Fast Explorer ya no intenta eliminarlo de nuevo en el origen.
- Puedes extraer varios archivos ZIP y 7z a la vez y revisar los archivos con el mismo nombre antes de sobrescribirlos.
- En la Papelera de reciclaje puedes ver la ubicación original, la fecha y la hora de eliminación y restaurar los elementos seleccionados.
- Puedes ordenar por la columna Etiquetas y seleccionar varios elementos en los resultados de búsqueda por etiqueta.

### Mejoras y correcciones

- Se corrigió la navegación con el botón Adelante del ratón y la tecla Retroceso. Al cambiar un nombre, haz clic fuera del cuadro de edición para cancelar.
- Los iconos de estado de OneDrive ahora tienen el mismo tamaño y posición, tanto si el elemento se comparte como si no.
- Se corrigió un error que impedía soltar elementos en otra pestaña o panel si la ruta mezclaba barras y barras invertidas.

### Limitaciones conocidas

- Al arrastrar elementos desde otra unidad a la lista de archivos de la versión Rust, se copian incluso si mantienes pulsada la tecla Shift. No se pueden crear accesos directos arrastrando con Alt.
- Si se rechaza la notificación de traslado, se cancela el traslado desde la versión WPF. Para copiar, mantén pulsada la tecla Ctrl mientras arrastras.
- Al arrastrar muchos elementos, espera a que aparezca el destino antes de soltar el botón del ratón. Si cancelas la transferencia, los elementos ya transferidos permanecen en el destino.
- Si desagrupas las pestañas de un grupo intermedio de la lista y guardas varias veces, algunos atributos adicionales que la versión Rust no reconoce podrían pasar a otro grupo.

Seguimos probando la sincronización real con OneDrive, los dispositivos de red y el uso diario prolongado. [Resultados de las pruebas de arrastrar y soltar entre aplicaciones](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/blob/v0.4.0_%282027-01-01%29/docs/port-audit/explorer-drag-drop-verification-ja.md)

## 0.3.1 — 2026-12-28

### Pestañas y configuración

- Las demás pestañas y los paneles divididos se restauran aunque haya errores en un grupo de pestañas guardado por la versión WPF.
- Haz clic en el icono de advertencia de la barra de estado para ver qué elementos no se pudieron restaurar.
- Si la sesión no se restaura por completo, los cambios en las pestañas no se guardan al salir para proteger los datos originales.
- Ahora se pueden leer archivos JSON de configuración y favoritos en UTF-16 con marca de orden de bytes (BOM).

### Mejoras y correcciones

- Se corrigió un problema que mostraba pestañas horizontales en el panel derecho al restaurar una vista dividida con pestañas verticales.
- La columna Estado de OneDrive aparece de forma predeterminada después de Nombre. Se conserva el orden de columnas guardado.
- Se ajustaron el contorno y el degradado del icono de la aplicación para distinguir mejor la carpeta en una barra de tareas oscura.

## 0.3.0 — 2026-12-28

### Operaciones con archivos

- Pulsa Shift+Delete para eliminar archivos o carpetas de forma permanente. La opción predeterminada es «No».
- La eliminación permanente no se puede deshacer. Pulsa Delete para mover los elementos a la Papelera.
- El gráfico de velocidad de compresión y extracción usa un degradado del color del tema y muestra la velocidad más reciente a la derecha.

[Qué se puede eliminar de forma permanente y qué precauciones tomar](docs/guide.es.md#guide-permanent-delete)

### Pestañas y configuración

- Arrastra el borde del menú lateral abierto para ajustar su ancho. Se conserva al volver a abrir la aplicación.
- «Cerrar», × y Alt+F4 guardan la configuración de todas las páginas. Esc o un clic fuera del cuadro descarta los cambios sin guardar.
- El idioma se guarda al seleccionarlo. Puedes reiniciar de inmediato sin perder las pestañas ni la vista dividida.

### Mejoras y correcciones

- La columna «Estado» ahora solo aparece en las carpetas sincronizadas con OneDrive y sus subcarpetas.
- Ya puedes ampliar el panel de pestañas verticales al primer arrastre. Se eliminó el espacio junto al separador de la lista de archivos.
- Se corrigieron el desplazamiento del texto en el filtro y el parpadeo de la configuración al volver al idioma anterior.
- Arrastrar en la configuración o en un cuadro de diálogo ya no cambia la selección de archivos ni el ancho de los paneles del fondo.
- Se corrigieron la vista previa en blanco en la bandeja del sistema y la breve reaparición de la ventana principal al salir.

## 0.2.0 — 2026-12-27

### Configuración compartida con la versión WPF

- Al iniciar normalmente, la configuración, los favoritos, las pestañas, las etiquetas y los anchos de columna se comparten con la versión WPF.
- Si la versión WPF no admite escrituras simultáneas, no ejecute ambas versiones a la vez con la misma configuración.

La primera vez, [usa un perfil de prueba](README.es.md#try-it). [Datos compartidos y precauciones al usar ambas versiones](docs/interoperability/README.es.md)

### Pestañas y configuración

- Se añadieron pestañas verticales y horizontales, grupos, paneles divididos y restauración de sesión.
- Las flechas del título recorren el historial de pestañas de cada panel. El reloj restaura las cerradas.
- La configuración y los menús contextuales siguen el tema. Gestione las etiquetas desde la configuración.
- Elija entre 8 idiomas y 20 colores de tema. Puede ajustar la posición y la opacidad de la imagen de fondo.

### Controles de la lista

- Pulse F2 para cambiar el nombre en la lista. Cada pestaña conserva su propio filtro.
- Se añadieron selección rectangular, búsqueda por prefijo, zoom y anchos de columna por carpeta.
- Pulse Alt+P para previsualizar imágenes y texto. También puede ver los distintivos de Git y el estado de sincronización de OneDrive.

Los indicadores de Git dependen de las [extensiones del Shell de Windows](docs/guide.es.md#guide-overlays).

### Operaciones con archivos

- Use Ctrl+Z para deshacer y Ctrl+Y para rehacer las acciones registradas de creación, copia, cambio de nombre, movimiento dentro de una unidad o envío a la papelera.
- Compare el tamaño y la fecha de los archivos con el mismo nombre y elija reemplazar, omitir o conservar ambos.
- Cree y extraiga archivos ZIP y 7z. Puede establecer una contraseña y el tamaño de cada parte.

En la versión 0.2.0 se registraban hasta 32 operaciones por panel. En la 0.4.0, ambos paneles comparten un historial de hasta 50 operaciones por ventana. No se pueden deshacer las sobrescrituras ni las eliminaciones permanentes. [Qué se guarda en el historial](docs/guide.es.md#guide-history) · [Compresión y extracción](docs/guide.es.md#guide-archives)

### Mejoras y correcciones

- Al iniciar, se carga primero la pestaña seleccionada y se reduce el parpadeo al mostrar la ventana.
- Se corrigieron el desplazamiento del texto al editar una ruta y el recorte del borde izquierdo de los botones de opción en Configuración.
- El icono de la aplicación es ahora una carpeta azul. También puede consultar la versión en las propiedades del ejecutable.

El 23 de diciembre trasladamos la interfaz a egui y eframe. El 26 de diciembre ampliamos las opciones de selección y ajuste del ancho de columnas. [Resultados con una carpeta de 100 000 elementos](docs/performance.es.md#100k)

## 0.1.0 — 2026-11-29

### Primer prototipo en Rust

- Se puede navegar por la ruta y hacer doble clic en un espacio vacío para subir al directorio superior.

El primer prototipo usaba Windows Reactor y WinUI 3 para probar la navegación entre carpetas y la lista de archivos. [Notas del primer prototipo](docs/reactor-limitations.es.md)
