# Cómo se guardan las sesiones

<p align="center">
  <a href="session-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="session-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="session-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="session-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="session-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="session-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="session-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

[Si no se restaura la sesión tras copiar los archivos](#restore) · [Crear un JSON de ejemplo sin datos reales](#sample) · [Compatibilidad con rutas virtuales](#virtual-paths)

`window_settings.json` es la referencia en el inicio normal. Cada ventana toma como base de guardado el estado leído al arrancar. Los cambios en los ajustes compartidos se gestionan aparte del registro de la última ventana cerrada. StoreRestartSession de WPF para actualizaciones de la Store y los datos de transferencia entre ventanas de Rust son independientes de esta sesión.

| Vista | Prefijo de los arrays | Clave de selección |
|---|---|---|
| Única | Ninguno | SelectedTabIndex |
| Panel izquierdo | LeftPane | SelectedLeftPaneTabIndex |
| Panel derecho | RightPane | SelectedRightPaneTabIndex |

Añada TabPaths, TabLocks, TabGroupIds y TabGroups a cada prefijo. TabPaths[i] es una cadena vacía para Inicio y normalmente una ruta absoluta en los demás casos. TabLocks[i] vale false si se omite y TabGroupIds[i] es null si la pestaña no tiene grupo. La selección empieza en cero. Cada elemento de TabGroups contiene Id, Header, Color (por ejemplo `#FF1E90FF`) e IsExpanded. El Id de tipo cadena se convierte al ID numérico de Rust y viceversa. Los grupos existentes heredan el ID y las propiedades adicionales de su registro. Se excluyen las pestañas cerradas expresamente de los nuevos arrays paralelos.

- IsSplitPaneEnabled determina qué arrays usar. En la vista única se conserva el panel derecho inactivo. No se inserta un panel aislado en la sesión de otra ventana.
- Si la sesión del archivo ha cambiado desde la lectura, prevalece el guardado anterior. Los cambios de la última ventana cerrada pueden quedar sin guardar. Los ajustes compartidos aún pueden actualizarse. La sesión no es una instantánea conjunta de todas las ventanas.
- Solo se omiten las pestañas con ubicaciones no admitidas. La selección, los bloqueos y los grupos se relacionan por el índice original. Las pestañas cuyo grupo falta se muestran sin grupo.
- En la vista dividida se prueba TabPaths si no se pueden recuperar las pestañas izquierdas. Si el panel derecho está vacío, aparece Inicio. Ambos usan TabDisplayMode. Si falla la restauración, se muestra un aviso al pie de la ventana y se bloquea el guardado de sesión al salir. Mientras persista el problema, los cambios de pestañas de esa ejecución no se conservarán.
- Al cerrar la ventana, Rust termina de guardar y sale independientemente de la opción de espera de WPF. WPF evita reescribir una sesión antigua al iniciarse oculto por primera vez o al salir sin mostrarse tras una [notificación de Rust](resident-process.es.md).
- La posición y el tamaño se convierten entre coordenadas lógicas de WPF y píxeles físicos de Rust usando los DPI del sistema. Falta probar los cambios entre pantallas con distintos DPI combinados con desconexiones de monitores.
- La sesión normal de WPF no incluye el panel activo, la proporción de división ni la ordenación, el zoom, los filtros, la vista previa o el desplazamiento de cada pestaña. Rust conserva una sesión local y reutiliza la vista cuando coinciden el índice y la ruta. Las filas seleccionadas y el historial de navegación no se comparten.

Rust comprueba por separado las pestañas y la posición de la ventana y guarda las partes sin conflicto. Conserva los cambios guardados por otra ventana y avisa de los conflictos detectados antes de salir. Quedan limitaciones como la posible reutilización del ID al recrear enseguida un grupo en la misma posición, los colores propios de WPF y la reparación manual de arrays incorrectos.

<a name="restore"></a>

## Si no se restaura la sesión tras copiar los archivos

1. Conserve los originales y copie solo `window_settings.json` y `favorites.json` en un directorio de pruebas vacío. En una sesión nueva de PowerShell, indique la ruta absoluta de destino, por ejemplo `$env:FAST_EXPLORER_SETTINGS_DIR = 'C:\Test\Profile'`. Ejecute el EXE corregido desde esa consola sin argumentos. No mezcle los datos con su perfil habitual. Cierre la consola al terminar.
2. Pulse el icono de aviso de la parte inferior. La primera incoherencia puede aparecer como `LeftPaneTabGroupIds[2]`. El índice empieza en cero, así que revise la tercera pestaña de la izquierda. Si hay un error de sintaxis, compruebe la línea y la columna. Para errores de codificación revise el BOM. Los archivos se leen independientemente. Se admite UTF-8 con o sin BOM y UTF-16 LE o BE con BOM. Las actualizaciones usan UTF-8.
3. Empiece solo con la versión, el nombre del archivo, el campo y motivo del aviso y la cantidad de pestañas por lado. Si el equipo de pruebas no reproduce el fallo, cree datos ficticios como se indica a continuación. Compruebe que generan el mismo aviso antes de compartirlos.

<a name="sample"></a>

### Crear un JSON de ejemplo sin datos reales

Cree un archivo nuevo. Evite los reemplazos masivos en el original y no comparta registros completos.

- Reproduzca solo los arrays y las selecciones de la tabla, IsSplitPaneEnabled y TabDisplayMode. Respete las mayúsculas, la longitud y el orden, null, las cadenas vacías, las omisiones y la distinción entre números y cadenas. Mantenga la codificación y el BOM.
- Use rutas de prueba como `"C:\\Test\\Folder01"`, etiquetas como `"tag:sample"`, rutas virtuales no admitidas como `"unknown:sample"` y nombres de grupo como `Group1`. Sustituya cada ID por el mismo alias en todas sus apariciones y conserve los duplicados y las referencias ausentes.
- Para los favoritos, cree en otro archivo un array ficticio como `[{"Path":"C:\\Test\\Folder01","Name":"Sample","IsPinned":true}]`. Añada DetailsColumns, Theme y otros campos uno por uno solo si hacen falta. No comparta rutas internas, nombres de usuarios o equipos, historial, URL, comandos, imágenes de fondo ni bases de datos.

<a name="virtual-paths"></a>

## Compatibilidad con rutas virtuales

Se contrastaron el guardado, la restauración, la detección de red y la búsqueda por etiquetas con WPF `8bee3ae`. Las pestañas de las vistas única, izquierda y derecha usan las mismas reglas.

| Valor JSON | Comportamiento normal de Rust |
|---|---|
| `""`, `null` | Inicio. Se guarda como cadena vacía. |
| `"shell:RecycleBinFolder"` | Papelera de reciclaje |
| `"shell:NetworkPlacesFolder"` | Red |
| `"\\\\server"`, `"//server"` | Recursos de la raíz del servidor. Dentro de un recurso se usan rutas UNC normales. |
| `"tag:品質"`, `"Tag:Work/Plans"` | Búsqueda por etiqueta. Se restaura incluso sin etiquetas registradas. |
| Otros valores `shell:`, esquemas desconocidos y claves de etiqueta solo con espacios o con caracteres de control | Valor no admitido o inválido. Se avisa y se bloquea la sobrescritura de la sesión. |

En `data.db`, el identificador es `tag_keys.key`. Cambiar el nombre de la etiqueta no altera la clave. La comparación ignora mayúsculas y las asignaciones proceden de etiquetas compartidas con `owner IS NULL`. A diferencia de las rutas, no se expande `%`, no se sustituyen separadores ni se recorta el final. El JSON conserva la clave y el prefijo originales.

Las etiquetas registradas usan su nombre visible. Aunque cambie el nombre de `tag:qa_2026` a «Revisión del proceso», la ruta guardada sigue siendo `tag:qa_2026`. En la versión normal, pulse el botón central sobre una etiqueta lateral para abrir su clave en una pestaña nueva.

Copiar solo `window_settings.json` no migra las asignaciones. Si faltan la base de datos, la etiqueta o las asignaciones, la pestaña permanece abierta con la lista vacía. Omitir archivos ausentes de la lista no elimina sus asignaciones de la base de datos.
