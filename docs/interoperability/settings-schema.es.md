# Configuración y favoritos

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="settings-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

[Ubicación de los archivos](#locations) · [Uso compartido y migración única](#migration) · [Formato y lectura](#format) · [Propiedades de WPF](#properties) · [Protocolo de guardado](#save) · [Favoritos](#favorites)

<a name="locations"></a>

## Ubicación de los archivos

| Modo de inicio | Ubicación de window_settings.json y favorites.json |
|---|---|
| WPF local o Rust sin empaquetar | Normalmente %LOCALAPPDATA%\FastExplorer |
| WPF de Microsoft Store | La misma ruta lógica. Los archivos físicos pueden estar en la ubicación habitual o en %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer |
| Rust con FAST_EXPLORER_SETTINGS_DIR definida | La ruta absoluta indicada. También cambia la ubicación de los archivos txt y las bases de datos propios de Rust. |

En Windows 11, la virtualización de MSIX puede crear archivos en un área privada del paquete. Al leer se da prioridad a esa área y, si falta el archivo, se consulta la ubicación habitual. Actualizar un archivo directamente puede dar un resultado distinto al de sustituirlo por uno temporal. Compruebe dónde está **cada archivo**, sin basarse en el orden de instalación. Consulte la [especificación de virtualización de Microsoft](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization).

Las aplicaciones comparten la configuración cuando abren el mismo archivo físico. En un inicio normal, Rust no busca en el área privada del paquete. Si hay JSON en ambos lugares, no selecciona el más reciente ni los combina automáticamente. No hay un argumento para cambiar el directorio de configuración. Si se indica una carpeta, se abre esa ubicación. Para comprobar la restauración, inicie un proceso nuevo sin argumentos.

<a name="migration"></a>

### Uso compartido y migración única

- **Uso compartido.** Deben coincidir tanto el archivo físico como la ruta usada para el bloqueo. Las versiones compatibles usan un mutex con nombre por archivo. La ruta lógica del paquete y la ruta redirigida indicada desde fuera generan nombres de bloqueo distintos. Las versiones anteriores pueden carecer de bloqueo compartido y guardado de cambios parciales. Evite escrituras simultáneas. Cierre por completo una versión, incluidas las instancias de WPF o de Rust antiguo en el área de notificación, antes de usar la otra. Los cambios pueden tardar en reflejarse en ventanas abiertas.
- **Migración única.** Cierre ambas aplicaciones y haga una copia de seguridad del origen y el destino. Compare las dos ubicaciones archivo por archivo. Copie los JSON elegidos en otro directorio vacío, conserve la configuración auxiliar de Rust que necesite y defina la variable solo para el proceso que va a iniciar. Si apunta directamente a los originales de la Store, Rust escribirá en ellos al salir. Deje intactas las variables de entorno del usuario. StoreProfile es un ejemplo de nombre sin tratamiento especial.
- Verifique en conjunto la división de paneles, el orden, la selección, los bloqueos y los ID de grupo de las pestañas de ambos lados. Compruebe por separado los favoritos y el historial. Conserve las copias de seguridad hasta verificar el cierre normal y el reinicio. La migración de JSON excluye las bases de datos de etiquetas y anchos por carpeta.

Si en el futuro se incluyen ambas aplicaciones en un MSIX, pruebe la lectura y escritura con el mismo ID de paquete y la misma virtualización. Compruebe las ubicaciones físicas antes y después de actualizar. Si cambia el destino, busque orígenes solo cuando el usuario elija migrar. Si ambas ubicaciones contienen datos, presente un resumen para que pueda elegir. Valide en un área aparte antes de cambiar y permita revertir el cambio si falla.

<a name="format"></a>

## Formato y lectura

El directorio compartido predeterminado es `%LOCALAPPDATA%\FastExplorer`. En pruebas, asigne la misma ruta absoluta en `FAST_EXPLORER_SETTINGS_DIR` a ambos procesos. Se rechazan las rutas relativas. El archivo `window_settings.json` de WPF contiene un objeto JSON en UTF-8 con claves sensibles a mayúsculas. No se añade un campo de versión. Se admiten BOM, comentarios y comas finales. El formato de fecha usa una enumeración y el historial usa ticks UTC. Las rutas son cadenas de Windows con escape JSON. No se rastrean los ajustes del sistema de WPF ni los archivos del usuario para completar los datos.

Rust conserva los archivos txt preferences-v1, library-v1, columns-v1 y session-v1 en `%LOCALAPPDATA%\FastExplorer.Rust` como datos auxiliares locales. Tienen prioridad los valores explícitos compartidos. Al guardar se conservan los nodos JSON de campos no admitidos y futuros valores de enumeración. Se compara el estado inicial de la interfaz con el editado para distinguir valores desconocidos y predeterminados. Pueden cambiar los espacios, el orden de las propiedades y los comentarios. No se admiten claves duplicadas.

`IsNavigationPaneOpen` comparte el estado abierto o cerrado de la barra lateral. WPF fija el ancho desplegado en `OpenPaneLength="250"`, por lo que Rust guarda solo ese ancho en `preferences-v1.txt`, bajo `sidebar_width`. Las pestañas verticales siguen usando `LeftSideTabWidth` y `RightSideTabWidth` para los dos paneles.

<a name="properties"></a>

## Propiedades de WPF

Los valores predeterminados proceden de la inicialización de WindowSettings en WPF. Todas las propiedades son opcionales. Solo se escriben nuevos valores null si la propiedad los admite expresamente. Consulte [Sesiones](session-schema.es.md) para el orden de los arrays de pestañas y los ID de grupo.

| Clave | Tipo y valor predeterminado | Uso en Rust |
|---|---|---|
| Width, Height, Left, Top | double 1100, 650, "NaN", "NaN" | Posición y tamaño restaurados. NaN se guarda como cadena. |
| State | int 0 | 0 normal, 2 maximizada. Las ventanas minimizadas se restauran al estado normal. |
| SettingsWindowPlacement | object? null | Cada aplicación gestiona la posición de su ventana de configuración. Se conserva el valor de WPF. |
| ShowWindowBorder | bool true | Borde para varias ventanas |
| Theme | string System | System, Light, Dark |
| ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode | string? null | Nombre del color, color principal, barra y acento. Admite preajustes y valores RGB individuales. |
| TabPaths, LeftPaneTabPaths, RightPaneTabPaths | string[] vacío | Orden de las pestañas |
| TabLocks, LeftPaneTabLocks, RightPaneTabLocks | bool[] vacío | Bloqueos de pestañas |
| TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds | (string/null)[] vacío | Grupo de cada pestaña |
| TabGroups, LeftPaneTabGroups, RightPaneTabGroups | object[] vacío | Orden de los grupos |
| SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex | int 0 | Pestaña seleccionada |
| IsSplitPaneEnabled | bool false | Paneles en paralelo |
| LeftSideTabWidth, RightSideTabWidth | double 180 | Anchos de pestañas verticales |
| LeftSideTabVerticalOffset, RightSideTabVerticalOffset | double 0 | Desplazamiento de las pestañas verticales |
| DisplayDensity | string Standard | Compact, Standard, Comfortable. También lee los enteros antiguos 0, 1, 2. |
| SideTabInsertionPosition | int 0 | 0 al final, 1 tras la pestaña seleccionada |
| FolderSortMode | int 0 | 0 carpetas siempre primero, 1 orden del Explorador |
| TabDisplayMode | int 0 | 0 arriba, 1 verticales en el lateral |
| ShowHorizontalGridLines, ShowVerticalGridLines | bool false | Líneas de cuadrícula |
| KeepRunningInBackground | bool false | [Reinicio rápido exclusivo de WPF](resident-process.es.md). Rust excluye la clave de sus ajustes y cambios guardados. Conserva true, false o la ausencia de la clave. |
| IsTouchpadHistorySwipeEnabled | bool false | Gestos de deslizamiento |
| BackgroundTabRefreshMode, BackgroundTabRefreshThreshold | int 1, 5 | 0 actualizar siempre, 1 pausar al alcanzar el umbral, 2 pausar siempre. Umbral de 2 a 100. |
| BackgroundImagePath, BackgroundImageOpacity | string? null, double 1 | Ruta y opacidad. Rust conserva opacidades fraccionarias como 0.125. |
| BackgroundImageStretch | string FitToWindow | FitToWindow, Fill, None, HalfSize, Tile |
| BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment | string Center | Ambos ejes admiten Start (arriba o izquierda), Center y End (abajo o derecha). End en ambos coloca la imagen abajo a la derecha. También lee Top/Bottom y Left/Right de versiones anteriores de Rust. |
| LanguageCode | string ja-JP | Código de idioma. Conserva los valores desconocidos hasta que se cambian. |
| ContextMenuType | int 2 | Solo WPF. UseFastExplorerContextMenu lleva JsonIgnore. |
| ContextMenuFavorites | string[] vacío | Identificadores BuiltIn admitidos. Conserva los no admitidos. |
| ShowLegacyContextMenu | bool true | Mostrar el menú clásico |
| DateFormat | int 0 | App 0, System 1, Universal 2 |
| QuickAccessRecentFoldersMaxCount | int 10 | Usa el límite configurado en WPF |
| QuickAccessFolderUsages, QuickAccessRecentFolderPaths | object[], string[] vacío | Historial y rutas antiguas |
| IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled | bool true | Secciones de Inicio |
| IsCommandBarVisible, IsRowSelectionFirstColumnOnly | bool false | Barra de comandos y zona de selección |
| DetailsColumns | object[] vacío | Id:string, Width:double, DisplayIndex:int, IsVisible:bool. Columnas comunes Name, Size, Extension, LastModified, CloudStatus y TagsText. FullPath se usa en la vista de etiquetas y OriginalPath y DeletedDate en la Papelera. La fecha de creación es propia de Rust. |
| IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled | bool true, false | Visibilidad y apertura del panel de navegación |

La configuración normal de ventana no tiene claves específicas para formato de compresión, ocultación de extensiones, archivos ocultos ni registro de inicio de sesión de Windows. No cree claves sin definir. WPF guarda anchos en la base de datos por carpeta y en DetailsColumns. Rust usa primero el ancho de la carpeta, después DetailsColumns.Width del JSON compartido y por último el valor predeterminado de la columna.

Estado solo aparece en OneDrive. Va tras Nombre en configuraciones nuevas, al restablecer columnas, en el formato antiguo de cinco columnas y en ajustes WPF sin posición para CloudStatus. Se respetan el DisplayIndex explícito y el orden guardado en el formato Rust de siete columnas aunque coincidan con el antiguo orden predeterminado. Tienen prioridad los valores explícitos compartidos. El orden fijo de anchos en columns-v1.txt es independiente del visual y no se debe cambiar.

<a name="save"></a>

## Protocolo de guardado

1. Para cada archivo, añada a `Local\FastExplorer.SettingsWrite.` los 64 dígitos hexadecimales en mayúsculas del SHA-256 de la ruta en UTF-8 normalizada como con Path.GetFullPath y ToUpperInvariant de .NET. Incluya la extensión. Expanda los nombres cortos hasta el último directorio superior existente. No resuelva enlaces simbólicos.
2. Espere hasta 2 segundos para adquirir el mutex. Uno abandonado cuenta como adquirido. Vuelva a leer siempre el archivo más reciente según los [resultados de espera de Windows](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject). Libere el mutex en el mismo hilo mediante finally o Drop. Rust usa el hilo de configuración. WPF toma una instantánea y guarda en segundo plano mediante una cola ordenada. Fuera de la aplicación WPF, el servicio guarda de forma síncrona. El cierre espera a que terminen los trabajos pendientes.
3. Aplique solo los cambios al JSON más reciente. Parta del nodo actual para cambios anidados y relacione grupos y columnas por Id. Para el mismo ajuste prevalece el último guardado. En el historial se suma el incremento de AccessCount por Path y se toma el máximo de LastAccessedUtcTicks. Rust incrementa las visitas a carpetas bajo el bloqueo.
4. Escriba y fuerce el volcado de un archivo temporal único en el mismo directorio. WPF usa Move para archivos nuevos y Replace para los existentes. Rust usa rename de Windows. Reintente solo las infracciones de uso compartido o bloqueo tras 10, 30 y 60 ms. No lea un tmp residual como archivo principal.
5. Rust no sobrescribe JSON dañados. WPF vuelve a verificar el daño bajo bloqueo y crea una copia .bak. Si falla, rechaza guardar sobre el original. Investigue los tipos desconocidos, las claves duplicadas y las rutas que no sean Unicode sin repararlos automáticamente.

<a name="favorites"></a>

## Favoritos

`favorites.json` es un array. Id es una cadena GUID, Name y Path son cadenas, NameResourceKey es una cadena opcional e IsPinned es un booleano que por defecto vale true. Se aplican las mismas reglas de mutex con nombre por archivo. Rust solo actualiza o elimina registros de la ruta absoluta afectada. WPF relaciona los cambios por Id y ruta al guardar. Rust no permite editar todos los elementos virtuales del Shell ni todas las claves de localización.
