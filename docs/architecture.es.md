# Arquitectura

<p align="center">
  <a href="architecture.md">日本語</a> &nbsp;·&nbsp;
  <a href="architecture.en.md">English</a> &nbsp;·&nbsp;
  <a href="architecture.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="architecture.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="architecture.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="architecture.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="architecture.hi.md">हिन्दी</a>
</p>

[README](../README.es.md) · [Especificación de los datos compartidos](interoperability/README.es.md) · [Estudio de la antigua versión con Windows Reactor](reactor-limitations.es.md) · [Rendimiento](performance.es.md) · [Progreso de la migración desde WPF](feature-matrix.es.md)

[Columnas de la vista de detalles](#columns) · [Inicio y pestañas](#home-tabs) · [Supervisión de las carpetas abiertas](#watcher) · [Vista dividida y transferencia entre ventanas](#panes) · [Versión e historial de cambios](#version) · [Deshacer y rehacer](#undo) · [Restauración de pestañas cerradas](#closed-tabs) · [Creación de elementos y cambio de nombre](#new-rename) · [Hoja de ruta](#roadmap)

La aplicación usa [eframe 0.38.1](https://docs.rs/eframe/0.38.1/eframe/) y egui para las ventanas y el dibujo. `view::title` dibuja una barra de título por ventana. Con `WM_NCHITTEST` se indican a Windows las zonas que permiten mover la ventana y cambiar su tamaño. egui gestiona los botones y el campo de comandos. Elegimos esta combinación porque permite calcular con el mismo código las filas visibles y la posición del editor de nombres. Queda por volver a medir el tiempo de inicio y el consumo de memoria.

1. `Desktop`, en `desktop.rs`, implementa `eframe::App`. En `raw_input_hook` se distingue entre la entrada de texto durante la edición y los atajos de la lista.
2. `Desktop::ui` recoge los resultados de las tareas terminadas, dibuja la interfaz con `view::Screen::draw` y recibe las acciones en forma de `Message`.
3. `app::Explorer::update` actualiza el estado de la interfaz. El identificador y el historial de cada pestaña son independientes de su posición.
4. `worker::Workers` reparte el trabajo entre cuatro hilos. La cola admite hasta 64 tareas. Si se llena, se notifica el fallo sin bloquear la interfaz. Cuando llega un resultado, se solicita un nuevo dibujo.

- **Carga de carpetas**. Cada pestaña conserva su historial, los criterios de ordenación, la generación de carga y un identificador de cancelación. Un hilo de trabajo enumera y ordena los elementos y devuelve un único resultado por solicitud. El historial se actualiza al navegar con éxito. Se descartan los resultados de pestañas cerradas o generaciones anteriores. Al cancelar, hay que esperar a que terminen las llamadas a la API del sistema de archivos que ya estén en curso.
- **Lista**. Los elementos enumerados y su orden se comparten mediante `Arc`. Solo se dibuja el intervalo que devuelve [ScrollArea::show_rows](https://docs.rs/egui/0.38.1/egui/containers/scroll_area/struct.ScrollArea.html#method.show_rows). La altura predeterminada de las filas es de 24 puntos. Cada pestaña recuerda el tamaño del texto y la posición de desplazamiento. Al cambiar el zoom se ajusta la posición en proporción a la altura de las filas. Las rutas y los elementos se identifican con `PathBuf` y `OsString`. El nombre convertido para mostrarlo en pantalla nunca sirve para identificar un archivo.
- **Barra de estado**. Un hilo de trabajo calcula los totales de los elementos que pasan el filtro. Ctrl+A reutiliza esos totales. Al seleccionar o deseleccionar un elemento se suma o resta solo su contribución. Un contador de archivos independiente permite distinguir una selección con archivos vacíos de otra que solo contiene carpetas.
- **Filtros**. `ListOrder` conserva el orden de todos los elementos y los índices de las filas que se muestran. Si solo cambia el texto del filtro, se reutiliza el orden y un hilo de trabajo compara los nombres en UTF-16. La búsqueda y la ordenación comparten un número de generación para descartar resultados obsoletos. Las operaciones con archivos se limitan a los elementos que pasaban el filtro al hacer la selección.
- **Búsqueda por prefijo**. [TypeAhead](../src/type_ahead.rs) guarda los caracteres escritos, la hora de entrada y la posición de la última coincidencia. El hilo de trabajo comparte la lista y su orden actual y compara el inicio de los nombres en UTF-16. Por lo general se detiene en la primera coincidencia, sin generar una lista de candidatos. Solo se aplica el resultado si coinciden la generación de la entrada, el identificador de pestaña y la revisión del orden de visualización. La posición encontrada sirve también para desplazarse, de modo que la interfaz evita buscar de nuevo la fila. `unicode-segmentation` determina qué caracteres borra la tecla Retroceso.
- **Iconos por tipo**. Para las filas que se van a dibujar se solicitan iconos de carpeta y por extensión, agrupando las solicitudes idénticas. Los hilos de trabajo usan `SHGetFileInfoW` y Windows Imaging Component. Se conservan hasta 128 tipos, incluidos los pendientes.
- **Iconos individuales y superposiciones**. Cuando las filas visibles se mantienen estables durante 110 ms, `overlay::Cache` envía las rutas a un proceso hijo en lotes de hasta 24. El STA del proceso hijo obtiene la imagen compuesta del Shell y, si hace falta, consulta los controladores `IShellIconOverlayIdentifier` registrados. Los elementos de una misma extensión no comparten estado. Si el desplazamiento o la navegación vuelven innecesaria una consulta, se cancela por fila y se descartan los resultados obsoletos. Si se agota el tiempo, se mantiene el icono normal.
- **Imágenes del estado en la nube**. En el almacén de propiedades de UIStatus se comprueban el orden, la cantidad y el tipo de los estados. [PSGetImageReferenceForValue](https://learn.microsoft.com/en-us/windows/win32/api/propsys/nf-propsys-psgetimagereferenceforvalue) proporciona la referencia al icono de sincronización. Solo se pasan a [SHDefExtractIconW](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdefextracticonw) archivos DLL, EXE e ICO de unidades fijas locales. Los identificadores se liberan tras convertir las imágenes a PNG. La caché del proceso hijo conserva hasta 128 referencias a imágenes durante un máximo de 60 segundos.
- **Dibujo de la columna de estado**. El proceso hijo envía la imagen una vez por estado de sincronización, sin contar el indicador de uso compartido. Se usa la misma imagen de 32×32 píxeles sola o con distintivos, en un marco de 16×16 puntos de forma predeterminada. Se admiten hasta 32 distintivos adicionales. Cuando se han obtenido todos, se componen en segundo plano en el orden indicado. Si la columna es estrecha, se vuelve a la imagen individual de la caché. Windows devuelve la misma imagen para las cargas, descargas y sincronizaciones pendientes que para la sincronización en curso. Las flechas y un reloj permiten diferenciarlas.
- **Búsqueda de equipos y recursos compartidos**. Solo al abrir la vista de red o la raíz de un servidor se inicia un `--network-worker` por búsqueda. El proceso hijo dedicado termina a los 45 segundos aunque la enumeración del Shell de Windows no responda. El proceso padre admite hasta dos solicitudes simultáneas y descarta las caducadas. Envía el destino por la entrada estándar y también comprueba que cada ruta recibida corresponda al equipo esperado o a un recurso compartido directamente en su raíz. La enumeración de carpetas UNC normales prescinde de este canal.
- **Indicación de elementos cortados**. Al dibujar, `app/cut.rs` compara el número de secuencia del portapapeles de Windows. Solo si cambia el formato de archivos, un hilo de trabajo comprueba si se ha indicado un traslado. Ambos paneles comparten el conjunto de elementos cortados. Únicamente cambia la opacidad de los nombres e iconos de las filas visibles. Se reutiliza el atributo oculto obtenido durante la enumeración. Para mostrar este estado nunca se abren los archivos de origen ni se vuelve a escribir en el portapapeles.
- **Shell de Windows**. Las carpetas conocidas se obtienen con `SHGetKnownFolderPath` y las letras de unidad con `GetLogicalDrives`. Los archivos se abren con `ShellExecuteW`. Las copias, los traslados y el envío a la papelera usan `IFileOperation`. La notificación de finalización proporciona el nombre real del elemento creado para seleccionarlo al actualizar la lista de destino del pegado. Para cambiar nombres se usa `MoveFileExW` sin permitir sobrescrituras y se clasifican los errores. Al arrastrar hacia fuera, un hilo de trabajo prepara los identificadores y el hilo de la interfaz llama a [SHDoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shdodragdrop) solo mientras el botón sigue pulsado. Para recibir elementos externos, `src/file_drop/ole.rs` registra `IDropTarget` en la ventana principal. Solo se pasa la operación al hilo de trabajo si al soltar se confirma el destino mostrado. Los nombres se guardan en `CF_HDROP` Unicode con un límite de 64 MiB. Dentro de lo permitido por el origen, se evalúan en orden Ctrl y Mayús, la operación preferida y la unidad. Los traslados siguen la [convención de Windows para movimientos optimizados](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#handling-optimized-move-operations). Tanto `Performed DropEffect` como el valor devuelto se fijan en `DROPEFFECT_NONE` para evitar que el origen vuelva a eliminar los archivos. La aplicación muestra el resultado en el destino. En el portapapeles se leen y escriben `CF_HDROP` y `Preferred DropEffect`. Para copiar rutas se usa `CF_UNICODETEXT`. Los objetos COM y los identificadores de iconos del Shell se liberan en el mismo hilo de trabajo que los obtuvo.
- **Errores**. La lista conserva la última carpeta que se abrió correctamente y la barra de estado muestra el error. Aunque se interrumpa una operación del Shell, la lista se actualiza para reflejar los cambios ya realizados.

<a name="columns"></a>

## Columnas de la vista de detalles

`src/columns.rs` gestiona la visibilidad y el orden de las columnas, así como su ancho por ubicación. La columna de nombre siempre va primero y se conserva el orden de las columnas ocultas. Durante el arrastre solo cambia la vista. El cambio se confirma al soltar el botón. Los encabezados y las filas calculan sus posiciones con los mismos anchos. Una sola `ScrollArea` gestiona el desplazamiento vertical y horizontal. La fecha y hora de creación se obtienen durante la enumeración y solo se convierten a la hora local para las filas visibles.

Un hilo dedicado de `settings::Store` procesa en orden las lecturas y escrituras de la configuración. Para guardar se bloquea cada archivo y se sustituye por uno temporal. Se vuelven a leer los ajustes de columnas, los favoritos y el historial para aplicar los cambios. Cerrar, × y Alt+F4 guardan los ajustes de visualización de todas las páginas. Esc o un clic fuera descartan los cambios sin guardar. Las ventanas iniciadas sin argumentos guardan la sesión al cerrarse. En las pruebas se puede asignar a `FAST_EXPLORER_SETTINGS_DIR` la ruta absoluta de una carpeta dedicada.

**Registro de anchos propio de Rust** (`columns-v1.txt`)

Se guardan las últimas 10 000 ubicaciones en las que se ajustó el ancho a mano. Para reconocer cada carpeta se normalizan los separadores de la ruta y las mayúsculas y minúsculas de las letras latinas y se calcula el valor de `DefaultHasher`. La ruta en sí no se guarda. Las colisiones de hash o los cambios en la biblioteca estándar de Rust podrían alterar la correspondencia de los anchos, por lo que este valor queda excluido de las operaciones con archivos.

La [base de datos de anchos compartida con WPF](interoperability/sqlite-schema.es.md), `folder_column_widths.db`, guarda las rutas normalizadas de las carpetas.

<a name="home-tabs"></a>

## Inicio y pestañas

- `navigation::History` representa Inicio con una ruta vacía en el historial. En Inicio, `current()` devuelve `None` para que las operaciones con archivos no afecten por error al directorio de trabajo.
- Solo mientras se muestra Inicio, un hilo de trabajo obtiene los archivos recientes del historial de la aplicación y de Acceso rápido de Windows. Al salir de esta vista se cambia la generación y se ignoran las respuestas anteriores.
- `tab_history::TabHistory` registra por identificador el orden de selección de las pestañas. Al navegar desde una pestaña bloqueada se usa una pestaña provisional que solo se inserta si la carga tiene éxito. Tras reiniciar, las pestañas ocultas aplazan la enumeración hasta que se seleccionan por primera vez.

<a name="watcher"></a>

## Supervisión de las carpetas abiertas

[Watcher](../src/app/watch.rs) usa un hilo por panel para esperar las notificaciones de `FindFirstChangeNotificationW` sobre los elementos situados directamente en las carpetas de las pestañas supervisadas en discos fijos. No recorre las subcarpetas. Comprueba los avisos cada 150 ms y agrupa los de los siguientes 150 ms. Mientras se muestra la lista actual, un hilo de trabajo prepara el nuevo orden y la selección. Se descartan los resultados anteriores si cambia la pestaña, la ubicación, la generación de carga, el orden o la selección. Durante la edición o el arrastre se aplaza la sustitución de la lista.

La selección se conserva por nombre de archivo. Si un archivo cambia de nombre desde fuera, deja de estar seleccionado. Si se sustituye por otro del mismo nombre, la selección se mantiene. A partir del número de pestañas configurado se puede suspender la supervisión de las ocultas. Al reanudarla se vuelve a obtener la lista conservando la selección. Al cerrar una pestaña caduca la referencia débil que usa el hilo de supervisión y este libera el identificador. Quedan fuera de la supervisión los recursos compartidos de red y las unidades extraíbles. Si la supervisión no está disponible, se puede actualizar con F5.

<a name="panes"></a>

## Vista dividida y transferencia entre ventanas

[Desktop](../src/desktop.rs) asigna a cada panel su propio `Explorer` y su propia `Screen`. Se comparten la cola de trabajo y el destino de la configuración, pero hay canales de resultados independientes. Aunque coincidan los identificadores de pestaña en ambos paneles, los resultados solo llegan a la lista correspondiente. El panel derecho se crea cuando hace falta. Si se desactiva la vista dividida y se reinicia la aplicación, la carpeta de la derecha se carga cuando vuelve a mostrarse.

Al mover una pestaña entre paneles, se transfiere con su lista de archivos, su historial y su selección y recibe un identificador nuevo. La pertenencia a un grupo se limita al panel de origen. Para mover una pestaña a una ventana nueva se inicia otro proceso y se le envían los datos de una sola pestaña por la entrada estándar. El origen solo cierra la pestaña tras recibir la confirmación de que se ha completado la carga y el dibujo, y siempre que coincidan el identificador de pestaña y la generación de carga.

Para transferir una pestaña a una ventana abierta se elige el destino por el número de la barra de título. Las marcas distinguen el ejecutable y la carpeta de configuración. Se excluyen las rutas personales de las propiedades de ventana y los argumentos. El emisor crea una [canalización con nombre de uso exclusivamente local](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createnamedpipew) por transferencia y comunica a la ventana de destino solo los números de proceso y de solicitud. Se rechazan las instrucciones para leer o escribir archivos del receptor. Se comprueban el [identificador del proceso conectado](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeclientprocessid) y el ejecutable del emisor y solo se transfieren los ajustes de vista de una pestaña, sin la división de paneles ni las definiciones de grupos. Se esperan hasta 4 segundos para la conexión y hasta 30 segundos desde el inicio del envío para que termine el dibujo. Si hay un error o se agota el tiempo de respuesta, la pestaña de origen permanece abierta.

Tanto el inicio normal como las solicitudes de inicio `Open` y `NewWindow` abren procesos independientes. Al cerrar cada ventana, su proceso termina de guardar los datos y se cierra. La versión Rust no queda en espera en el área de notificación. Deja intacta la clave `KeepRunningInBackground`, exclusiva de WPF, tanto su valor como su presencia o ausencia.

Solo si la primera vista de la versión Rust se muestra correctamente se [envía una notificación mediante el evento existente](interoperability/resident-process.es.md) a la versión WPF que está en espera con el mismo perfil. Se omite el aviso durante las mediciones de inicio. WPF comprueba su propio estado de espera para decidir si debe cerrarse.

Los diálogos de configuración y confirmación usan `egui::Modal`. La gestión de etiquetas en la configuración solo cambia el panel derecho del mismo diálogo modal. La vista previa usa los colores que se están editando y los aplica a toda la aplicación al guardar. La posición y el tamaño de la ventana de configuración se guardan en coordenadas lógicas relativas al centro de la ventana principal y se ajustan al área visible al restaurarlos.

La primera línea de `src/labels.txt` contiene los códigos de idioma y las filas de texto empiezan por la cadena en japonés. Las traducciones comunes proceden de `Strings/*/Resources.resw` de cada idioma de la versión WPF. Se han añadido los textos propios de Rust. El diccionario solo se inicializa al elegir un idioma distinto del japonés. `language::tr` se usa para las etiquetas fijas. En los mensajes con rutas o datos introducidos por el usuario se traduce primero la plantilla y luego se insertan los valores. Las cadenas traducidas quedan fuera de la identificación de carpetas y del almacenamiento de la configuración.

Los menús contextuales de la aplicación usan menús emergentes de Windows y dibujan sus elementos con `context_menu::theme`. La ventana propietaria recibe los avisos de medición y dibujo solo mientras se muestra el menú. Al cerrarlo se liberan el enlace de interceptación y los recursos GDI. Windows gestiona la apertura y el cierre de submenús, los ajustes de posición en los bordes de la pantalla y el teclado. Los colores se aplican a las opciones de asociación de archivos tras añadirlas.

En «Shell extensions», cuando la extensión ya ha preparado los elementos mediante `WM_INITMENUPOPUP`, el tema se aplica solo a los elementos normales del nivel abierto. El proveedor conserva el control de los elementos que dibuja por su cuenta y de las imágenes que suministra mediante funciones de devolución de llamada. Se conservan los identificadores de comando y el estado de habilitación. Al cerrar se cotejan los identificadores de dibujo y se restauran los datos, las imágenes y los pinceles de fondo originales. Incluso si falta la notificación de cierre, se restauran antes de ejecutar el comando.

Para el menú clásico de Windows, un hilo de trabajo prepara los identificadores de ruta. El hilo de la interfaz muestra el menú e invoca las extensiones del Shell para que Esc y los clics se reciban en la misma cola de entrada que la ventana principal. Queda pendiente gestionar las esperas y aislar los fallos de las extensiones.

Al transferir carpetas del mismo nombre, `transfer/merge.rs` solo examina los niveles necesarios para combinarlas. En los traslados se comprueban las secuencias con nombre mediante [GetFileInformationByHandleEx](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex) y se verifican las identidades de las carpetas de origen y destino. Se conservan las carpetas que aún contienen elementos y se procesan solo las de origen que han quedado vacías, empezando por las más profundas. A [SetFileInformationByHandle](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle) se le pasa un identificador de directorio verificado. Ni siquiera en caso de fallo se hace una eliminación recursiva por ruta.

<a name="version"></a>

## Versión e historial de cambios

1. Cambia `version` en la sección `[package]` de `Cargo.toml` y ejecuta `cargo check` para actualizar `Cargo.lock`. «Acerca de Fast Explorer» muestra este número de versión. `build.rs` genera la información de versión y el manifiesto del ejecutable y añade un 0 al final para completar los campos numéricos de Windows.
2. Añade `## versión — YYYY-MM-DD` encima de la primera versión del [historial de cambios (original en japonés)](../CHANGELOG.md). Usa `###` para los encabezados por función y `- ` para los cambios. Escribe cada uno en una línea y separa las notas y los enlaces en párrafos normales. El «Historial de cambios» de la configuración solo muestra los encabezados y las listas del documento incorporado durante la compilación.
3. Registra los encabezados de funciones y los cambios nuevos en `src/labels.txt` en los ocho idiomas. Ejecuta `cargo test --locked --bin FastExplorer -- view::preferences::tests:: language::tests::` para comprobar que la primera versión coincide con la de Cargo y revisar las traducciones y la presentación en la configuración.

<a name="undo"></a>

## Deshacer y rehacer

Para deshacer operaciones con archivos, `journal::ParentCache` registra antes del traslado el volumen, el identificador de archivo y la fecha y hora de creación de las dos carpetas principales y sus antecesoras. En los puntos de reanálisis se comprueban por separado el enlace y su destino. Los hilos de trabajo para deshacer y rehacer conservan los identificadores abiertos de las carpetas principales solo mientras procesan el mismo par. Los liberan al pasar al siguiente. Se excluye la fecha de modificación de las carpetas porque también cambia al añadir elementos. El historial de los elementos trasladados durante una combinación se confirma después de limpiar las carpetas vacías. Si se eliminó la carpeta principal de origen, se registra primero el elemento y después su carpeta. Al deshacer se sigue el orden inverso y se actualiza el historial del elemento con el nuevo identificador de la carpeta que se ha vuelto a crear correctamente.

Los dos paneles comparten un historial de hasta 50 operaciones por ventana. Los tipos de operación se definen en `Kind` de `src/journal.rs`. Un hilo de trabajo valida los elementos y separa los aciertos de los fallos. La interfaz pasa solo las operaciones correctas al historial inverso y actualiza las listas afectadas. Dentro de un campo de entrada, el editor de texto gestiona la acción de deshacer.

- `created.rs` gestiona la creación de elementos vacíos y su reversión. Para los archivos se admite únicamente la secuencia ordinaria vacía. Windows solo elimina los directorios vacíos.
- `copies.rs` comprueba las copias nuevas en una zona temporal del destino y registra su contenido y las secuencias con nombre. Al deshacer, comprueba el árbol con el destino abierto y procesa los identificadores verificados desde los elementos hijos. Una operación sobre varios archivos no puede garantizar la atomicidad del conjunto ante cierres inesperados o conflictos con procesos externos. Al rehacer, las copias consecutivas que comparten los registros de verificación de las carpetas principales de origen y destino se envían juntas al Shell. Las colisiones de nombres y los errores se resuelven por elemento.
- `recycled.rs` usa el PIDL y las propiedades del elemento de la papelera devuelto por [PostDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-postdeleteitem). Para restaurar se vuelven a enumerar y cotejar los elementos. Al rehacer, también se comprueban el destino y el indicador de envío a la papelera en [PreDeleteItem](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperationprogresssink-predeleteitem).

<a name="closed-tabs"></a>

## Restauración de pestañas cerradas

`ClosedTabs` conserva el identificador, la posición original, el historial de navegación y los criterios de ordenación y filtrado de hasta 20 pestañas cerradas. Al cerrar se cancelan las tareas. El historial excluye la lista de archivos, la selección y los controles de la interfaz.

Para restaurar se prepara una pestaña con un identificador nuevo y se vuelve a cargar la lista como en una actualización normal. Solo si la carga tiene éxito se inserta en su posición original y se elimina el identificador correspondiente del historial de pestañas cerradas. Si se cierra otra pestaña durante la restauración, el orden visible del historial no afecta a la operación.

<a name="new-rename"></a>

## Creación de elementos y cambio de nombre

`NewItem::create` ejecuta `File::create_new` o `fs::create_dir` en un hilo de trabajo. Ambas funciones respetan los elementos existentes. Si el nombre ya existe, se añade un número y se vuelve a intentar.

La lista solo se actualiza si el identificador de pestaña y la generación de carga coinciden con los del inicio de la operación. Como los índices de fila cambian al ordenar, se localiza el elemento que se va a seleccionar por el nombre real que le dio el hilo de trabajo al crearlo o cambiarle el nombre. La edición del nombre solo se inicia si sigue visible la pestaña donde se creó el elemento y el usuario aún no ha empezado a escribir en otro campo.

El `TextEdit` de la columna de nombre se coloca en la misma posición que la fila seleccionada. Al iniciar la edición se desplaza la lista hasta que el elemento sea visible. El intervalo de selección se convierte de bytes a caracteres para excluir la extensión incluso en nombres con texto japonés o emojis. Esc descarta el texto escrito y conserva el elemento recién creado.

<a name="roadmap"></a>

## Hoja de ruta

1. Obtener mediciones comparables de WPF en las mismas condiciones y medir por separado el inicio, la carga de fuentes, el primer dibujo de la lista y la presentación en pantalla.
2. Mejorar la navegación con el teclado, el foco y las notificaciones de selección para lectores de pantalla en la lista virtualizada. Al cruzar los límites de las filas, comprobar a la vez la virtualización y la posición de desplazamiento.
3. Ampliar las pruebas de compatibilidad de las operaciones del Shell en recursos compartidos de red y en la papelera. Comprobar también los iconos individuales, las superposiciones y el arrastre hacia el Explorador de archivos.
4. Evaluar los límites de la caché de listas con muchas pestañas, las actualizaciones incrementales mediante la supervisión de carpetas, las pestañas verticales y ARM64.
