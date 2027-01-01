<a name="guide-top"></a>

# Guía de uso de Fast Explorer

<p align="center">
  <a href="guide.md">日本語</a> &nbsp;·&nbsp;
  <a href="guide.en.md">English</a> &nbsp;·&nbsp;
  <a href="guide.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="guide.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="guide.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="guide.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="guide.hi.md">हिन्दी</a>
</p>

[README](../README.es.md) · [Primeros pasos](../README.es.md#try-it) · [Historial de cambios](../CHANGELOG.es.md) · [Compatibilidad con la versión WPF](interoperability/README.es.md)

| Tarea | Temas relacionados |
| --- | --- |
| Buscar archivos | [Atajos de teclado y acciones del ratón](#guide-shortcuts) · [Navegar y filtrar](#guide-navigation) · [Vista previa](#guide-preview) · [Etiquetas](#guide-tags) |
| Cambiar de ubicación | [Barra lateral](#guide-sidebar) · [Favoritos](#guide-favorites) · [Inicio e historial](#guide-home) · [Vista dividida y ventanas independientes](#guide-split-view) · [Navegar por el historial con el panel táctil](#guide-touchpad) · [Cerrar la ventana y salir](#guide-exit) |
| Organizar pestañas | [Pestañas laterales e historial de selección](#guide-vertical-tabs) · [Grupos de pestañas](#guide-tab-groups) · [Retomar el trabajo anterior](#guide-sessions) · [Actualizar pestañas ocultas](#guide-inactive-tabs) |
| Trabajar con archivos | [Crear elementos y cambiarles el nombre](#guide-create-rename) · [Menú contextual](#guide-context-menu) · [Propiedades](#guide-properties) · [Clasificar archivos](#guide-filing) · [Comprimir y extraer archivos](#guide-archives) · [Comandos y autocompletado de rutas](#guide-commands) · [Transferencias con otras aplicaciones](#guide-external-drag-drop) · [Cortar y pegar](#guide-cut-paste) |
| Revisar operaciones | [Teclado y lectores de pantalla](#guide-accessibility) · [Archivos con el mismo nombre en el destino](#guide-conflicts) · [Historial de operaciones](#guide-history) · [Papelera de reciclaje](#guide-recycle-bin) · [Eliminación definitiva](#guide-permanent-delete) |
| Personalizar la vista | [Modos de vista](#guide-views) · [Columnas de la vista Detalles](#guide-columns) · [Agrupar la lista de archivos](#guide-grouping) · [Superposiciones de iconos de Git y otras extensiones](#guide-overlays) · [Configuración y guía de uso](#guide-settings) |

<a name="guide-shortcuts"></a>

## Atajos de teclado y acciones del ratón

| Acción | Cómo hacerlo |
| --- | --- |
| Añadir, cerrar o cambiar de pestaña | Ctrl+T, Ctrl+W, Ctrl+Tab o Ctrl+Mayús+Tab |
| Editar las etiquetas de un archivo o carpeta | Ctrl+K (Ctrl+T en WPF) |
| Recuperar la última pestaña cerrada en su posición original | Ctrl+Mayús+T |
| Retroceder o avanzar por las pestañas visitadas | Flechas de la izquierda de la barra de título |
| Elegir una pestaña cerrada para restaurarla o borrar el historial | Reloj de la barra de título o clic derecho en el botón «+» de las pestañas |
| Bloquear o desbloquear una pestaña | Doble clic en su nombre |
| Abrir una carpeta en otra pestaña | Clic derecho en el nombre → Abrir en una pestaña nueva |
| Editar la ruta en la barra de direcciones y abrirla | Ctrl+L o Alt+D y luego Intro |
| Filtrar esta lista | Ctrl+F. Intro selecciona el primer resultado y Esc quita el filtro mientras escribes |
| Seleccionar por el principio del nombre | Escribe en la lista. Repite la misma letra en menos de un segundo para ir a la coincidencia siguiente |
| Atrás, adelante, carpeta superior | Alt+←, Alt+→, Alt+↑ |
| Volver en el historial o, si no hay historial, subir una carpeta o ir a Inicio desde la raíz de la unidad | Retroceso |
| Actualizar la lista | F5 o Ctrl+R. Conserva el desplazamiento y la selección de los elementos que sigan visibles |
| Seleccionar varios elementos | Ctrl+clic, Mayús+clic o Ctrl+A |
| Seleccionar con un rectángulo | Arrastra con el botón izquierdo desde otra columna que no sea Nombre o desde el espacio bajo la última fila. Empieza con Ctrl para añadir a la selección. Esc cancela el arrastre |
| Transferir archivos o carpetas | Arrastra desde Nombre hasta el nombre de una carpeta u otra pestaña, incluso entre paneles. Ctrl copia, Mayús mueve en la misma unidad y Esc cancela |
| Cambiar de fila o ampliar y reducir el intervalo | ↑, ↓, Re Pág o Av Pág. Añade Mayús para ajustar el intervalo |
| Seleccionar el primero o el último en la lista o la papelera | Inicio o Fin. Con Mayús se selecciona hasta esa posición |
| Mover la fila activa sin alterar la selección en Detalles | Ctrl con ↑, ↓, Re Pág, Av Pág, Inicio o Fin. Ctrl+Espacio añade o quita la fila actual |
| Desplazarte horizontalmente en Detalles | ← y →. Mantienen la selección y la fila activa |
| Usar los grupos en Detalles | Ctrl+Mayús con ↑ y ↓ recorre encabezados, con ← contrae, con → expande y con Intro selecciona el grupo |
| Quitar la selección en la lista o la papelera | Esc. Si escribes o arrastras, primero cancela esa acción |
| Ampliar o reducir la lista | Ctrl+rueda sobre la lista o Ctrl con más o menos |
| Volver al tamaño normal | Ctrl+0 |
| Mostrar u ocultar columnas y restablecer anchos u orden | Clic derecho en un encabezado |
| Ajustar el ancho de una columna | Arrastra el borde derecho del encabezado |
| Adaptar el ancho al contenido | Doble clic en ese borde |
| Reordenar columnas | Arrastra el encabezado al de destino |
| Copiar la ruta de un elemento | Clic derecho en la ruta de la barra de estado → Copiar ruta completa |
| Abrir la selección | Intro. En la papelera se pide confirmación para restaurar |
| Copiar, cortar y pegar | Ctrl+C, Ctrl+X, Ctrl+V |
| Crear una carpeta | Ctrl+N |
| Crear un archivo de texto vacío | Ctrl+Mayús+N |
| Cambiar el nombre | F2. En Detalles también puedes volver a hacer clic en el nombre del único elemento seleccionado |
| Enviar a la papelera | Supr |
| Eliminar definitivamente la selección, sin posibilidad de deshacer | Mayús+Supr |
| Abrir las propiedades | Alt+Intro |
| Deshacer o rehacer creaciones, copias, cambios de nombre, movimientos y envíos a la papelera | Ctrl+Z, Ctrl+Y |
| Cancelar una entrada o confirmación | Esc |

Cada ventana recuerda hasta 20 pestañas cerradas entre ambos paneles. Puedes recuperarlas desde cualquiera de ellos. Si el panel original está cerrado, vuelven al visible. Se recarga la carpeta y se recuperan la posición de la pestaña, el historial de navegación, el orden, el filtro, el tamaño del texto, el ancho de la vista previa, la agrupación y ambos desplazamientos. La selección de filas se pierde. Si falla la carga, vuelve a intentarlo desde el historial.

<a name="guide-accessibility"></a>

## Teclado y lectores de pantalla

En Detalles, un marco alrededor del nombre identifica la fila activa dentro de una selección múltiple. Usa Ctrl+↓ para desplazar el foco sin cambiar la selección y Ctrl+Espacio para añadir o quitar esa fila.

Con el foco en la lista, Esc quita la selección aunque la barra lateral esté abierta. Con el foco en un botón de la barra lateral, la cierra y conserva la selección. Tienen prioridad la cancelación de la escritura, la selección rectangular y los cuadros de confirmación.

La interfaz UI Automation de Windows informa de los paneles, las pestañas seleccionadas, los encabezados y celdas visibles de Detalles, los campos de entrada y el estado. En los resultados por etiqueta, distingue los nombres repetidos por la ruta completa. La papelera ofrece una tabla de seis columnas y permite seleccionar por separado elementos con la misma ubicación y fecha de eliminación. Las tecnologías de asistencia pueden indicar numéricamente el desplazamiento en ambos ejes. Si un nombre aparece a ambos lados, comprueba el panel. Las filas se generan al entrar en pantalla. Queda por verificar el acceso a todos los elementos a la vez y el comportamiento de cada lector.

<a name="guide-create-rename"></a>

## Crear elementos y cambiarles el nombre

Abre «…» en el extremo derecho de la barra de acciones o haz clic derecho en un espacio libre de la lista. Los atajos coinciden con WPF. Los nombres iniciales de carpetas y archivos de texto usan el idioma de la aplicación. Los archivos llevan `.txt`. Si el nombre ya existe, se añade un número a partir de `(1)`.

En **Configuración → Archivos y pestañas**, personaliza los botones visibles y su orden. Los desmarcados y los que no quepan se guardan en «…». Si ocultas la barra de comandos sobre las pestañas laterales en Apariencia, `/` permite seguir escribiendo comandos en la barra de direcciones.

Al crear un elemento o pulsar F2, la lista se desplaza hasta su fila para editar el nombre. En Detalles, también puedes seleccionar un solo elemento, esperar un momento y hacer clic de nuevo en el nombre. La edición se abre pasado el intervalo del doble clic. Un doble clic rápido abre el elemento.

Si seleccionas varios, F2 edita solo la fila activa seleccionada. Al confirmar solo espacios, se recupera el nombre anterior. Tras confirmar, pulsa Intro de nuevo para abrir el elemento o F2 para volver a editarlo. Si te desplazas con ↑ o ↓, la selección sigue al elemento incluso al reordenar. Al abrir una carpeta con Intro se selecciona el primer elemento.

Se selecciona el nombre sin extensión en archivos y el nombre completo en carpetas. Usa Ctrl+A para incluir la extensión e Intro para confirmar. **Esc o un clic fuera del campo cancelan solo el cambio de nombre.** El elemento recién creado se conserva. Un clic en otra fila la selecciona sin empezar otra edición. Durante una conversión con el IME, Intro y Esc controlan esa conversión.

Si el nombre ya existe o el archivo está en uso, verás la causa. Si mantienes la selección, corrige el texto en la fila y vuelve a pulsar Intro. Si el filtro oculta un elemento nuevo, se quita el filtro. Si cambias el nombre de uno existente y deja de coincidir, el filtro sigue activo y el elemento desaparece de la lista.

Los nombres reservados, demasiado largos o con caracteres no válidos permanecen en el campo. Si cambió el propio elemento, vuelve a seleccionarlo. Al editar un nombre, una dirección, un filtro o un comando, Ctrl+W conserva la pestaña y la palabra en curso. Termina de escribir antes de usar F5 o Ctrl+Mayús+T.

<a name="guide-navigation"></a>

## Navegar y filtrar

Al terminar de cargar una carpeta se aplica el último filtro escrito. Solo siguen seleccionados los elementos que continúan entre los resultados. Si pulsas Ctrl+A con el filtro puesto y luego lo quitas, no se seleccionan los elementos que reaparecen.

Las rutas relativas parten de la carpeta de la pestaña actual. Puedes entrecomillarlas. Una ruta sin separador después de la unidad, como `C:Informes`, solo se resuelve si estás en esa unidad. Si falla la navegación, se conservan la ubicación y el historial. Puedes corregir la ruta si no has empezado otra operación.

«Filtrar esta lista» busca parte del nombre en la carpeta actual sin distinguir mayúsculas. Admite comodines como `*.txt` e `Informe1?.TXT`. El filtro se conserva por pestaña al recorrer carpetas normales y se quita al ir a Inicio o a una etiqueta. Seleccionar todo abarca solo los resultados.

Cuando no estés escribiendo, haz clic derecho en el campo para elegir «Solo archivos» o «Solo carpetas». Puedes combinarlo con el nombre. Al volver a archivos y carpetas solo permanece el filtro de nombre. La × o Esc mientras escribes quitan ambos. El tipo se conserva al duplicar o reabrir pestañas en la misma ventana. Tras reiniciar o mover la pestaña a otra ventana solo se conserva el nombre.

Haz clic en una carpeta superior en la barra de direcciones o elígela en «…» si está oculta. Si ni siquiera cabe «…», haz clic derecho en la carpeta actual. Para editar la ruta, pulsa el nombre actual o el lápiz de la derecha. Un clic fuera recupera la ruta por niveles. En una lista de etiquetas no se edita la ruta. La barra de acciones permite copiar la ruta completa de la carpeta actual.

Al subir desde la raíz de una unidad vuelves a Inicio. Desde la raíz de un recurso compartido se abre el servidor.

Teclea `a` y luego `p` en la lista para seleccionar el primer nombre que empiece por `ap` en el orden visible, sin distinguir mayúsculas. Repetir `a` pasa a la siguiente coincidencia y vuelve a la primera al llegar al final. Si aún hay texto y ha pasado menos de un segundo, Retroceso borra el último carácter y busca de nuevo. Esc o una pausa de un segundo terminan la búsqueda. Retroceso no cambia de carpeta en campos de texto ni durante la conversión del IME.

Buscar por el principio del nombre conserva el número de filas. Tras filtrar con Ctrl+F e Intro, se busca entre esos resultados. Sin coincidencias se mantiene la selección.

Los botones atrás y adelante del ratón recorren el historial de la pestaña como la barra de herramientas y se detienen en los extremos. Para que atrás suba a la carpeta superior, desactiva la navegación por el historial en **Configuración → General → Ratón**. Una versión anterior guardaba automáticamente la opción desactivada, así que al actualizar se activa una vez.

En Archivos y pestañas, «Fila completa» permite seleccionar con el botón izquierdo y arrastrar desde otras columnas. Con «Primera columna», opción inicial, desde las demás se inicia la selección rectangular. En ambas configuraciones, la vista Detalles normal funciona así.

| Zona | Doble clic | Clic derecho |
| --- | --- | --- |
| Nombre, incluido el icono | Entra en la carpeta o abre el archivo con su aplicación predeterminada | Menú del elemento |
| A la derecha de Nombre o debajo de la última fila | Sube a la carpeta superior | Menú de la carpeta actual |

El clic derecho en los encabezados de grupo no abre un menú. En la opción compartida con WPF `IsRowSelectionFirstColumnOnly`, `true` corresponde a la primera columna y `false` a la fila completa.

<a name="guide-archives"></a>

## Comprimir y extraer archivos

Antes de comprimir se comprueba que el nombre de salida, incluida la extensión y el número de parte, cabe en las 255 unidades UTF-16 de Windows. Al conocer el número de partes se vuelve a comprobar con el último número.

Selecciona archivos o carpetas y abre el menú contextual de compresión para crear un ZIP o 7z. El nombre sugerido puede recibir un número si ya existe. En el diálogo de opciones y contraseña puedes elegir nombre, formato, uno de seis niveles desde sin compresión hasta el máximo, tamaño de las partes y contraseña. En 7z puedes ajustar también diccionario, tamaño de palabra e hilos. Durante la operación se muestran el elemento actual y los ajustes del método.

- **ZIP** admite selección automática o hasta tantos hilos como procesadores lógicos, con un máximo de 8. Varios archivos consecutivos de hasta 4 MiB se comprimen en paralelo por archivo. El modo automático exige al menos 64 KiB y usa hasta 4 hilos. Los archivos grandes o sin compresión se escriben en serie.
- **7z** admite hasta tantos hilos como procesadores lógicos, con un máximo de 256. El modo automático suele usar 1. Con contraseña puede usar hasta 4 según la CPU, el tamaño de entrada y una cuarta parte de la memoria física disponible. Si se desconoce la memoria, usa 1. La estimación suma compresión y búfer de entrada por hilo. La salida y el cifrado requieren memoria adicional. Reduce el diccionario o los hilos si la estimación supera la memoria disponible.
- En 7z, al especificar hilos, incluso 1, o una contraseña se activa la compresión sólida. Cada bloque reúne hasta 256 elementos y 64 MiB de entrada. Un archivo mayor se comprime aparte.

Deja la contraseña vacía para no cifrar. ZIP mantiene visibles los nombres y 7z cifra también la cabecera que los contiene. Como en WPF, ZIP acepta inicialmente caracteres ASCII imprimibles. Para usar otros, por ejemplo japoneses, marca la casilla que advierte sobre la compatibilidad limitada. Esta confirmación no se pide en 7z ni al extraer archivos existentes.

A un solo elemento se le añade `.zip` o `.7z`. Por ejemplo, `Presupuesto.txt` produce `Presupuesto.txt.zip`. Una selección múltiple toma el nombre de la carpeta superior o `Archive` en la raíz de una unidad o recurso compartido.

El progreso muestra elementos y datos procesados, velocidades actual y media, un gráfico reciente y el tiempo restante estimado. Esc permite cancelar antes de confirmar la salida.

Al dividir, reserva espacio temporal para el archivo completo y todas las partes. La primera parte `.001` se publica al final. Si existe un archivo o parte del mismo nombre, se elige otro. Reúne todas las partes en la misma carpeta y selecciona solo `.zip.001` o `.7z.001` para extraer. La división por bytes coincide con WPF y admite hasta 10.000 partes.

Elige «Extraer» en el menú de un ZIP o 7z. Si seleccionas pocos archivos locales y la cabecera contradice claramente el formato, la opción se oculta. En red o en la nube se verifica al extraer. Se admiten también BZip2, PPMd y Zstandard en ZIP y 7z, y Deflate, LZ4 y Brotli en 7z.

| Acción | Destino |
| --- | --- |
| Extraer archivos (Ctrl+E) | Para un solo archivo comprimido, escribe una carpeta nueva o selecciona una existente con «Examinar…» |
| Extraer aquí (inteligente) (Ctrl+Mayús+E) | Si hay un solo elemento en la raíz, se extrae directamente. Si hay varios, se crea una carpeta con el nombre del archivo comprimido |
| Extraer aquí | Carpeta actual |
| Extraer en una carpeta con nombre | Carpeta con el nombre del archivo comprimido |

Ctrl+E propone el nombre del archivo. Una ruta absoluta escrita crea una carpeta bajo una carpeta existente. Normalmente se añade un número si el nombre ya existe, para no mezclar contenidos. «Examinar…» extrae dentro de la carpeta elegida. Editar la ruta después vuelve al modo de creación.

Al extraer varios archivos se seleccionan las nuevas carpetas directamente debajo del destino. Si solo se combinaron carpetas existentes, se conserva la selección. Si hubo numeración o un error parcial, consulta hasta 128 destinos confirmados en los resultados. Un fallo en la preparación indica nombre y posición del archivo.

Para elegir un destino común, usa la extracción con contraseña. Indica una contraseña común o deja el campo vacío para introducir una por cada archivo cifrado. Las contraseñas no se guardan en la configuración.

«Extraer archivos», «Extraer aquí» y la opción inteligente combinan carpetas del mismo nombre. Si coinciden archivos, se comprueban todos los paquetes antes de mostrar nombres y destinos juntos. Desplázate horizontalmente para ver rutas largas. La opción inicial es cancelar.

- Sobrescribir sustituye todos los archivos indicados y conserva los demás. **Ctrl+Z no deshace las sustituciones.**
- Numerar guarda con otro nombre el elemento superior en conflicto. Si el conflicto está dentro de una carpeta, se separa la carpeta completa.
- Cancelar o Esc detiene la operación sin aplicar cambios al destino.

Extraer en una carpeta con nombre y extraer con contraseña usan numeración por defecto. La segunda modalidad permite también pedir confirmación para sobrescribir o detener la extracción. Si varios paquetes escriben el mismo archivo o no es seguro reemplazarlo, por ejemplo por ser de solo lectura, la extracción directa usa numeración. Si has pedido expresamente que se confirme la sobrescritura, se detiene.

Reserva espacio temporal para todo el contenido. Si cambia el destino durante la confirmación, no se aplican los cambios. Si hay sustituciones, se guardan los originales aparte hasta terminar. Ante un error se restauran y se intenta retirar lo creado en esta extracción. Los elementos que otra aplicación haya guardado con el mismo nombre se conservan. Si no se puede devolver el original, se indica dónde está la copia de reserva.

Si no hay sustituciones, permanecen los elementos ya extraídos. No hay recuperación automática tras un cierre forzado o apagón ni se admite Ctrl+Z después de extraer.

Para 7z se usa [sevenz-rust2 0.30.0](https://docs.rs/sevenz-rust2/0.30.0/sevenz_rust2/) con LZMA y LZMA2, además de los métodos de extracción indicados arriba. No se restauran los enlaces. La cabecera y el diccionario de cada decodificador tienen límites independientes de 128 MiB.

<a name="guide-context-menu"></a>

## Menú contextual

Si has seleccionado varios elementos, haz clic derecho en uno de sus nombres para mantener la selección. A la derecha de Nombre se conserva incluso al pulsar una fila sin seleccionar.

El menú indica cuántos elementos llevan cada etiqueta. Si todos la tienen, al pulsarla se quita de todos. Si la llevan algunos o ninguno, se aplica a todos. También puedes quitar de todos una etiqueta parcial.

«Pegar» requiere archivos en el portapapeles. «Pegar acceso directo» también admite texto. Las acciones de pegado no disponibles se omiten en las acciones favoritas.

Tamaño redondea cada archivo al KB superior (1.024 bytes), usa los separadores regionales de Windows y muestra `<DIR>` para carpetas. La barra de estado muestra la ruta completa de un elemento o el número de seleccionados. A la derecha suma los bytes de los archivos antes de convertir unidades, por lo que puede diferir de la suma de la columna. No cuenta el contenido de carpetas. Un clic en un espacio libre anula la selección.

Cada pestaña abierta mantiene su zoom. El tamaño de texto habitual es 13 (ajustable de 8 a 24), la altura de fila 24 y el icono 18.

Haz clic derecho en el fondo de la lista para cambiar vista, orden o agrupación. Elige por separado el criterio de ordenación y la dirección. Puedes ordenar por fecha de creación aunque la columna esté oculta. Para las etiquetas se concatenan los nombres en orden de presentación y se comparan sin distinguir mayúsculas. Sin etiquetas se usa texto vacío. Los empates se resuelven por orden natural del nombre.

- **Nuevo → Acceso directo** crea un `.lnk` en la carpeta actual para el archivo elegido. Cancelar el selector conserva la fila seleccionada.
- **Pegar acceso directo** en el fondo crea archivos `.lnk` a partir de archivos, carpetas o rutas completas de texto del portapapeles. Si hay coincidencias, numera los nombres. Los originales se quedan donde están. Si faltan algunos, se crean accesos para los demás.
- El acceso directo al menú Inicio añade un elemento o la carpeta cuyo fondo pulsaste a los programas del usuario actual. Conserva los anclajes y las opciones de inicio de sesión.
- Para un solo archivo, «Abrir con» ofrece hasta 16 aplicaciones recomendadas por Windows según la extensión. Si falta el icono aparece solo el nombre. Incluso durante la carga o sin resultados puedes abrir el selector de Windows desde la opción para elegir otra aplicación.
- Copiar rutas coloca en el portapapeles las rutas completas en orden de lista, una por línea. «Shell extensions» muestra las extensiones de Windows disponibles para los archivos, carpetas o el fondo elegido. Si se están preparando las rutas, espera y vuelve a abrir el submenú. Para otras acciones consulta el menú clásico de Windows. Algunas extensiones tardan en mostrarse o ejecutarse.

En la configuración del menú contextual puedes elegir y ordenar las acciones favoritas entre 19 posibilidades, incluidas etiquetas, compresión y extracción. Marca varias sin cerrar el selector, pulsa fuera y ordénalas con los botones de subir y bajar. En «★ Acciones favoritas» solo aparecen las disponibles para el destino. «Abrir con» ofrece las mismas aplicaciones que en el menú normal.

«Abrir en terminal» usa como directorio de trabajo la carpeta elegida o la del fondo. Prueba en orden PowerShell 7, Windows PowerShell, Símbolo del sistema y Windows Terminal. Para evitar ejecutar un programa homónimo no busca en el directorio de trabajo ni en PATH. Para PowerShell 7 comprueba primero la ubicación estándar y luego las registradas para todo el equipo en unidades fijas.

PowerShell se inicia sin perfil. Incluso Windows PowerShell 5.1 admite nombres con corchetes como `[Informes]`. Si indicas expresamente el programa, se usa solo ese.

<a name="guide-properties"></a>

## Propiedades

Selecciona un elemento y pulsa Alt+Intro o elige Propiedades en su menú. En General consulta y guarda los atributos de solo lectura, oculto, sistema y archivo. Detalles muestra las fechas de creación, modificación y acceso. Al guardar se comprueban el elemento y su carpeta superior. Si han cambiado, cierra el diálogo y vuelve a abrirlo.

Seguridad carga las reglas de permiso o denegación e indica si son heredadas. Para los permisos efectivos de cada usuario abre las propiedades de Windows. Con varios elementos de la misma carpeta, el diálogo de Windows se abre directamente. Si una etiqueta combina carpetas, limita la selección a una de ellas.

<a name="guide-filing"></a>

## Clasificar archivos

Selecciona un elemento y pulsa dos veces la barra espaciadora en 500 milisegundos. Se ofrecen los cinco primeros favoritos disponibles, Documentos y «Solo hoy (fecha)» en el escritorio. Elige con ↑ o ↓ y confirma con Intro o «Mover». Esc cancela. «Solo hoy» se crea después de confirmar y solo si hace falta. El nombre usa el idioma de la aplicación y la fecha corta de Windows, cambiando `/` por `-`.

Mantener pulsada la tecla cuenta una sola vez. El selector no se abre con varios elementos o si cambias la selección entre pulsaciones. Se excluyen la carpeta superior actual, el propio elemento, sus descendientes y los duplicados. Espera a que se compruebe un favorito antes de confirmar. Si desaparece, elige otro.

<a name="guide-commands"></a>

## Comandos y autocompletado de rutas

Al confirmar en la barra de direcciones la ruta de un archivo se abre su carpeta y se selecciona el archivo. Intro en la lista lo abre con la aplicación predeterminada. Como en WPF, `/open "Informe 1.txt"` pasa la ruta al Explorador de Windows para abrirlo. `/explorer "Informe 1.txt"` muestra el archivo seleccionado en el Explorador.

El campo de comandos admite directamente `C:\Informes 1`, `.\Informes`, `..\`, `%TEMP%`, rutas UNC y `tag:clave`. Con `/open` sin argumentos se abre la carpeta actual en el Explorador de Windows.

Pulsa `/` en la lista. Los comandos se escriben inicialmente en la barra de direcciones. En Apariencia puedes mostrar un campo en la barra de título tanto con pestañas superiores como laterales. F1 abre la ayuda sin ejecutar el comando incompleto. Al escribir en la vista dividida, Ctrl+L dirige la entrada y las sugerencias a la izquierda y Ctrl+R a la derecha. Una indicación expresa `/L` o `/R` tiene prioridad.

Consulta comandos y alias con `/help`. Usa `/sort date` para ordenar por última modificación o `/filter *.txt` para ver archivos de texto. `/R sort date` ordena la derecha y `/L refresh` actualiza la izquierda. Sin división se usa el panel visible. Encierra entre comillas dobles los nombres con espacios.

`/up` sube a la carpeta superior, `/nt` añade una pestaña y `/reload` actualiza. `/r` solo actualiza y `/R` seguido de un comando indica el panel derecho.

- `/mkdir Informes` y `/touch "Plan 1.txt"` se detienen si ya existe el nombre.
- `/mkdir "Informes\Fotos"` pide confirmación para crear los niveles que falten, hasta 128 incluido el último. Ctrl+Z elimina de abajo arriba solo las carpetas vacías recién creadas y Ctrl+Y las vuelve a crear. `/touch "..\Plan 1.txt"` requiere una carpeta existente. Puedes usar rutas absolutas y variables de entorno para la carpeta superior. En rutas relativas `..` solo se permite al principio. No se crea a través de enlaces.
- `/select *.txt` selecciona entre las filas visibles y `/hidden` alterna la visibilidad de los archivos ocultos.
- `/ren "Plan 1.txt" Plan.txt` cambia el nombre de un elemento visible. Si está en otra carpeta, como en `/ren "Informes\Plan 1.txt" Plan.txt`, comprueba ambas rutas completas. Debe permanecer en su carpeta. Respeta exactamente las mayúsculas del original incluso si solo cambias el uso de mayúsculas. Se excluyen enlaces y elementos ocultos de la lista actual.
- `/move Plan.txt Informes` mueve un elemento visible. Desde otra carpeta, como en `/move "Informes\Plan 1.txt" Plan.txt`, indica un solo archivo o carpeta del mismo volumen. Comprueba origen y destino. No se permite sobrescribir, combinar o mover una carpeta a sí misma o a un descendiente. Al mover, deshacer o rehacer se actualizan las rutas de las pestañas afectadas en ambos paneles.
- `/del Plan.txt` requiere un solo nombre exacto visible y pide confirmación antes del envío a la papelera.
- `/copy Plan.txt Informes\Copia.txt` permite copiar un archivo visible con otro nombre. Con una ruta relativa o absoluta a otra carpeta, como `/copy "Informes\Plan 1.txt" Copia.txt`, comprueba origen y destino y pulsa Copiar. En ese caso se admite un archivo normal y un nombre nuevo. Se detiene si hay enlaces, nombres existentes o si se sustituye el archivo o la carpeta superior durante la confirmación.
- `/cmd`, `/powershell` y `/terminal` se abren en la carpeta actual. `/code` y `/explorer` admiten también una ruta. Instala por separado las aplicaciones externas necesarias.

La barra de direcciones con Ctrl+L, `/cd` y `/newtab` sugieren carpetas. Elige con ↑ y ↓, completa hasta el nivel siguiente con Tab y navega con Intro. Se admiten rutas relativas al panel activo y rutas con espacios entre comillas.

<a name="guide-split-view"></a>

## Vista dividida y ventanas independientes

Pulsa el rectángulo dividido de la barra de herramientas. La primera vez se abre a la derecha la ubicación izquierda, incluso si es una etiqueta. El bloqueo, el historial y la selección son independientes. Al quitar y recuperar la división, vuelve la última pestaña derecha. Arrastra el separador central para ajustar los anchos o haz doble clic para igualarlos. Cada panel conserva sus carpetas, pestañas, historial y selección. Los atajos y la barra lateral actúan en el último panel utilizado.

«Mover al panel opuesto» en el menú de una pestaña crea la división si hace falta. Si mueves la última, queda Inicio. Si ya hay dos paneles, puedes mover una pestaña bloqueada. Desbloquéala antes de crear automáticamente la división o pasarla a otra ventana. No se mueven pestañas en carga. El clic derecho en una pestaña lateral del otro panel no cambia por sí solo el destino de F5 y otros atajos.

Arrastra una pestaña superior hasta que se resalte la división y suéltala. Se insertará después de las bloqueadas del otro lado. Para mover todo un grupo, arrastra su encabezado a la barra de pestañas opuesta.

Si abres varias ventanas de la misma versión Rust, la barra de título muestra números de colores. Elige el número en el menú de ventanas abiertas de la pestaña para moverla o duplicarla en el panel activo de destino. Las bloqueadas solo se duplican. Se excluyen WPF y las ventanas de prueba con otra ubicación de configuración.

Arrastra pestañas laterales o superiores a la barra de otra ventana que comparta la configuración. Se insertan antes o después de la más cercana y entran en su grupo si lo tiene. Fuera de la barra se crea una ventana en esa posición, ajustada al área de trabajo. No se pueden separar encabezados de grupo ni pestañas bloqueadas, en carga o en proceso de filtrado.

Al duplicar o mover a una ventana nueva se conservan ubicación, filtro, orden, tamaño del texto, ancho de la vista previa, agrupación y desplazamiento. También puedes mover la última pestaña. Tras el traspaso se abre Inicio en el panel original. Si la ventana nueva no confirma que muestra la lista en 30 segundos, se conserva la pestaña original.

<a name="guide-sidebar"></a>

## Barra lateral

Arrastra el borde derecho de la barra abierta para ajustar el ancho entre 160 y 480 puntos. Haz doble clic para volver a 250. Contraída solo muestra iconos a ancho fijo. Al abrirla recupera su ancho anterior. Ambos paneles la comparten. En ventanas estrechas se limita el ancho visible sin modificar el guardado.

Al volver a abrirla se expanden los grupos y se respeta la expansión del árbol de cada unidad. La apertura se comparte con WPF. El ancho expandido es exclusivo de Rust y se guarda al soltar el ratón.

En las unidades en la nube pueden aparecer OneDrive, iCloud Photos detectado localmente y Google Drive identificado por el nombre del volumen u otros datos. Aparecer en la lista no garantiza la sincronización.

Pulsa las tres líneas de arriba a la izquierda. Con el foco ahí, → expande y ← contrae. Con la barra abierta, pulsa los encabezados de anclados, unidades, etiquetas o unidades en la nube para desplegarlos. La flecha de una unidad carga sus subcarpetas. Con la barra contraída, haz clic en el icono del grupo o enfócalo y pulsa Intro para desplegar los elementos al lado.

El acceso rápido de Inicio permite abrir carpetas conocidas como Escritorio y Descargas aunque no estén ancladas. Configuración permanece abajo.

<a name="guide-favorites"></a>

## Favoritos

En el primer inicio con una configuración nueva se anclan la papelera y las carpetas que Windows localice de Escritorio, Descargas, Documentos, Imágenes, Música y Vídeos. Se registran sin anclar las unidades disponibles, OneDrive detectado directamente bajo la carpeta del usuario y Red. Se omiten las unidades sin conexión confirmada. Si migraste la configuración o vaciaste los favoritos, no se añaden de nuevo.

Pulsa la estrella de la barra de direcciones para registrar la carpeta actual. «Anclar a la barra lateral» la muestra a la izquierda. Vuelve a pulsar la estrella para cambiar el nombre visible, anclar, desanclar o quitar el favorito. La carpeta real queda intacta.

En Favoritos busca por nombre traducido, nombre guardado o ruta. Usa ↑, ↓ e Intro para navegar y Esc para cerrar. Los botones de la derecha y el menú contextual permiten anclar, abrir en otra pestaña y editar. El menú también permite quitar el favorito. La selección sigue a la ubicación aunque cambie el orden. Los favoritos se comparten en `favorites.json` y el historial propio de Rust se guarda en `library-v1.txt`.

<a name="guide-tags"></a>

## Etiquetas

En una lista normal selecciona un archivo o carpeta y pulsa **Ctrl+K** para editar sus etiquetas. Con varios seleccionados se edita solo el de la fila activa sin perder la selección. **Ctrl+T** abre una pestaña en Rust y edita etiquetas en WPF.

Abre Etiquetas desde el menú de un archivo, carpeta o pestaña. Para crear una, elige nombre y color. Puedes aplicar o quitar etiquetas en bloque. La columna Nombre y las pestañas muestran hasta tres distintivos de color.

Pulsa una etiqueta de color en la barra lateral para ver sus elementos en la pestaña actual del panel activo. Una pestaña bloqueada o el botón central abren una nueva. El botón derecho abre la administración filtrada por esa etiqueta.

Haz clic derecho en el encabezado Etiquetas o entra en Etiquetas desde Configuración para buscar entre todas. Consulta color, nombre y orden y usa los botones de edición y eliminación. Una configuración nueva incluye Home, Hobby, Work, Photos e Important. Se respetan las existentes. Si se repite el nombre, consulta la clave en el menú. Las del sistema no se pueden editar ni eliminar. Antes de borrar una propia, quítala de todos los elementos.

La columna Ruta completa distingue resultados del mismo nombre. Pulsa el encabezado para ordenar o arrastra su borde para ajustar el ancho. Se guardan ancho, posición y visibilidad sin afectar a las carpetas normales.

- Selecciona varios con Ctrl o Mayús y arrastra desde otra columna o el espacio inferior para dibujar un rectángulo. El clic derecho en el nombre o ruta de una fila seleccionada conserva el resto.
- Puedes aplicar y quitar etiquetas, copiar (Ctrl+C), cortar (Ctrl+X) o enviar a la papelera (Supr) en bloque. Evita enviar juntos una carpeta y sus descendientes.
- Para pegar (Ctrl+V), selecciona una sola carpeta real en los resultados. No se pega en la etiqueta. Intro abre una sola selección. Con varias, copia las rutas desde el menú o consulta propiedades con Alt+Intro. Un archivo permite elegir aplicación y una carpeta permite abrir otra ventana, abrir un terminal o anclar.
- Arrastra desde un nombre al de otra carpeta de la misma lista para copiar. Ruta completa y el fondo no aceptan destinos. Al arrastrar fuera también se entrega una copia. Con un solo elemento, F2 o el menú cambian el nombre en la fila. Los homónimos de otras carpetas no cambian. La selección sigue al elemento reordenado salvo si eliges otro durante la operación.
- Con Mayús+Supr comprueba los destinos en la confirmación. Se admiten carpetas de origen distintas, pero no un padre y un hijo juntos. **La eliminación definitiva no se deshace.** El elemento desaparece de la lista, pero la ruta queda registrada. Si lo recreas en la misma ruta, recupera las etiquetas.
- Suelta elementos externos sobre el nombre de una carpeta real. Se cancela si la carpeta se sustituyó mientras estaba visible. Según la configuración, también se ofrecen las extensiones Shell y el menú clásico de Windows. Para estos dos menús selecciona elementos de la misma carpeta superior. Entre carpetas distintas siguen disponibles acciones como copiar y quitar etiquetas.

Si el almacenamiento está ocupado al editar etiquetas, se reintenta hasta unos 30 segundos en total mientras no haya otra petición de guardado ni se cierre la aplicación. En cambios de nombre o movimientos se requiere verificar el elemento en el historial. Si cambia el elemento o su asignación durante la espera, no se sobrescribe.

Las etiquetas personales de WPF se ocultan en listas y búsquedas. Si el historial y el elemento real confirman el movimiento, se actualizan las asignaciones de toda la rama y se conservan propietario y fecha. Los reintentos incluyen elementos con solo etiquetas personales. No se cambian esas asignaciones si otra conexión modificó la base de datos durante la espera o se sustituyeron el destino o sus descendientes.

Se comparte `data.db` con WPF. Si existe `tags-v1.txt`, se importan las etiquetas y asignaciones al principio sin borrar el original. Indica nombre, color y orden. El orden inicial es 100, admite negativos y se aplica de menor a mayor, desempatando por nombre. Al guardar cambios desde la búsqueda se aplican juntos solo los modificados. Los de otras ventanas se recargan al recuperar el foco.

Renombrar, mover, deshacer y rehacer en Rust actualiza también los descendientes. Incluso con numeración automática al conservar ambos o con otra identificación al cambiar de unidad, se transfieren las etiquetas si Windows confirma el traslado, desaparece el original y se verifica el destino. No se siguen copias ni movimientos en aplicaciones externas.

<a name="guide-overlays"></a>

## Superposiciones de iconos de Git y otras extensiones

Primero aparecen iconos por tipo. Al parar el desplazamiento se sustituyen por iconos Shell de los elementos visibles. Si una extensión de superposición de 64 bits registrada en Windows, como TortoiseGit, devuelve un estado, aparece la marca correspondiente. No se ejecutan comandos Git. Actualiza con F5 para volver a consultar.

Las extensiones se cargan en un proceso hijo de `FastExplorer.exe`. Si no responden, se conserva el icono por tipo. Sin la extensión no aparecerán sus marcas.

<a name="guide-columns"></a>

## Columnas de la vista Detalles

En **Configuración → Archivos y pestañas**, elige el formato de creación y última modificación. La opción de la aplicación muestra segundos o minutos transcurridos durante la primera hora, la hora si es de hoy y la fecha con hora en los demás casos. Sistema usa año/mes/día con horas y minutos y el formato universal, año-mes-día con horas, minutos y segundos.

Al principio se ven Nombre, Tamaño, Tipo y Última modificación. Añade creación y etiquetas con un clic derecho en el encabezado. Haz clic en cualquiera de las seis columnas para alternar el orden. Etiquetas muestra colores y nombres y actualiza el orden al añadir o quitar etiquetas. Ocultar la columna que ordena restablece el orden ascendente por nombre. Nombre siempre va primero.

Estado solo informa. Aparece en las carpetas de sincronización de OneDrive detectadas y en sus descendientes, según la ubicación de cada panel. Haz clic derecho en un encabezado de OneDrive para cambiar la visibilidad en todas sus carpetas.

- Se consulta primero al Shell de Windows por los elementos visibles. Sitúa el puntero sobre el icono para distinguir errores de sincronización, ausencia de datos y fallos de consulta. La celda puede quedar vacía sin información.
- Si falla el valor habitual solo se usan valores de UIStatus de Windows verificados. Se avisa si la disponibilidad local o la conservación permanente contradicen los datos de Cloud Files API.
- La indicación de uso compartido de Windows es independiente de la sincronización y puede diferir de la del proveedor. Sus distintivos adicionales pueden tener otros significados. Se muestran en el orden indicado junto a la sincronización. Si falta ancho, se da prioridad a sincronización y uso compartido de Windows. Si se ocultan todos los adicionales, pasa el puntero por el icono de sincronización para leer la información.
- El icono de sincronización mide 16 DIP al tamaño normal. Cambia con el zoom de la lista y conserva unos 2 DIP de separación.

El rectángulo de selección resalta los nombres de las filas que toca. Lleva el puntero a los bordes superior o inferior para desplazar la lista. Al soltar se confirma la selección y la barra de estado muestra la cantidad y el tamaño total.

Arrastra un nombre seleccionado para transferir toda la selección o uno sin seleccionar para transferir solo ese elemento. En la aplicación se mueve por defecto en la misma unidad y se copia entre unidades. El modo se decide al soltar. Ctrl copia. Con Mayús entre unidades la lista pasa a copiar y las pestañas rechazan la entrega. Las pestañas tampoco aceptan Alt, botón derecho ni Ctrl+Mayús.

Suelta sobre un nombre de carpeta para entrar en ella o sobre el encabezado de otra pestaña para enviar a su carpeta. Tras unos 0,7 segundos encima se activa esa pestaña y puedes elegir una subcarpeta. El nombre de un archivo, el espacio a la derecha de Nombre y el fondo apuntan a la carpeta visible.

Al salir de la ventana se cede el control a Windows para copiar o mover según permita el destino. Soltar durante la preparación cancela la operación. Desde el Explorador de Windows también se envía a la carpeta o pestaña resaltada. Ctrl y Mayús funcionan igual. Sin teclas se respeta la indicación del origen o, en su ausencia, la regla de la unidad. Se rechazan las acciones no autorizadas por el origen, la creación de enlaces y los destinos que cambien antes de soltar.

<a name="guide-external-drag-drop"></a>

### Transferencias con otras aplicaciones

Usa Ctrl para copiar. Rust solo acepta movimientos dentro de la misma unidad. Tras iniciar un arrastre externo puede necesitar tiempo para verificar el original. Espera a que acepte el movimiento o copia y revisa el contenido. Alt no crea enlaces.

Si la otra aplicación solo copia, puede quedar el original. Fast Explorer no lo elimina basándose únicamente en la notificación del resultado. Deshaz en la aplicación externa los cambios que haya realizado.

El ancho automático usa el encabezado y las filas visibles. Desplázate hasta un nombre largo antes de hacer doble clic en el borde. Las columnas visibles y su orden son comunes a todas las pestañas. Los anchos ajustados al arrastrar o hacer doble clic se recuerdan por carpeta, incluso en otra pestaña o tras reiniciar. Si no caben todas, desplázate horizontalmente.

Nombre puede reducirse a 24 DIP. Al editarlo se reserva espacio temporal para escribir. Se guardan los anchos con decimales de las 10.000 carpetas más recientes. Consulta el aviso si falla la lectura.

En el menú del encabezado, restablecer los anchos de esta carpeta quita solo sus ajustes. Se recuperan los anchos comunes guardados por WPF o los iniciales. Al tamaño normal son 350 DIP para Nombre, 100 para Tamaño, 90 para Tipo, 200 para Última modificación y 150 para Etiquetas. Se mantienen al dividir la ventana. Estado de OneDrive usa inicialmente 56 DIP para tres marcas. Restablecer las columnas y su orden recupera la composición inicial en todas las pestañas sin perder los anchos.

El orden y la visibilidad comunes se guardan en `window_settings.json`, los anchos por carpeta en `folder_column_widths.db` y los datos exclusivos de Rust en `columns-v1.txt`. Si otra ventana ocupa la base de datos, se reintentan lectura y escritura un número limitado de veces.

También puedes ocultar y reordenar las columnas de ubicación original y fecha de eliminación en la papelera. Se leen los anchos compartidos y los ajustes manuales duran solo en esa pestaña.

<a name="guide-views"></a>

## Modos de vista

Pulsa el botón de cuatro cuadrados con el botón izquierdo o derecho. Para detalles, lista, mosaicos, iconos grandes, medianos o pequeños y contenido también puedes usar, respectivamente, `/view details`, `/view list`, `/view tiles`, `/view large`, `/view medium`, `/view small` y `/view content`.

Los mosaicos muestran nombre, tamaño y última modificación en tres líneas. Contenido muestra un elemento por fila, con esos datos y la extensión junto a un icono grande. Los nombres largos ocupan hasta dos líneas. En carpetas aparece `<DIR>` y la extensión queda en blanco.

La vista se guarda por pestaña. En iconos y mosaicos, ↑ y ↓ desplazan una fila y ← y → un elemento. El rectángulo de selección se usa en Detalles. En la lista también las imágenes muestran iconos Shell.

<a name="guide-grouping"></a>

## Agrupar la lista de archivos

Desde el botón de vista o el menú contextual del fondo, agrupa por nombre, tipo o última modificación. Pulsa el encabezado para expandir o contraer el grupo en su sitio. «Seleccionar todo» en ese grupo lo selecciona en exclusiva. Ctrl+A omite elementos contraídos. La agrupación está disponible en Detalles y se desactiva al cambiar de vista.

La carpeta Descargas de Windows muestra primero los cambios más recientes. Al actualizar o restaurar una pestaña se respeta el orden elegido. En Detalles se agrupa por última modificación desde los periodos más recientes, como hoy, ayer, esta semana o la pasada. Las carpetas normales empiezan sin agrupación.

<a name="guide-preview"></a>

## Vista previa

Usa el botón de la barra de herramientas o Alt+P para abrir la vista previa a la derecha de la pestaña actual. Arrastra el borde para ajustar el ancho. Los códecs de Windows leen el primer fotograma y lo reducen a un máximo de 800 píxeles en su lado mayor. Los SVG de hasta 2 MiB se convierten en imágenes fijas de 800 píxeles en su lado mayor con `resvg` de Rust y fuentes estándar de Windows. Se omiten enlaces e imágenes incrustadas y no se ejecutan scripts.

Se muestran hasta 1.000 líneas de archivos de hasta 10 MiB en UTF-8 o UTF-16 y UTF-32 con BOM. Cada página admite 128 KiB. Usa «‹» y «›» arriba. Al final, gira la rueda hacia abajo para avanzar. Al principio, gira hacia arriba para ir al final de la página anterior. HTML y scripts aparecen como texto. Cambiar de selección cancela la carga anterior. Se omiten los elementos que Windows identifica como solo en línea.

El cambio de página se distingue del aviso por límite de líneas. Los detalles de SVG indican el alcance del soporte y si se omitieron imágenes.

<a name="guide-settings"></a>

## Configuración y guía de uso

En **Configuración → Acerca de Fast Explorer** consulta y copia las ubicaciones del JSON compartido y las preferencias propias de Rust. En un perfil aislado pueden coincidir. Bajo la versión actual, Historial de versiones resume los cambios. Consulta las precauciones e instrucciones en el [historial de cambios](../CHANGELOG.es.md).

La copia de seguridad del JSON guardado crea `backup-…` en la carpeta compartida y copia tal cual los archivos existentes `window_settings.json` y `favorites.json`, incluso dañados. No incluye borradores ni bases de datos. Para recuperar una copia, cierra ambas versiones, incluido WPF en segundo plano. Guarda los originales actuales con otro nombre y devuelve a la carpeta compartida solo los JSON del mismo nombre que hayas comprobado.

Sin preferencia de idioma se usa el de Windows o, si no se admite, inglés. En **General → Idioma** elige japonés, inglés, chino simplificado, español, alemán, francés, coreano o hindi. Se guarda al elegirlo y se ofrece reiniciar. Sí guarda también los cambios de visualización y reinicia con las pestañas y la división actuales. No o Esc cierran solo la pregunta y el idioma cambia en el próximo inicio.

El idioma se aplica a la guía, el historial de versiones, las etiquetas, las sugerencias de comandos, los errores de comillas y argumentos, los nombres de los 20 colores, las confirmaciones de la papelera y los resultados de deshacer y transferir. Los comandos, nombres reales, rutas y claves de los colores se mantienen. Algunos resultados y errores siguen en japonés. La disponibilidad de fuentes y el dibujo de caracteres complejos dependen del equipo.

Arrastra el espacio libre superior para mover la ventana de configuración y la esquina inferior derecha para cambiar su tamaño. Un doble clic arriba la centra al tamaño normal. Cerrar, × o Alt+F4 guardan los ajustes de todas las páginas y la posición y tamaño del diálogo. Esc o un clic fuera descartan los cambios pendientes. En Etiquetas puedes crear, editar y asignar etiquetas sin salir del diálogo. Tanto los cambios confirmados de etiquetas como el idioma se conservan aunque canceles la configuración.

La barra de título, configuración, confirmaciones y menús contextuales, incluidos los submenús de «Shell extensions», comparten colores. El modo claro usa el color del tema y el oscuro su propia paleta. Los elementos dibujados por extensiones, el menú clásico, las propiedades de Windows y los selectores de archivo conservan el diseño del proveedor. Se leen los tres colores de WPF. Los temas de contraste de Windows aportan colores del sistema, por ejemplo para el texto y el fondo de la lista.

En Apariencia, busca una imagen de fondo o pega su ruta completa. Ajusta opacidad y posición y pulsa Cerrar. Puedes mostrarla entera, rellenar, usar tamaño original, media altura o mosaico. Inicialmente no hay imagen. Al 0 % no se carga. Guardar otro ajuste conserva opacidades como 12,5 %. Quitar el fondo conserva el archivo original. La imagen en memoria se reduce a 2.048 píxeles como máximo en su lado mayor.

Varias ventanas Rust reciben bordes de colores distintos. Una sola ventana dividida o acompañada únicamente por WPF no los muestra. Puedes desactivarlos en Apariencia.

En Archivos y pestañas hay ejemplos de formato de fecha, opciones de pestañas superiores y laterales y posición de inserción de las laterales. Por defecto, las carpetas van primero. Con el orden del Explorador los archivos van primero en orden descendente. Cambiar solo el orden reutiliza la lista ya cargada.

El engranaje inferior izquierdo abre Apariencia, Archivos y pestañas, Inicio, Atajos de teclado e Historial de versiones, entre otras páginas. Elige entre los 20 colores compartidos con WPF. Al elegir un color en modo oscuro se activa el claro. Puedes seguir el sistema, usar modo claro u oscuro y configurar densidad, líneas de separación, posición de pestañas e historial de Windows. Las preferencias compartidas se guardan en `window_settings.json` y las exclusivas de Rust en `preferences-v1.txt`.

La altura de fila es 20 en compacta, 24 en normal y 30 en amplia. Cambiar la densidad restablece el zoom temporal de cada pestaña. Ctrl+0 vuelve al valor de la densidad elegida.

<a name="guide-inactive-tabs"></a>

## Actualizar pestañas ocultas

En General elige entre actualizar siempre, suspender a partir de cierta cantidad o suspender siempre. Por defecto, al llegar a 5 pestañas entre ambos paneles se pausan las ocultas. La cantidad se ajusta entre 2 y 100. Se aplica a las carpetas normales de discos fijos. Al reanudar se comprueban los nombres seleccionados sin añadir las filas nuevas. Usa F5 en recursos de red.

<a name="guide-vertical-tabs"></a>

## Pestañas laterales e historial de selección

Arrastra el borde derecho para ajustar el ancho entre 96 y 320 puntos como en WPF. Un doble clic vuelve a 180. En sesiones normales se guardan ancho y desplazamiento por panel. Si hay poco espacio, el ancho visible se reduce temporalmente para dejar sitio a la lista. Cuando hay nombres largos, la barra horizontal inferior desplaza solo el texto. Iconos, candados y botones de cierre permanecen en su sitio.

Cambia la orientación a la izquierda de Minimizar. Tras pulsar una pestaña lateral, ↑ y ↓ recorren pestañas y encabezados. Intro o Espacio en un encabezado cambia su expansión. Se omiten las pestañas contraídas. Esc o Intro sobre una pestaña devuelven el teclado a la lista. La orientación se guarda al cerrar normalmente.

Ctrl+Tab y Ctrl+Mayús+Tab también omiten grupos contraídos. Al cerrar la pestaña activa al final del grupo, se activa la anterior del mismo grupo si existe. El clic derecho en el espacio inferior permite recuperar pestañas y elegir su disposición.

Las flechas a la derecha del nombre de la aplicación recorren el historial de selección del panel activo. Se conservan hasta 100 entradas y se quitan las pestañas cerradas. Para recorrer carpetas usa las flechas bajo la barra de direcciones.

Arrastra el nombre sobre otra pestaña para reordenar. Haz doble clic en cualquier orientación para bloquear o desbloquear. El menú permite también bloquear, duplicar o cerrar las demás o las de un lado. Al arrastrar hacia arriba o abajo en la barra lateral se desplaza automáticamente. Suelta en el espacio final para dejar la pestaña después del último grupo, fuera de él. Pasa el puntero por una pestaña de carpeta para ver la ruta completa y sus etiquetas.

Las pestañas bloqueadas se reúnen al principio y se reordenan entre sí. Al navegar a otra ubicación, si se carga correctamente se abre en otra pestaña. Se conservan la ubicación original y su historial. Desbloquea antes de cerrar con Ctrl+W, botón central, menú o acciones colectivas.

Una pestaña duplicada hereda ubicación, grupo, filtro, orden y desplazamiento. Empieza desbloqueada y con historial nuevo. Para recuperar una pestaña cerrada, pulsa el reloj o haz clic derecho en «+». Ctrl+Mayús+T recupera la última.

<a name="guide-tab-groups"></a>

## Grupos de pestañas

Haz clic derecho en una pestaña y crea un grupo desde «Grupo de pestañas». Elige nombre y uno de siete colores o uno personalizado y revisa la vista previa. Puedes cambiarlos después. Al cancelar la edición, el grupo conserva el nombre y color iniciales. Desde el menú también puedes entrar o salir de un grupo existente.

Pulsa un encabezado para expandir o contraer. Con el botón derecho puedes cambiar el nombre y color, añadir una pestaña o disolver el grupo sin cerrarlas. Arrastra el encabezado para mover todas juntas. Con dos paneles, suéltalo en la barra opuesta o usa el menú para mover el grupo al otro lado. Se conservan los bloqueos. Si alguna pestaña está cargando, espera antes de cambiar de panel.

Las bloqueadas van primero en el grupo. Ambas orientaciones guardan nombre, color, pertenencia y expansión en la sesión normal.

<a name="guide-sessions"></a>

## Retomar el trabajo anterior

Cada ventana guarda por separado pestañas, división, posición, orientación y apertura de la barra lateral. Si surge un conflicto, cancela para seguir trabajando o cierra sin guardar para conservar lo que guardó otra ventana. Algunos cambios sin conflicto ya pueden haberse guardado.

Si la restauración suspende la escritura, abre la advertencia de la barra de estado.

- Si falta un grupo, repara la pertenencia de las pestañas. Se guarda una copia de seguridad y se eliminan solo las referencias a grupos inexistentes.
- Guardar las pestañas actuales por separado escribe las recuperadas y la vista actual en `recovered-tabs-…` dentro de la carpeta de configuración. Copia la ruta y, en otra sesión de PowerShell, asígnala a `$env:FAST_EXPLORER_SETTINGS_DIR` antes de iniciar la aplicación. Se conservan la configuración original y el próximo inicio habitual. Los favoritos y la base de datos de etiquetas quedan fuera de la copia.

Al iniciar sin argumentos y cerrar normalmente se guardan orden y ubicación de las pestañas, orden de archivos, filtros, tamaño del texto, pestaña seleccionada, división y proporción, apertura de navegación, posición, tamaño y maximización de la ventana. Consulta el [esquema de sesión](interoperability/session-schema.es.md). Rust guarda la vista propia en `%LOCALAPPDATA%\FastExplorer.Rust\session-v1.txt`.

El próximo inicio da prioridad a las pestañas visibles y carga las otras al seleccionarlas por primera vez. Si la carpeta activa izquierda tiene letra de unidad y usa Detalles por nombre ascendente sin filtro, se carga a la vez que se inicializan los gráficos.

Una ventana abierta con una carpeta indicada no restaura ni sobrescribe esa sesión. Los cambios previos de otra ventana en la sesión compartida se conservan. Al reiniciar vuelven el ancho de la vista previa, la agrupación y el desplazamiento, ajustado al final si hay menos elementos. No se guardan la selección de archivos ni la expansión de cada grupo de la lista.

<a name="guide-cut-paste"></a>

## Cortar y pegar

Si pulsas Ctrl+V mientras se carga el destino, se pega al terminar. Cambiar de pestaña, destino o contenido del portapapeles cancela la espera. Tras actualizar la lista se seleccionan los elementos pegados, salvo si ya cambiaste la selección, empezaste a escribir o cambiaste de pestaña.

Las copias de `Informe.txt` en la misma carpeta reciben nombres como `Informe - Copia.txt` e `Informe - Copia (2).txt`. Si aparece un elemento justo antes de guardar y cambia el nombre final, se muestran hasta tres nombres definitivos.

Puedes arrastrar a una pestaña o al panel opuesto. En Detalles, apunta al nombre de la carpeta. Se cancela si cambia la ubicación de la pestaña, no se confirma el acceso de escritura o intentas enviar una carpeta a sí misma o a uno de sus descendientes.

Ctrl+X y Ctrl+V mueven a otra carpeta de la misma unidad. Entre unidades copian y conservan el original. En red se comparan el servidor y el recurso compartido. Se decide por elemento aunque haya varios orígenes. Se omiten solo los que se pegan en su propia carpeta superior.

Sin una indicación de movimiento verificable no se interpreta la operación como cortar. Si se indican a la vez copia y movimiento o solo quedan datos privados antiguos de corte, el pegado se detiene. Vuelve a copiar o cortar en la aplicación de origen.

Los elementos ya movidos dejan de verse atenuados y no se procesan de nuevo desde el mismo portapapeles. Puedes volver a pegar los copiados, omitidos o las carpetas movidas parcialmente. El registro de movimientos dura solo en ese proceso. El contenido del portapapeles de otras aplicaciones no se modifica.

<a name="guide-conflicts"></a>

## Archivos con el mismo nombre en el destino

Al pegar, arrastrar o clasificar, si el destino inmediato contiene un archivo con el mismo nombre, compara tamaño y fecha y elige reemplazar, omitir o conservar ambos. Solo puedes omitir antes de completar la comparación. Esc cancela toda la transferencia. Si los datos cambiaron al continuar, la operación se detiene.

Pulsa el triángulo izquierdo para ver las dos rutas en la lista. Pasa el puntero por una ruta relativa para ver ambas completas. Detalles ajusta las rutas largas a varias líneas y permite comparar rutas, tamaños y fechas de modificación. Usa Tab para llegar al botón e Intro para abrir. Esc vuelve a la lista sin perder la selección.

- Para carpetas del mismo nombre se examinan únicamente los niveles presentes en ambos lados. La búsqueda suele limitarse a 512 elementos y 150 milisegundos. Entre unidades fijas llega a 4.096 elementos y 1,2 segundos.
- Si se alcanza el límite, antes de transferir puedes pedir una comparación adicional una vez, con un máximo aproximado de 16.384 elementos y 30 segundos. Al terminar, la transferencia no empieza sola. Aunque se alcance el nuevo límite, puedes elegir por separado en los niveles ya comparados.
- Windows combina las carpetas que queden sin comprobar tras pedir confirmación. Puede encontrar conflictos adicionales y volver a preguntar al reemplazar. **La aplicación no puede deshacer las combinaciones realizadas por Windows.** Se respeta el contenido existente aunque solo se combinen carpetas vacías. Se detiene la operación si se encuentran enlaces que no se puedan verificar.
- Si no se pueden reproducir el propietario o los permisos de origen, la aplicación conserva la carpeta vacía original al combinar y detiene el movimiento si la combinación corresponde a Windows. Si la propia carpeta tiene flujos de datos con nombre o su estado no se puede verificar, se detiene el movimiento con combinación en la aplicación.

La barra de estado muestra preparación, transferencia y registro de la copia. El porcentaje es una estimación por unidades de trabajo notificadas por Windows. Cancelar detiene la operación en el siguiente punto posible. **Lo ya transferido permanece.** Si no se puede verificar el origen o la carpeta superior justo antes de empezar, se muestra su ruta.

Se cuentan aparte las notificaciones de error dentro de carpetas y los elementos seleccionados fallidos. Mientras se muestra el error, Detalles en la barra de estado permite revisar las primeras 128 notificaciones por elemento de Windows, el número restante y los elementos cancelados antes del envío. Los detalles no se guardan en un archivo. Ctrl+Z excluye las copias sin contenido verificado.

Tras pegar se seleccionan en orden de lista los elementos confirmados por Windows y se desplaza la vista hasta el primero. Al conservar ambos se usa el nombre numerado definitivo. Se excluyen los omitidos y los ocultos por el filtro.

Si quedan elementos omitidos o recién añadidos al combinar durante un movimiento, se conserva también la carpeta de origen. En combinaciones realizadas por la aplicación, Ctrl+Z devuelve los descendientes registrados, incluso en niveles sin conflictos. Solo se retira una carpeta vacía original si se pueden restaurar sus permisos.

<a name="guide-permanent-delete"></a>

## Eliminación definitiva

Selecciona elementos en la lista y pulsa **Mayús+Supr**. Verás el nombre o la cantidad seleccionada. Sí elimina sin pasar por la papelera. **No se puede deshacer con Ctrl+Z.** Supr por sí solo envía a la papelera.

La opción inicial es No. Pulsa Intro sin cambiarla, Esc, Alt+F4 o haz clic fuera para cancelar. Mientras editas un nombre o escribes un filtro no empieza una eliminación definitiva.

Eliminar una carpeta incluye su contenido. En enlaces simbólicos y puntos de unión se elimina solo el enlace sin recorrer el destino. Si se sustituye un elemento o su carpeta superior durante la confirmación, se omite ese elemento. Si hay errores por bloqueos o permisos, no se recupera lo ya eliminado. Las cifras de éxito y fallo cuentan los elementos seleccionados.

<a name="guide-history"></a>

## Historial de operaciones

Cada ventana comparte entre sus dos paneles un historial de hasta 50 operaciones de creación, copia, cambio de nombre, envío a la papelera y movimiento en el mismo volumen, incluida la numeración al conservar ambos. Si el otro panel termina una operación mientras deshaces o rehaces, se añade al terminar ese proceso. El historial se borra al reiniciar. En un campo de edición, Ctrl+Z se aplica al texto.

- **Creación.** Si cambiaste el nombre al crear una carpeta o archivo de texto vacío, deshaz primero el cambio de nombre y pulsa Ctrl+Z otra vez para deshacer la creación. Funciona también con `/mkdir` y `/touch`. No se puede si se ha escrito en el archivo, quedan elementos en la carpeta o hay flujos con nombre. Ctrl+Y vuelve a crear si el nombre está libre y permite rehacer después el cambio de nombre.
- **Copia.** Las nuevas copias, incluidas las que conservan ambos archivos o cambian de nombre con `/copy`, se registran en una carpeta temporal del destino antes de hacerse visibles. Ctrl+Z comprueba la identidad del archivo, atributos y SHA-256 del contenido y flujos con nombre. Si se añadió o cambió algo, o un bloqueo impide comprobar un solo elemento, no se empieza a borrar la carpeta. Ctrl+Y comprueba contenido y estructura del origen y repite la copia solo si el nombre de destino sigue libre. No se trasladan las etiquetas del original.
- **Papelera.** Antes de enviar se verifican el elemento y su carpeta superior. Si se sustituyeron después de abrir la confirmación, se detiene el envío. Aunque haya fallos parciales, se registran los éxitos que Windows confirme con el identificador de destino. Ctrl+Z comprueba la identidad en la papelera y restaura solo si el nombre original está libre. Si el resultado tarda, se consulta de nuevo sin repetir la restauración. Ctrl+Y comprueba identidad, atributos y carpeta superior del elemento restaurado.

El registro de copias se limita normalmente a 4.096 elementos por operación, incluidos los flujos con nombre, y 256 MiB en total. Si la estimación supera el límite o es incompleta, puedes ampliar el historial para esa transferencia hasta 16.384 elementos y 1 GiB. Se lee el destino para registrarlo, lo que requiere tiempo extra. Los descendientes cuentan y la ampliación también se aplica a una sola carpeta.

En unidades fijas se dedican unos 150 milisegundos a estimar cantidades y tamaños, incluido el contenido de carpetas. Se distingue entre una estimación incompleta por red, archivos sin conexión o enlaces, y superar el límite confirmado. Si un solo elemento supera incluso el límite ampliado, se avisa sin ofrecer la ampliación.

Puedes copiar elementos de solo lectura, enlaces, elementos sin verificar o que superen los límites, pero quedan fuera del historial. Si ocurre, se indica cuántos se registraron y cuántos quedaron fuera junto con hasta tres rutas excluidas. **Si no se registró nada, Ctrl+Z actuará sobre la operación anterior registrada.** Tampoco se registran reemplazos ni combinaciones delegadas en Windows. Si quedan datos sin confirmar en una carpeta temporal, se muestra su ubicación.

Al deshacer se verifican identidad, fechas de creación y modificación, tamaño y atributos. No se sobrescribe un elemento distinto en el lugar original. También se cancela si se recreó otra carpeta entre la raíz y la carpeta superior. Al combinar, si Rust retiró carpetas superiores vacías, las vuelve a crear desde arriba y devuelve los elementos. Si un nombre está ocupado, no se restaura bajo él.

Las carpetas superiores con permisos específicos o herencia desactivada permanecen en su sitio. Al recrearlas se restaura la fecha de creación y solo se devuelven los descendientes si coinciden propietario, grupo y permisos originales. No se modifican los permisos. No se registran enlaces, sustituciones ni elementos cuya identidad antes y después sea incierta. Tras deshacer parcialmente solo se puede rehacer la parte que salió bien. Se seleccionan los elementos que vuelven a la lista actual de la pestaña usada.

<a name="guide-recycle-bin"></a>

## Papelera de reciclaje

Ábrela en la pestaña actual desde Acceso rápido en Inicio o desde la barra lateral si la anclaste en WPF. El botón central abre una pestaña nueva. Puedes retroceder, avanzar o subir a Inicio.

Se muestran primero los eliminados más recientes y se respeta la prioridad de carpetas. Pulsa Nombre, ubicación original, fecha de eliminación, tamaño, tipo o última modificación para ordenar sin perder la selección. Pulsa de nuevo para invertir el orden. Si falta la fecha de modificación, se usa la de eliminación. Para actualizar también puedes hacer clic derecho en el espacio libre fuera de las filas y barras de desplazamiento.

- Usa ↑, ↓, Re Pág, Av Pág, Inicio y Fin. Con Mayús seleccionas un intervalo.
- Escribe el principio del nombre para recorrer coincidencias en el orden visible. Repite una letra para ir a la siguiente.
- Selecciona varios con Ctrl+clic, Mayús+clic o Ctrl+A. Arrastra desde otra columna o un espacio libre para seleccionar con un rectángulo. Ctrl añade a la selección. Esc cancela el arrastre o, en reposo, quita la selección.

Arrastra los nombres al Explorador de Windows u otras aplicaciones. Antes de empezar se comprueba que toda la selección siga en la papelera. Soltar o cambiar la selección durante la preparación cancela el arrastre.

Intro abre la confirmación de restauración. Los botones y el menú contextual también permiten restaurar o eliminar definitivamente. En la papelera, tanto Supr como Mayús+Supr piden confirmación para eliminar definitivamente. La opción inicial es No. Esc solo cierra la confirmación. **Sí elimina definitivamente sin nueva confirmación ni posibilidad de deshacer.**

También se confirma la restauración desde el menú. Tras la confirmación se comparan identificadores Shell y datos de cada elemento. Solo se envía la operación a Windows si los identificadores son únicos y todos los elementos coinciden. Si otra aplicación restauró o eliminó alguno, actualiza la lista y vuelve a seleccionar los que queden.

Si ya existe un archivo o carpeta con el mismo nombre en el destino, se conserva el elemento en la papelera sin sobrescribir nada. Si varios vuelven al mismo nombre y ubicación, se restaura solo el primero en el orden de procesamiento. Resuelve el conflicto y restaura los demás.

Al terminar se indica el número restaurado o eliminado definitivamente. Si no se pudo verificar la identidad del archivo restaurado, comprueba el lugar original antes de repetir. Al recargar se vuelven a seleccionar los elementos restantes y se muestra la primera fila seleccionada. Si falla la recarga, se conserva la selección y se bloquean ambas operaciones hasta actualizar correctamente. Los elementos cuyos detalles no se pueden leer se cuentan y se excluyen de las operaciones.

La papelera visible se actualiza al volver a la aplicación o cambiar el contenido desde otra pestaña o panel. Si hay una operación o confirmación en curso, se espera a que termine.

<a name="guide-touchpad"></a>

## Navegar por el historial con el panel táctil

En Windows 11 24H2 o posterior, activa el gesto de dos dedos en General. Inicialmente está desactivado. Coloca el puntero sobre la lista y desliza dos dedos en un panel táctil de precisión a la derecha para retroceder o a la izquierda para avanzar. Levántalos al resaltarse la flecha. Invierte la dirección a mitad del gesto para cancelar. No se navega al escribir o con un diálogo abierto.

Para comprobar el registro en un equipo compatible, ejecuta `cargo test --release --bin FastExplorer register_and_release_touchpad -- --ignored`. Se usan las funciones de Microsoft para [registrar la entrada](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/registertouchpadcapable) y [obtener la posición del contacto](https://learn.microsoft.com/windows/win32/input-precisiontouchpad/getpointertouchpadinfo). Los equipos incompatibles conservan el manejo habitual de la entrada.

<a name="guide-exit"></a>

## Cerrar la ventana y salir

El botón de cierre de la ventana principal o Alt+F4 guarda la sesión y cierra la versión Rust. Espera a que terminen las operaciones de archivo o las confirmaciones de configuración pendientes. Si hay varias ventanas, solo se cierra esa. En el próximo inicio se abre un proceso nuevo.

El reinicio rápido solo afecta a WPF. Rust no ofrece un interruptor de permanencia en segundo plano. Incluso con ajustes compartidos, conserva `KeepRunningInBackground` sin modificarlo ni añadirlo si falta. Si una versión Rust anterior sigue en el área de notificación, ciérrala completamente desde su menú antes de actualizar.

<a name="guide-home"></a>

## Inicio e historial

Inicio agrupa Acceso rápido, PC, ubicaciones de red y archivos recientes. Pulsa los encabezados para contraer y los elementos para abrir. El botón central abre carpetas en pestañas nuevas. Usa la carpeta del usuario para abrir tu perfil. En las ubicaciones de red aparecen las unidades asignadas y Red.

Acceso rápido da prioridad a las carpetas estándar registradas como favoritas y a la papelera. Después muestra los demás anclajes y carpetas recientes sin duplicados.

PC muestra barras de capacidad de las unidades fijas que se puedan consultar. Las de unidades extraíbles y discos RAM aparecen si se obtiene pronto la información después de mostrar la lista. Puedes ocultar las ubicaciones de red en Inicio y volver a mostrarlas desde **Configuración → Inicio**.

Red muestra los equipos, escáneres, impresoras, otros dispositivos y equipos multifunción detectados por Windows. Cada encabezado contrae su categoría. Abrir un dispositivo ejecuta la acción asignada por Windows y conserva la pestaña actual. Escribe `\\servidor` en la barra de direcciones para ver sus recursos compartidos. Haz clic derecho en un dispositivo, equipo o recurso para abrirlo o copiar la ruta. Usa el menú del fondo para actualizar.

Se reutilizan las listas de equipos, dispositivos y recursos durante 15 segundos. F5 fuerza una consulta. Hay hasta dos búsquedas simultáneas. Las pestañas en la misma ubicación comparten resultados. Al llegar a 45 segundos se muestran los elementos encontrados y un aviso. Si se interrumpe una actualización también se conservan los elementos anteriores. Reintenta con F5. Dentro de los recursos compartidos también se deja de esperar tras 45 segundos. Si falla la conexión, se mantienen la lista y el historial anteriores. Aunque Windows siga trabajando, los resultados tardíos no sustituyen la vista.

En **Configuración → Inicio → Acceso rápido**, elige cuántas carpetas recientes recordar, entre 1 y 10. El valor inicial es 10. Se ordenan por frecuencia y, en caso de empate, por último acceso más reciente. Si el historial antiguo de WPF solo tiene rutas, al volver a abrir una carpeta se empiezan a contar los usos conservando el orden previo. Las carpetas sin conexión se ocultan temporalmente y se mantienen en el historial. Vuelve a Inicio o pulsa F5 cuando se restablezca la conexión.

Se muestran hasta 10 archivos recientes combinando el historial de la aplicación y el acceso rápido de Windows. La administración del historial de Inicio borra solo el historial interno. Se conservan el historial de Windows y los propios archivos.

La flecha de expansión junto a la unidad carga las subcarpetas de ese nivel. La última pestaña permanece hasta cerrar la ventana.

[Volver arriba](#guide-top) · [README](../README.es.md)
