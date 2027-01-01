# Mediciones de rendimiento

<p align="center">
  <a href="performance.md">日本語</a> &nbsp;·&nbsp;
  <a href="performance.en.md">English</a> &nbsp;·&nbsp;
  <a href="performance.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="performance.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="performance.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="performance.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="performance.hi.md">हिन्दी</a>
</p>

[README](../README.es.md) · [Guía de uso](guide.es.md) · [Historial de cambios](../CHANGELOG.es.md) · [Progreso de la migración desde WPF](feature-matrix.es.md)

[Restaurar pestañas](#restore-tabs) · [Historial de copias](#copy-history) · [100.000 elementos](#100k) · [Versión anterior con Windows Reactor](#reactor) · [Pruebas tras la auditoría](#after-audit)

[Mediciones antes y después de compartir la configuración](#shared-settings)

## 2026-12-31 — Recuperar el orden, los filtros y la posición de la ventana

Colocamos la compilación anterior `21457bc` y la versión Release actual en carpetas distintas con solo el ejecutable. Usamos el mismo PC y las 23 pestañas de la prueba tras un cierre completo, con ajustes propios para cada ejecución. Excluimos una prueba preliminar por versión y condición, alternamos el orden y esperamos el fin de cada proceso, sin borrar la caché del sistema. En las seis pruebas internas el P95 coincide con el máximo.

### Inicio normal y primera composición

Sin instrumentación, medimos desde fuera el tiempo entre la solicitud de inicio y la aparición de la ventana con el tamaño guardado y sin la ocultación de DWM. Las medianas de los primeros 10 pares fueron 757.73 ms antes y 786.90 ms después. Al invertir el orden inicial en otros 12 pares fueron 759.57 ms antes y 731.54 ms después.

| Inicio normal (22 pruebas por versión) | Mediana (ms) | P95 (ms) | Máximo (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Antes | 759.57 | 901.21 | 910.16 | 143.50 | 141.63 |
| Después | 754.22 | 870.57 | 890.29 | 142.81 | 141.65 |

La nueva versión fue más rápida en 13 de 22 pares. La diferencia global de medianas, unos 5 ms, es pequeña frente a la variación entre pruebas y no demuestra una mejora perceptible. El P95 es el valor 21 en orden ascendente. La memoria es la mediana unos 650 ms después de la detección. No se midieron la respuesta a la entrada ni el inicio tras reiniciar el sistema.

En modo normal se aplican posición y tamaño con la ventana oculta y eframe la muestra tras el primer dibujo. Se mantiene el comportamiento en modo maximizado y para ajustes que llegan más tarde. En ambos modos se verificaron los límites y las pestañas activas tras reiniciar.

Hicimos seis inicios instrumentados por condición. Probamos Detalles normal y una vista dividida con `Sample1*` por fecha de modificación descendente a la izquierda y `Sample2*` por tamaño descendente a la derecha. Creamos 1.000 archivos a la izquierda y 100 a la derecha a partir de `Sample1.txt`. La primera composición se consideró completa al cargar todos los elementos y tener filas para dibujar en ambos paneles. El tiempo llega hasta la detección externa de los dos registros de publicación y el fin de la ocultación.

| Condición | Antes, mediana / máximo (ms) | Después, mediana / máximo (ms) | Pruebas con ambas listas en la primera composición |
| --- | ---: | ---: | ---: |
| Nombre ascendente | 559.64 / 751.04 | 536.65 / 726.34 | 6/6 → 6/6 |
| Con filtro, descendente | 572.73 / 648.51 | 537.22 / 576.18 | 0/6 → 6/6 |

Al recuperar filtros y orden descendente pasamos de 0 filas por lado a 34 a la izquierda y 11 a la derecha en el primer dibujo. Otros modos también aplican los ajustes de la pestaña seleccionada antes de la precarga. Se excluyen el orden por etiqueta, las rutas virtuales, las rutas UNC y las pestañas ocultas.

Con nombres en orden ascendente, aplicar posición e idioma pasó de una mediana de 60.64 ms a 2.16 ms. Mostrar la ventana aún lleva tiempo tras el dibujo y el ahorro no se traslada íntegro al inicio. La preparación gráfica pasó de 349.08 a 331.29 ms de mediana sin cambios en su implementación.

### Muchas carpetas con anchos de columna guardados

Solo medimos la combinación en el hilo de la interfaz de 10.000 registros antiguos con los anchos compartidos de otras 10.000 carpetas. Usamos matrices equivalentes a datos ya leídos de SQLite, sin bases de datos de usuarios. Ambos métodos conservan como máximo 10.000 registros.

| Método de combinación | Mediana (ms) | Máximo (ms) |
| --- | ---: | ---: |
| Buscar la entrada más antigua en cada inserción | 242.160 | 246.031 |
| Ordenar una vez por última actualización al superar el límite | 2.663 | 2.826 |

Ejecutamos `cargo test --release --bin FastExplorer columns::tests::measure_width_import -- --exact --ignored --nocapture --test-threads=1` seis veces por método. En todos los casos coincidieron ubicaciones, anchos y orden de actualización. Otra prueba cubre ajustes locales y compartidos que se solapan. Solo se ordena si se supera el límite. Estas cifras no permiten deducir el ahorro en un inicio normal.

<a name="restore-tabs"></a>

## 2026-12-31 — Restaurar pestañas tras salir por completo

Windows 11 x64, AMD Radeon(TM) Graphics, Release, sincronización vertical activada. Tras finalizar cada proceso abrimos otro sin argumentos y con ajustes aislados nuevos. Ventana de 1.814 × 980 en japonés, tema claro, pestañas verticales, fondo, 13 pestañas a la izquierda, 10 a la derecha, 2 grupos y 1 bloqueo. Las carpetas seleccionadas (8.ª izquierda y 4.ª derecha) tenían 1.000 y 100 archivos vacíos respectivamente. Las demás estaban vacías. No se usaron archivos ni fondos personales.

Descartamos una ejecución preliminar por versión y rotamos el orden en nueve pruebas por versión, sin borrar la caché del sistema. Al redondear el rango hacia arriba, el P95 es el máximo. La distribución local v0.3.1 y la versión en desarrollo se alternaron en primer lugar, sin una regresión sistemática desde la publicación.

### Inicio normal sin instrumentación

Con sondeos externos cada 4 ms aproximadamente medimos desde la solicitud de inicio hasta ver la ventana del proceso con su tamaño guardado y sin la ocultación de DWM (`DWMWA_CLOAKED`). Verificamos en cada prueba la transición y, al salir, las pestañas, grupos, división y posiciones activas guardadas. La memoria es la mediana unos 650 ms después de detectar la ventana.

| Compilación Release | Mediana hasta que se ve la ventana (ms) | P95 y máximo (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Compilación local de distribución v0.3.1 | 743.01 | 991.50 | 141.44 | 140.49 |
| Antes, `c3e37d5` | 656.91 | 792.64 | 142.77 | 141.91 |
| Después | 609.69 | 748.80 | 146.79 | 145.69 |

Solo la nueva versión se ejecutó desde el directorio de compilación habitual en esta prueba. La memoria aumentó unos 4 MiB. Repetimos con los ejecutables solos en carpetas independientes, alternando el orden en 10 pruebas por versión tras una preliminar.

| Repetición con la misma distribución de archivos | Mediana hasta que se ve la ventana (ms) | P95 y máximo (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Antes | 739.85 | 943.25 | 149.18 | 141.93 |
| Después | 733.61 | 1,045.59 | 149.03 | 141.67 |

En la repetición, la diferencia de memoria fue inferior a 1 MiB. La nueva versión fue más rápida en 7 de 10 pares, con unos 6 ms entre medianas. La variación impide atribuir la diferencia de memoria a la ubicación o asegurar una mejora perceptible.

### Pruebas independientes con instrumentación

Usamos `FAST_EXPLORER_BENCHMARK=startup` y `FAST_EXPLORER_METRICS`. Este modo omite buscar una ventana residente y notificar tras mostrarla. El cronómetro externo termina al detectar ambos registros `list_published` y el `reveal` principal. Las columnas internas dan medianas. La preparación gráfica va desde main hasta la función de creación de eframe. Los ajustes iniciales incluyen aplicar la configuración, restaurar la posición, preparar fuentes y registrar los detalles gráficos posteriores.

| Compilación Release | Mediana hasta ambas listas y fin de la ocultación (ms) | P95 y máximo (ms) | Preparación gráfica (ms) | Configuración inicial (ms) | Pruebas con ambas listas en la primera composición |
| --- | ---: | ---: | ---: | ---: | ---: |
| Compilación local de distribución v0.3.1 | 592.34 | 789.22 | 367.81 | 85.24 | 0/9 |
| Antes, `c3e37d5` | 653.58 | 971.04 | 402.32 | 95.40 | 0/9 |
| Después | 590.30 | 1,032.90 | 392.40 | 69.08 | 9/9 |

- Antes, la primera composición tenía 1.000 elementos a la izquierda y 0 a la derecha. Precargar la pestaña activa derecha y recoger sus datos antes del primer dibujo dio siempre 1.000 y 100. Son totales, con solo 34 filas dibujadas por panel. Esta revisión excluía pestañas y paneles ocultos, UNC, rutas virtuales, filtros y orden no predeterminado de la precarga.
- Un trabajador existente carga fuentes comunes en paralelo con la preparación gráfica. El nuevo `startup_stages` registra los ms acumulados desde main hasta justo antes de llamar a eframe, entrar en la función de creación, recibir ajustes, aplicar posición e idioma y configurar fuentes. Los dos últimos intervalos tuvieron medianas de 63.99 ms y 0.05 ms, incluida la espera de las fuentes.
- En la prueba más larga la preparación gráfica tardó 757.13 ms. La variación impide garantizar inicios más rápidos. No se midieron la presentación física, la primera respuesta visible a la entrada, el inicio tras reiniciar el sistema ni ubicaciones sincronizadas o de red reales.

## 2026-12-30 — Inicio y pestañas con 10.000 archivos, solo Rust

Versión Release equivalente a Rust `5724f63` (20.626.432 bytes, código de producción `a8c061c`), Windows 11 x64, AMD Radeon(TM) Graphics, tamaño inicial 1.100 × 650. Pasamos la ruta de una carpeta de prueba con 10.000 archivos generados como en `New-BenchmarkData.ps1`, con ajustes nuevos y aislados cada vez. Excluimos un inicio preliminar por condición sin vaciar la caché del sistema. Estas pruebas no permiten comparar con WPF ni con la versión anterior.

### Inicio y primera lista

Con `scripts/Measure-Rust.ps1 -Folder $folder -Repeats 5` se dibujaron 19 de 10.000 filas en las cinco composiciones iniciales. Con cinco pruebas, el rango redondeado hacia arriba del P95 corresponde al máximo.

| Métrica | Mediana | P95 y máximo |
| --- | ---: | ---: |
| Del inicio interno a la preparación gráfica (ms) | 482.41 | 726.28 |
| Del inicio interno a la configuración de fuentes (ms) | 509.62 | 781.98 |
| De la solicitud de inicio al registro de publicación de la lista (ms) | 608.11 | 990.62 |
| Fin de la ocultación de la ventana principal, medición interna (ms) | 687.82 | 1,022.85 |
| Enumeración de archivos (ms) | 30.00 | 43.14 |
| Ordenación (ms) | 4.77 | 6.18 |
| Conjunto de trabajo del proceso principal (MiB) | 135.41 | 136.74 |
| Bytes privados del proceso principal (MiB) | 131.75 | 131.90 |
| Tiempo de CPU acumulado del proceso principal (ms) | 1,093.75 | 1,359.38 |
| Conjunto de trabajo del proceso de iconos (MiB) | 38.89 | 38.97 |
| Bytes privados del proceso de iconos (MiB) | 8.62 | 8.73 |

Muestreamos memoria y CPU un segundo después de detectar tanto la publicación de la lista como una ventana. Los identificadores auxiliares pueden aparecer antes, y la lista se publica antes de retirar la ocultación. Ninguno permite saber cuándo se vio la aplicación o respondió a la primera entrada.

Se superaron los objetivos de 300 ms de inicio en caliente y 100 MB de conjunto de trabajo principal. La enumeración y la ordenación se solapan con la preparación gráfica. Se tardó una mediana de 482 ms en llegar a la función de inicialización. Falta separar los costes iniciales, como crear la ventana y preparar OpenGL.

### Cambio de pestañas en caché y desplazamiento

Ejecutamos `scripts/Measure-Interaction.ps1 -Folder $folder -Repeats 3` con los ajustes predeterminados y después con `-NoVsync`, exclusivo de las pruebas. Cada vez cargamos la misma lista en dos pestañas, esperamos un segundo, cambiamos 24 veces y desplazamos tres filas por fotograma durante 180 fotogramas. Las 72 muestras de cambio y las 540 de desplazamiento por condición dibujaron 19 filas.

| Sincronización vertical | Acción | Mediana de procesamiento de la interfaz (ms) | Mediana hasta el inicio del siguiente fotograma (ms) | P95 del mismo intervalo (ms) | Máximo del mismo intervalo (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| Activada | Cambio de pestaña | 0.57 | 31.56 | 43.39 | 48.35 |
| Activada | Desplazamiento | 0.74 | 32.19 | 41.78 | 49.77 |
| Desactivada | Cambio de pestaña | 0.59 | 2.22 | 20.27 | 31.85 |
| Desactivada | Desplazamiento | 0.73 | 2.60 | 21.35 | 30.41 |

El intervalo predeterminado de desplazamiento superó los 16.7 ms de referencia para 60 FPS. Las medianas de trabajo de interfaz fueron similares, pero el tiempo hasta el fotograma siguiente varió. El P95 superó 16.7 ms incluso sin sincronización. Mantuvimos los valores predeterminados al faltar pruebas de consumo y calidad visual. Se midieron el procesamiento interno y los intervalos, sin latencia de dispositivos ni pantalla.

<a name="copy-history"></a>

## 2026-12-27 — Coste de registrar el historial de copias

Añadimos una prueba a Rust `7469294` en Windows 11 x64, Release, con carpetas temporales locales aisladas. Ambos casos usan la misma copia por lotes del Shell de Windows sin historial de Windows. Registrar el historial añade preparación, cálculo de hashes tras la copia, comprobación de carpetas superiores, traslado al nombre final y limpieza. La diferencia incluye más que los hashes y no permite comparar con WPF ni medir la respuesta de la interfaz.

| Entrada | Condición | Mediana (ms) | P95 y máximo (ms) |
| --- | --- | ---: | ---: |
| 4 KiB × 100 | Solo Shell | 2,617.556 | 3,062.709 |
| 4 KiB × 100 | Con historial | 3,018.008 | 3,246.377 |
| 16 MiB × 1 | Solo Shell | 346.794 | 383.472 |
| 16 MiB × 1 | Con historial | 427.611 | 714.532 |

Tras una prueba preliminar por condición, repetimos seis veces con la misma entrada alternando el orden. Cada destino era nuevo y vacío. Generar datos, contar y comparar todos los bytes quedó fuera de la medición. La mediana promedia los puestos 3 y 4. El P95 por rango superior es el puesto 6, el máximo.

La diferencia de medianas fue de unos 400 ms (15.3%) para 100 archivos y 81 ms (23.3%) para 16 MiB. Solo el Shell tardó más de dos segundos para 100 archivos, de ahí la importancia de agruparlos. Con historial y 16 MiB el máximo rozó los 715 ms. No se aislaron los efectos del antivirus ni de la caché.

Ahora también se agrupan las llamadas al Shell al rehacer copias con las mismas carpetas de origen y destino. La tabla mide la copia inicial.

Al repetir la prueba podía reaparecer una fecha de creación anterior al asignar el nombre final, aun coincidiendo el ID, la fecha de modificación, el tamaño y los atributos. Conforme a la [explicación de Microsoft sobre el túnel del sistema de archivos](https://devblogs.microsoft.com/oldnewthing/20050715-14/?p=34923), volvemos a comprobar identidad y atributos justo después de publicar y registramos la fecha definitiva. Conservamos el hash previo.

```powershell
cargo test --release --bin FastExplorer measure_copy_history -- --ignored --nocapture --test-threads=1
```

<a name="100k"></a>

## 2026-12-27 — Nueva medición con 100.000 elementos tras la migración

Rust `2ff73ad`, Windows 11 x64, Release, AMD Radeon(TM) Graphics, sincronización vertical e iconos del Shell activos. WPF permaneció abierto. Tras compilar y probar ejecutamos `scripts/Measure-Rust.ps1 -Folder $folder -RestoreSession -Repeats 5` con la misma carpeta de 100.000 elementos que en la comparación de precarga. Cada perfil aislado tenía una pestaña en Detalles por nombre ascendente. Tras una prueba preliminar medimos cinco inicios en caliente. El P95 es el quinto valor ordenado, el máximo.

| Punto de medición | Mediana | P95 y máximo |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección del identificador de ventana (ms) | 63.590 | 69.653 |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 500.925 | 556.547 |
| Del inicio de main a la conexión gráfica (ms) | 391.735 | 456.458 |
| Del inicio de main a la configuración de fuentes (ms) | 413.172 | 476.216 |
| Publicación de la lista, medición interna (ms) | 441.662 | 501.865 |
| Enumeración (ms) | 269.252 | 332.449 |
| Ordenación (ms) | 41.053 | 42.033 |
| De la solicitud de inicio a la muestra de memoria y CPU (ms) | 1,505.214 | 1,566.902 |
| Conjunto de trabajo del proceso principal (MiB) | 151.422 | 155.391 |
| Bytes privados del proceso principal (MiB) | 154.988 | 155.293 |
| Tiempo de CPU acumulado del proceso principal (ms) | 1,171.875 | 1,250.000 |
| Conjunto de trabajo del proceso de iconos (MiB) | 35.234 | 35.277 |
| Bytes privados del proceso de iconos (MiB) | 7.992 | 8.031 |
| Tiempo de CPU acumulado del proceso de iconos (ms) | 875.000 | 937.500 |

Los tiempos desde la solicitud hasta el registro de dibujo fueron 556.547, 500.925, 479.946, 509.406 y 491.898 ms en orden de ejecución. El ejecutable ocupaba 15.234.560 bytes. Las cinco primeras composiciones tenían 8 entradas de navegación, 3 unidades y 100.000 elementos, con 24 filas para dibujar. El identificador no demuestra visibilidad. El registro marca la preparación de instrucciones de dibujo y excluye la presentación en pantalla y la respuesta a la entrada.

Se superaron los objetivos de 300 ms y 100 MB de conjunto de trabajo. La enumeración y la ordenación juntas siempre tardaron menos que la conexión gráfica y se ejecutaron en paralelo. Falta separar la preparación gráfica del primer dibujo y desglosar la memoria de las fuentes y del dibujo. Los 473.000 ms anteriores proceden de otra fecha. No se ha aislado el efecto de cada función añadida.

Se desconoce la diferencia con WPF actual en igualdad de condiciones. El [informe de WPF](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/docs/performance-product-20261220-ja.md) mide el inicio con 100 archivos y la navegación posterior con 100.000. Para preservar la configuración de WPF hay que reproducir la compilación aislada de las [instrucciones de WPF](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/scripts/PerfProduct/README.md) e igualar los intervalos de medición.

## Restauración de sesión y primera composición con 100.000 elementos

Medimos `dab9b22` y luego la versión Release con precarga, con el mismo PC Windows 11 x64, carpeta y tamaño de ventana. Sin argumentos, cada perfil aislado restauró una pestaña en Detalles por nombre ascendente. Iconos del Shell y sincronización predeterminada activos, con WPF abierto. Cada versión se midió cinco veces en caliente tras un inicio preliminar. Se indica la mediana y entre paréntesis el P95 y máximo.

| Punto de medición | Antes | Después |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección del identificador de ventana (ms) | 59.340 (70.424) | 63.946 (67.711) |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 870.249 (997.563) | 473.000 (581.093) |
| Del inicio de main a la conexión gráfica (ms) | 341.771 (399.834) | 376.932 (492.078) |
| Enumeración (ms) | 373.013 (467.882) | 272.615 (347.509) |
| Ordenación (ms) | 50.145 (63.424) | 38.921 (50.145) |
| Conjunto de trabajo del proceso principal (MiB) | 154.867 (155.461) | 155.160 (156.645) |
| Bytes privados del proceso principal (MiB) | 155.336 (156.047) | 155.102 (155.285) |
| Conjunto de trabajo del proceso auxiliar de iconos (MiB) | 35.340 (36.105) | 35.133 (35.930) |
| Tiempo de CPU del proceso principal (ms) | 1328.125 (1515.625) | 1109.375 (1406.250) |
| Muestra de memoria y CPU desde la solicitud de inicio (ms) | 1877.546 (2012.149) | 1483.607 (1591.038) |
| Ejecutable (bytes) | 13,626,368 | 13,597,184 |

Con precarga, las cinco primeras composiciones tenían 8 entradas de navegación, 3 unidades, 100.000 elementos y 24 filas para dibujar. Si los resultados se retrasan, la interfaz recoge la misma solicitud sin bloquearse. El primer registro marca la preparación del dibujo. No se midió la presentación en el monitor.

Solapar la enumeración con la creación de la ventana adelantó la lista. También influyeron el orden y la caché del sistema en la enumeración. No se alcanzaron los objetivos de 300 ms y 100 MB del proceso principal. Solo la preparación gráfica superó los 300 ms de mediana. CPU y memoria se midieron un segundo tras publicar cada lista. No se comparó directamente con WPF ni se midió el inicio en frío.

```powershell
pwsh -File scripts/Measure-Rust.ps1 -Folder $Folder -RestoreSession -Repeats 5
```

<a name="sort-100k"></a>

## Invertir el orden de Nombre de ascendente a descendente

En Windows 11 x64, Release, enumeramos una vez los mismos 100.000 archivos reales de las pruebas siguientes e invertimos el orden por nombre en memoria. Alternamos el orden de ejecución durante 15 pruebas tras una preliminar. Todos los índices coincidieron siempre.

| Método | Mediana | p95 | Máximo |
| --- | ---: | ---: | ---: |
| Volver a comparar todas las entradas en orden natural | 41.1011 ms | 52.4644 ms | 52.4644 ms |
| Invertir por separado los índices de carpetas y archivos | 0.5998 ms | 0.8736 ms | 0.8736 ms |

Adoptamos la inversión por intervalos cuando solo cambia el sentido de la misma columna. El P95 es el puesto 15 de 15. Se mide hasta crear la matriz de orden, sin esperas en segundo plano, agregación, filtrado ni dibujo. No se mide la ordenación inicial ni se compara con WPF.

```powershell
cargo run --release --bin enumerate -- $Folder 15 --reverse
```

## Tras añadir la barra de título personalizada y los temas (b7cdc5b)

Windows 11 x64, Release, sincronización predeterminada, iconos del Shell activos y WPF abierto. Cada script usó la carpeta de 100.000 elementos descrita más abajo y ajustes aislados para un inicio de preparación y cinco pruebas. El ejecutable ocupaba 10.484.736 bytes.

| Punto de medición | Mediana | P95 = máximo |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección de MainWindowHandle (ms) | 79.584 | 86.475 |
| Del inicio de main a la conexión gráfica (ms) | 455.738 | 536.632 |
| Del inicio de main al fin de la configuración de fuentes (ms) | 477.349 | 561.606 |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 561.413 | 646.510 |
| Enumeración al iniciar (ms) | 297.755 | 392.247 |
| Ordenación al iniciar (ms) | 44.229 | 52.127 |
| Muestra de memoria desde la solicitud de inicio (ms) | 1,573.436 | 1,660.969 |
| Conjunto de trabajo del proceso principal (MiB) | 153.840 | 154.105 |
| Bytes privados del proceso principal (MiB) | 155.191 | 155.477 |
| Tiempo de CPU acumulado del proceso principal (ms) | 1,171.875 | 1,468.750 |
| Conjunto de trabajo del proceso auxiliar de iconos (MiB) | 34.898 | 35.750 |
| Bytes privados del proceso auxiliar de iconos (MiB) | 7.996 | 8.543 |
| Tiempo de CPU acumulado del proceso auxiliar de iconos (ms) | 796.875 | 906.250 |

| Acción | Muestras | Procesamiento de la lista en ms (mediana / P95 / máximo) | Hasta el siguiente ciclo en ms (mediana / P95 / máximo) |
| --- | ---: | ---: | ---: |
| Cambio a una pestaña en caché | 120 | 0.699 / 0.973 / 1.481 | 28.322 / 43.830 / 52.566 |
| Desplazamiento | 900 | 0.818 / 1.206 / 1.974 | 29.180 / 44.716 / 53.376 |

Con la barra personalizada, el dibujo inicial y las 1.020 acciones dibujaron 24 filas cada uno. Solo la conexión gráfica superó los 300 ms. La memoria residente principal y los intervalos de desplazamiento también excedieron los objetivos. Enumerar y ordenar se solapa con la preparación gráfica, por lo que no se suman los tiempos. El identificador puede preceder a la visibilidad. No se midieron presentación, latencia de entrada real, inicios en frío ni inicios equivalentes de WPF actual.

## Tras añadir sugerencias de Abrir con (ab5ed4d)

Windows 11 x64, Release, sincronización predeterminada e iconos del Shell activos. Con WPF abierto ejecutamos `Measure-Rust.ps1` y `Measure-Interaction.ps1` en la carpeta real de 8557e72 descrita abajo. Cada condición usó un perfil aislado, un inicio preliminar y cinco mediciones. El ejecutable ocupaba 10.188.800 bytes. La atenuación de elementos cortados se añadió después.

| Medición (mediana / P95 = máximo) | 1.000 elementos | 100.000 elementos |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección de MainWindowHandle (ms) | 70.992 / 79.275 | 79.039 / 93.040 |
| Del inicio de main a la conexión gráfica (ms) | 497.002 / 597.359 | 516.787 / 718.981 |
| Del inicio de main al fin de la configuración de fuentes (ms) | 537.909 / 627.447 | 543.745 / 751.250 |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 643.992 / 722.978 | 646.393 / 849.930 |
| Enumeración al iniciar (ms) | 3.915 / 4.352 | 318.001 / 436.502 |
| Ordenación al iniciar (ms) | 1.121 / 1.676 | 53.594 / 81.123 |
| Muestra de memoria desde la solicitud de inicio (ms) | 1,657.386 / 1,733.798 | 1,648.198 / 1,858.464 |
| Conjunto de trabajo del proceso principal (MiB) | 132.508 / 133.863 | 155.629 / 156.703 |
| Bytes privados del proceso principal (MiB) | 131.020 / 131.223 | 157.039 / 157.305 |
| Tiempo de CPU acumulado del proceso principal (ms) | 1,062.500 / 1,078.125 | 1,421.875 / 1,656.250 |
| Conjunto de trabajo del proceso auxiliar de iconos (MiB) | 35.477 / 35.594 | 35.484 / 35.602 |
| Bytes privados del proceso auxiliar de iconos (MiB) | 8.543 / 8.672 | 8.527 / 8.605 |
| Tiempo de CPU acumulado del proceso auxiliar de iconos (ms) | 656.250 / 734.375 | 609.375 / 734.375 |

| Acción con 100.000 elementos | Muestras | Procesamiento de la lista en ms (mediana / P95 / máximo) | Hasta el siguiente ciclo en ms (mediana / P95 / máximo) |
| --- | ---: | ---: | ---: |
| Cambio a una pestaña en caché | 120 | 0.773 / 1.061 / 1.939 | 32.325 / 38.157 / 45.522 |
| Desplazamiento | 900 | 0.908 / 1.281 / 15.360 | 30.540 / 40.551 / 49.991 |

El primer dibujo y todas las acciones dibujaron 26 filas. La mediana de los intervalos de desplazamiento superó 16.7 ms. La conexión gráfica superó 300 ms y el conjunto de trabajo principal 100 MB incluso con 1.000 archivos. La detección del registro de la lista y la conexión gráfica tardaron más que en 8557e72. Al medirse en fechas diferentes no puede atribuirse a funciones concretas. No se midieron la presentación, la respuesta real a la entrada, el inicio en frío ni WPF actual en condiciones equivalentes.

## Pestañas en caché y desplazamiento (8557e72 con instrumentación)

Windows 11 x64, Release, OpenGL en AMD Radeon(TM) Graphics. Abrimos la misma carpeta de 100.000 archivos en dos pestañas, esperamos un segundo tras cargar ambas listas, ejecutamos 24 veces la acción de Ctrl+Tab y desplazamos 180 veces, tres filas por fotograma. Probamos primero la sincronización normal y luego la desactivamos para el diagnóstico. Una ejecución preliminar y cinco mediciones por condición, con ajustes separados por proceso y WPF abierto.

| Acción | Sincronización | Muestras | Procesamiento de la lista en ms (mediana / P95 / máximo) | Hasta el siguiente ciclo en ms (mediana / P95 / máximo) |
| --- | --- | ---: | ---: | ---: |
| Cambio de pestaña | Sí | 120 | 0.731 / 1.033 / 1.344 | 32.814 / 37.261 / 45.021 |
| Desplazamiento | Sí | 900 | 0.843 / 1.238 / 2.179 | 32.111 / 40.167 / 49.897 |
| Cambio de pestaña | No | 120 | 0.723 / 1.051 / 1.225 | 2.685 / 20.063 / 32.694 |
| Desplazamiento | No | 900 | 0.821 / 1.227 / 1.774 | 2.852 / 21.440 / 32.295 |

Se dibujaron 26 filas en todas las muestras. El procesamiento va desde justo antes de aplicar la acción hasta terminar el trabajo del panel, incluidas las solicitudes de lista e iconos. El intervalo entre inicios llega al mismo punto del siguiente fotograma e incluye motor gráfico, bucle de eventos, esperas y resultados de los trabajadores. No se midieron pulsaciones físicas, inercia de rueda ni presentación en pantalla.

Con los ajustes habituales, la mediana superó los 16.7 ms de referencia para 60 FPS. La sincronización influye mucho en las esperas y limita la mejora posible al optimizar solo la lista. Incluso sin ella, el P95 superó 16.7 ms y faltan pruebas de calidad visual y consumo. Mantuvimos la sincronización normal. Verificar 50 ms desde la entrada hasta mostrar la pestaña o 60 FPS requiere registros de presentación.

Para reproducirlo con PowerShell 7, asigna a `$folder` la carpeta generada de 100.000 archivos. Todas las muestras de fotogramas quedan en `measurements/interaction-*/samples.csv`.

```powershell
cargo build --release
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5 -NoVsync
```

## Tras migrar los modos de vista y la agrupación (8557e72)

Windows 11 x64, Release, un panel en Detalles, 1160 × 760 puntos, iconos del Shell activos y WPF abierto. Mismas carpetas y scripts que en las pruebas de inicio siguientes, con perfiles predeterminados aislados. Una prueba preliminar y cinco mediciones por condición. Mediana / P95 (máximo). El ejecutable ocupaba 9.895.424 bytes.

| Punto de medición | 1.000 elementos | 100.000 elementos |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección de MainWindowHandle (ms) | 70.946 / 78.273 | 74.458 / 77.865 |
| Del inicio de main a la conexión gráfica (ms) | 438.908 / 495.350 | 456.620 / 468.493 |
| Del inicio de main al fin de la configuración de fuentes (ms) | 463.990 / 520.036 | 476.115 / 490.009 |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 546.107 / 603.676 | 554.868 / 575.595 |
| Filas dibujadas inicialmente (todas las pruebas) | 26 | 26 |
| Enumeración al iniciar (ms) | 4.127 / 5.078 | 278.463 / 302.453 |
| Ordenación al iniciar (ms) | 1.439 / 1.849 | 43.718 / 48.954 |
| Muestra de memoria desde la solicitud de inicio (ms) | 1,547.704 / 1,609.934 | 1,574.838 / 1,592.838 |
| Conjunto de trabajo del proceso principal (MiB) | 132.652 / 134.094 | 155.305 / 155.848 |
| Bytes privados del proceso principal (MiB) | 130.980 / 131.145 | 156.914 / 157.320 |
| Tiempo de CPU acumulado del proceso principal (ms) | 968.750 / 1,093.750 | 1,328.125 / 1,375.000 |
| Conjunto de trabajo del proceso auxiliar de iconos (MiB) | 35.422 / 35.477 | 35.367 / 35.430 |
| Bytes privados del proceso auxiliar de iconos (MiB) | 8.477 / 8.523 | 8.488 / 8.492 |
| Tiempo de CPU acumulado del proceso auxiliar de iconos (ms) | 593.750 / 640.625 | 562.500 / 562.500 |

Incluso con 100.000 elementos se dibujaron 26 filas inicialmente. Aparte probamos iconos medianos, la tecla Fin para llegar al elemento 100.000, las cuatro flechas y el cambio a Mosaicos. Al agrupar por tipo pudimos seleccionar solo los 33.334 LOG. Tras contraer ese grupo, Ctrl+A seleccionó 66.666 elementos.

La enumeración y la ordenación se solapan con la preparación gráfica y los tiempos no se suman. Incluso con 1.000 archivos, la conexión gráfica superó 300 ms y la memoria residente principal 100 MB. Detectar el identificador y registrar el dibujo son hitos distintos. Ninguno garantiza una pantalla completa ni respuesta a la entrada. No hubo pruebas equivalentes de WPF.

## Pruebas anteriores de egui con archivos reales tras migrar selección, etiquetas y supervisión de carpetas

Windows x64, Release, egui/eframe 0.38.1. Cada inicio usó una carpeta indicada, ajustes predeterminados aislados, 1160 × 760 puntos, un panel e iconos del Shell. La ventana de WPF abierta siguió así sin nuevos inicios ni cambios de configuración. No se pueden clasificar ambas aplicaciones con estas pruebas.

### Enumeración por separado

En la misma carpeta local rotamos cuatro métodos durante nueve pruebas cada uno tras una preliminar por método. Las tablas muestran ms, mediana / P95 (máximo). El P95 usa el puesto `ceil(0.95 × pruebas)` en orden ascendente, aquí el máximo. Descartamos un primer intento incompleto porque la limpieza temporal ya eliminaba archivos. Ahora un recuento incorrecto genera un error.

| Método | Enumerar 1.000 elementos | Enumerar 100.000 elementos | Ordenar 100.000 elementos por nombre |
| --- | ---: | ---: | ---: |
| read_dir | 4.295 / 4.832 | 253.267 / 376.242 | 38.135 / 49.691 |
| FindFirstFileW | 5.391 / 7.775 | 383.464 / 512.060 | 39.062 / 58.281 |
| FindFirstFileExW Basic | 4.242 / 5.159 | 244.088 / 310.077 | 42.125 / 61.148 |
| Basic + Large Fetch | 4.265 / 5.556 | 253.779 / 414.831 | 38.728 / 60.371 |

Elegimos Basic por la mediana y el máximo al enumerar 100.000 elementos. Falta probar otras unidades y redes.

### Inicio en caliente

Aparte, abrimos una carpeta con 100.000 archivos reales y pulsamos Fin hasta `file0100000.log`. Con Ctrl+T y Ctrl+Tab volvimos a la pestaña inicial conservando posición y selección.

Una prueba preliminar y cinco por tamaño. El ejecutable principal ocupaba 9.222.656 bytes. Mediana / P95 (máximo).

| Punto de medición | 1.000 elementos | 100.000 elementos |
| --- | ---: | ---: |
| De la solicitud de inicio a la detección de MainWindowHandle (ms) | 66.991 / 86.873 | 66.822 / 87.585 |
| Del inicio de main a la conexión gráfica en la función de creación de eframe (ms) | 450.637 / 460.222 | 478.210 / 493.764 |
| Del inicio de main al fin de la configuración de fuentes (ms) | 471.927 / 483.645 | 497.943 / 520.558 |
| De la solicitud de inicio al registro de dibujo de la lista (ms) | 551.266 / 588.021 | 587.347 / 611.146 |
| Filas dibujadas inicialmente (todas las pruebas) | 26 | 26 |
| Enumeración al iniciar (ms) | 4.093 / 7.129 | 287.668 / 320.235 |
| Ordenación al iniciar (ms) | 1.161 / 2.005 | 43.084 / 50.703 |
| Muestra de memoria desde la solicitud de inicio (ms) | 1,558.337 / 1,591.175 | 1,602.730 / 1,614.451 |
| Conjunto de trabajo del proceso principal (MiB) | 133.031 / 134.055 | 154.793 / 155.785 |
| Bytes privados del proceso principal (MiB) | 131.016 / 131.031 | 156.977 / 157.051 |
| Tiempo de CPU acumulado del proceso principal (ms) | 1,046.875 / 1,156.250 | 1,359.375 / 1,484.375 |
| Conjunto de trabajo del proceso auxiliar de iconos (MiB) | 35.414 / 35.598 | 35.332 / 35.422 |
| Bytes privados del proceso auxiliar de iconos (MiB) | 8.551 / 8.848 | 8.508 / 8.590 |
| Tiempo de CPU acumulado del proceso auxiliar de iconos (ms) | 593.750 / 671.875 | 578.125 / 671.875 |

- El tiempo empieza justo antes de Process.Start en PowerShell. Comprobamos identificadores y registros con pausas de 2 ms. El trabajo de la GPU y otros pasos añaden tiempo hasta ver la pantalla o la respuesta al teclado. El identificador no garantiza la presentación completa.
- Muestreamos los procesos principal e hijo un segundo después de detectar el registro de lista. El tiempo de CPU es acumulativo por proceso. Los conjuntos de trabajo comparten páginas y no se suman directamente. El acceso compartido permitió seguir escribiendo durante la lectura. Detuvimos y repetimos las pruebas con registros incompletos antes de agregarlas.
- Antes de adelantar la inicialización, desde la solicitud hasta el registro se midieron 585.960 / 710.056 ms con 1.000 y 768.764 / 805.677 ms con 100.000. Mismo PC, carpetas y tamaño, cinco pruebas cada uno. También cambiaron la enumeración, las fechas y la captura de registros, sin poder separar sus efectos.
- Incluso enumerando y leyendo ajustes en paralelo con la creación de la ventana, la conexión gráfica superó 300 ms y la memoria residente 100 MB. Queda investigar gráficos, esperas del controlador y memoria de fuentes. No se midieron inicios en frío, fotogramas, cambios de pestaña, latencia real ni WPF en igualdad de condiciones.

### Reproducción (PowerShell 7)

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1 -Count 1000,100000
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data -Repeats 9
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '1000') -Repeats 5
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '100000') -Repeats 5
```

La ventana de prueba se cierra dos segundos tras dibujar la lista. Los perfiles, registros y CSV sin procesar están en `measurements`. `startup` da los ms desde main hasta la conexión gráfica y preparación de fuentes. `icon_worker` identifica el PID hijo. El tiempo interno de `list_published` también empieza ahora antes de inicializar la ventana.

### Parpadeo al iniciar y primera visualización

Antes, [SetWindowPlacement](https://learn.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-setwindowplacement) restauraba la posición y maximización durante el dibujo. Con los ajustes de prueba el área inicial seguía en 1160 × 760 aun al pasar la ventana a 909 × 601 o maximizarla a 3840 × 2112. El primer fotograma a veces usaba colores claros en modo oscuro.

Primero se aplican los ajustes disponibles. [DWMWA_CLOAK](https://learn.microsoft.com/ja-jp/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) aplaza la aparición en el escritorio hasta enviar el primer dibujo. Se comparan los tamaños tras convertir según los PPP. Si se retrasan los ajustes, la espera termina unos 150 ms tras preparar la primera vista. No se espera a que terminen la enumeración ni los iconos.

- `WindowMs` sigue midiendo desde la solicitud hasta detectar el identificador. Aquí también detectó la ventana auxiliar de eventos de 16 × 16 creada antes (`Winit Thread Event Target`).
- `RevealInternalMs` mide desde el mismo inicio interno que `list_published` hasta retirar la ocultación con éxito, registrado como `reveal`. Queda en blanco si no se pudo ocultar la ventana. Se desconoce el instante de presentación física.
- En esa revisión, `cargo test --release --test resident -- --ignored --test-threads=1` comprobaba el inicio normal y maximizado y la recuperación desde la bandeja con ajustes temporales aislados.

Tras corregirlo, ambos modos dibujaron al tamaño restaurado y el oscuro usó sus colores desde el inicio. Para validar las métricas Release pasamos una carpeta aislada con un archivo e hicimos tres pruebas tras una preliminar. `RevealInternalMs` fue 715.370, 522.001 y 544.032 ms (mediana 544.032 ms, P95 y máximo 715.370 ms). No se comparó la velocidad antes y después de esta corrección.

## Durante la migración a egui (egui 0.38.1, eframe 0.38.1)

Windows 11 x64, Release, ejecutable de 7.733.760 bytes. Sin dependencia de Windows App Runtime.

| Prueba | Resultado |
| --- | --- |
| Carpeta real de Windows, inicialmente 151 elementos | 26 filas en el primer dibujo. Se comprobó el salto al final, el cambio de nombre en línea y la recuperación de la posición al volver a la pestaña. |
| 100.000 en memoria, 1160 × 760 puntos | `0..26` al principio y `99974..100000` al final. Al volver a la pestaña se vieron las mismas 26 últimas filas. El límite superior se excluye. |

Un registro de carpeta real de la compilación final dio 0.727 ms de enumeración, 0.335 ms de ordenación y 33.866 ms desde la medición dentro de `Explorer::create` hasta dibujar la lista. Excluye el inicio hasta inicializar eframe y el envío a la GPU hasta la pantalla. No mide el inicio ni cuándo se puede interactuar.

### Cómo reproducirlo

```powershell
cargo test --release --bin FastExplorer egui_virtualizes -- --nocapture
```

La prueba usa la lógica de dibujo de la aplicación para verificar los intervalos de `show_rows` y ampliar o reducir la selección con Mayús. No enumera 100.000 elementos en disco ni dibuja con la GPU. Los límites de autorización de aquel entorno impidieron generar tantos archivos reales.

Para una carpeta real, asigna una ruta CSV escribible a `FAST_EXPLORER_METRICS` antes del inicio. Las columnas de `list_published` son evento, ID de pestaña, revisión del orden, total, tiempos interno, de enumeración y ordenación en ms, filas dibujadas acumuladas, primera fila y límite final exclusivo.

En esa etapa no se midieron inicio en frío o caliente, memoria, CPU, fotogramas, cambios de pestaña ni WPF equivalente. El antiguo `Test-ExplorerUi.ps1` depende de identificadores de WinUI. Queda comprobar si `Measure-Startup.ps1` con `-ReadyName` detecta la misma fila en las versiones actuales.

---

<a name="reactor"></a>

## Resultados históricos de Windows Reactor

Estas mediciones e instrucciones de interfaz son anteriores al cambio de entorno gráfico. No permiten comparar con la versión actual. Siguen siendo útiles los scripts de generación de datos y enumeración independiente.

### Entorno de prueba

- AMD Ryzen 7 5700U, 16 procesadores lógicos
- Windows 11 26H1, compilación 28000.3620, x64
- Rust 1.100.1, `x86_64-pc-windows-msvc`, compilación Release
- Windows Reactor 0.100.0 con el entorno Windows App Runtime 2.x instalado
- Archivos con nombres y tamaños fijos generados en una carpeta temporal local de prueba

### Resultados de enumeración

2026-11-29. Rotamos cuatro métodos por carpeta, excluimos el primer ciclo y medimos nueve veces por método y tamaño. Tiempos en ms, **mediana / P95 (aquí el máximo)**. La enumeración incluye cargar nombres, atributos, tamaños y fechas de modificación en el modelo. La ordenación genera el orden de visualización a partir de ese modelo.

| Cantidad | `read_dir` | `FindFirstFileW` | `FindFirstFileExW Basic` | `Basic + Large Fetch` | Ordenar con el método elegido |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.541 / 0.636 | 3.632 / 4.129 | 0.506 / 0.777 | 0.550 / 0.797 | 0.036 / 0.038 |
| 1,000 | 2.821 / 3.273 | 3.615 / 4.696 | 2.674 / 4.237 | 2.655 / 3.196 | 0.316 / 0.377 |
| 10,000 | 27.484 / 29.653 | 34.996 / 42.506 | 26.336 / 32.967 | 25.035 / 28.545 | 3.263 / 3.659 |
| 100,000 | 249.273 / 265.826 | 342.841 / 368.661 | 231.075 / 283.083 | 252.191 / 265.523 | 32.195 / 38.496 |

El prototipo usó `FindFirstFileExW` con `FindExInfoBasic` y `FIND_FIRST_EX_LARGE_FETCH`. Con 10.000 obtuvo la menor mediana y el menor P95. Con 100.000, Basic sin el indicador tuvo la mejor mediana. El P95 de Large Fetch fue unos 18 ms menor y se diferenció en unos 0.3 ms de `read_dir`. Faltan pruebas en otros discos y recursos compartidos.

### Medición de la interfaz y del inicio

`Measure-Startup.ps1` usa la misma carpeta y alterna las aplicaciones tras el calentamiento. El tiempo comienza justo antes del inicio. Se consultan el conjunto de trabajo y los bytes privados al detectar la ventana principal. La primera fila en el árbol visible de UI Automation indica la aparición de la lista. Si no se detecta queda en blanco. Se divide el tiempo de CPU del proceso principal por la duración y los procesadores lógicos. Se incluyen el sondeo de UI Automation y el trabajo del proveedor.

`Test-ExplorerUi.ps1` cuenta las filas materializadas, desplaza mediante UI Automation de Windows y comprueba la posición al cambiar de pestaña y volver. El tiempo termina al observar el nuevo estado. Para medir fotogramas hace falta otra traza del dibujo.

### Comparación en caliente con la versión WPF de esa época

2026-11-29. Siete pruebas por versión en el mismo PC y carpeta de 1.000 archivos. Copiamos la versión Release de WPF del 2026-11-26 desde `win-x64/msixpublish` de su repositorio. Ambas se ejecutaron en la misma sesión aislada y excluimos el primer inicio de cada una. Ambas mostraban iconos por defecto. WPF también obtenía superposiciones del Shell por archivo visible y Rust usaba iconos por extensión. Se comparan aplicaciones completas sin aislar el coste de la interfaz.

| Métrica | Rust, mediana / máximo | WPF, mediana / máximo |
| --- | ---: | ---: |
| Primera ventana | 474.6 / 698.3 ms | 1,554.6 / 2,155.6 ms |
| Detección en pantalla de la primera fila de archivo | 1,170.4 / 1,639.2 ms | 3,668.2 / 5,783.3 ms |
| Conjunto de trabajo al aparecer la ventana | 71.0 / 71.3 MiB | 201.8 / 202.4 MiB |
| Bytes privados al aparecer la ventana | 28.1 / 29.1 MiB | 149.3 / 149.9 MiB |
| Tiempo de CPU de la aplicación durante la medición | 1,671.9 / 1,937.5 ms | 6,687.5 / 9,437.5 ms |
| CPU de la aplicación respecto al total del equipo | 3.47 / 4.03% | 11.29 / 11.64% |
| Ejecutable | 3,507,200 B | 306,176 B |
| Total de la distribución sin PDB | 3,507,200 B | 284,649,737 B |

Con siete pruebas el P95 por rango superior es el máximo. El muestreo de CPU cubrió al menos tres segundos tras el inicio y se prolongó hasta detectar la primera fila si UIA tardaba más. El tamaño de Rust excluye Windows App Runtime, instalado aparte. WPF incluye su entorno de ejecución.

En estas condiciones, Rust tardó un 69% menos de mediana hasta la primera ventana y su conjunto de trabajo fue un 65% menor. El inicio en caliente superó el objetivo de 300 ms en unos 175 ms. En los ocho registros de Rust, incluido el preliminar, enumerar y ordenar 1.000 elementos llevó unos 4 ms en total. La mediana desde crear Component hasta pasar el modelo de lista a la interfaz fue de unos 392 ms. No se separaron la creación de la ventana, los controles iniciales y la primera composición.

Repetimos el procedimiento cinco veces por aplicación iniciando en una carpeta de 100.000 elementos.

| Métrica | Rust, mediana / máximo | WPF, mediana / máximo |
| --- | ---: | ---: |
| Primera ventana | 586.8 / 697.0 ms | 2,164.6 / 3,063.8 ms |
| Detección en pantalla de la primera fila de archivo | 1,714.8 / 2,247.1 ms | 5,344.6 / 7,341.9 ms |
| Conjunto de trabajo al aparecer la ventana | 71.2 / 71.8 MiB | 265.1 / 269.0 MiB |
| Bytes privados al aparecer la ventana | 28.1 / 28.5 MiB | 215.1 / 216.8 MiB |
| Tiempo de CPU de la aplicación durante la medición | 2,750.0 / 3,156.3 ms | 11,296.9 / 14,531.3 ms |
| CPU de la aplicación respecto al total del equipo | 5.70 / 6.56% | 13.26 / 13.66% |

No se midieron el inicio en frío, la interfaz con un millón de elementos ni la instalación del entorno en otro PC limpio. No se pudo iniciar la captura `XAMLActivity` de WPR para WinUI por acceso denegado de Windows `0x80070005`. Siguen sin verificar los tiempos de fotograma y el objetivo de 60 FPS.

### Interfaz de Rust con 100.000 elementos

Tras el calentamiento iniciamos la versión Release cinco veces, comprobamos la lista virtualizada, hicimos un desplazamiento amplio, abrimos otra pestaña y volvimos.

| Métrica | Resultado observado |
| --- | ---: |
| Filas materializadas que detectó UI Automation al inicio | 28–32 filas |
| Filas materializadas tras un desplazamiento amplio | 57 filas |
| De la entrada al desplazamiento observado, mediana / máximo | 697.8 / 712.0 ms |
| De la vuelta a la pestaña en caché a la detección de la posición, mediana / máximo | 220.5 / 243.1 ms |
| Posición antes del cambio / al volver, las 5 pruebas | 87.999% / 88.000% |

Los tiempos incluyen las acciones de UI Automation, el sondeo y la regeneración de las filas visibles. El cambio de pestaña superó el objetivo de 50 ms con esta métrica. La duración de un gran desplazamiento no indica el tiempo por fotograma.

### Reproducción

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data
& .\scripts\Test-ExplorerUi.ps1 -Folder (Join-Path $data '100000')
& .\scripts\Measure-Startup.ps1 `
    -RustExe .\target\release\FastExplorer.exe `
    -WpfExe 'C:\比較用\WPF\FastExplorer.exe' `
    -Folder (Join-Path $data '1000') -ReadyName 'file0000001.log' -Repeats 9
```

Usa `New-BenchmarkData.ps1 -Count 1000000` para un millón de elementos. Cada ejecución crea un directorio independiente. Copia la distribución Release de WPF y usa un perfil específico o una sesión aislada. Antes de medir en caliente, registra ajustes de iconos, tamaño de ventana, PPP, entorno de ejecución y carga de fondo de ambas aplicaciones.

Para probar el teclado, ejecuta `Test-ExplorerUi.ps1 -Folder (Join-Path $data '1000') -Keyboard`. Antes de enviar teclas comprueba el foco de la ventana del prototipo.

Para pruebas en frío, reinicia en las mismas condiciones, espera el mismo tiempo tras iniciar sesión y usa `-Cache Cold -Repeats 1 -First Rust` o `-First WPF`. Alterna la primera aplicación en cada reinicio. Calcula la mediana y el P95 con varios CSV en frío.

Para atribuir los tiempos de fotograma y CPU, registra eventos ETW de GPU, DWM y CPU con [Windows Performance Recorder](https://learn.microsoft.com/windows-hardware/test/wpt/windows-performance-recorder). Compara el mismo intervalo de desplazamiento en la cronología de Windows Performance Analyzer.

---

<a name="after-audit"></a>

## Impacto de los cambios tras la auditoría (2026-12-31)

Solo Rust. Conservamos el ejecutable Release que había al empezar en main c20f0c5, sin verificar su identidad mediante recompilación, y lo comparamos con el nuevo Release x64. Usamos los mismos 10.000 elementos locales, sincronización activa y perfiles independientes, sin datos personales. Pueden influir el orden y otros procesos. No se deducen resultados de inicio en frío tras reiniciar, OneDrive real, red o comparación con WPF.

[Measure-Rust](../scripts/Measure-Rust.ps1) se ejecutó tres veces por caso tras excluir la primera. El inicio normal recibió la carpeta como argumento y la restauración la misma ruta en session-v1.txt. PublishedMs indica la publicación de la lista y RevealInternalMs el fin de la ocultación de la ventana principal. Ninguno mide externamente cuándo se puede interactuar. Memoria y CPU acumulada al inicio corresponden al proceso principal al tomar la muestra. [Measure-Interaction](../scripts/Measure-Interaction.ps1) se ejecutó dos veces tras una preliminar, con 48 fotogramas de cambio, 360 de desplazamiento y 19 filas visibles. RenderMs mide el dibujo e IntervalMs el intervalo entre fotogramas. Mediana / P95 / máximo, tiempos en ms.

|Métrica|Inicio|Esta revisión|
|---|---:|---:|
| startup ContextMs | 376.92 / 604.55 / 604.55 | 361.507 / 376.679 / 376.679 |
| startup RevealInternalMs | 550.875 / 815.959 / 815.959 | 558.703 / 571.228 / 571.228 |
| startup PublishedMs | 497.816 / 758.704 / 758.704 | 462.667 / 478.511 / 478.511 |
| startup EnumMs | 36.864 / 39.991 / 39.991 | 35.703 / 38.988 / 38.988 |
| startup SortMs | 59.459 / 88.889 / 88.889 | 61.548 / 64.139 / 64.139 |
| startup WorkingSetMiB | 127.527 / 129.082 / 129.082 | 129.629 / 130.184 / 130.184 |
| startup PrivateMiB | 128.566 / 128.734 / 128.734 | 128.77 / 128.777 / 128.777 |
| startup CpuMs | 937.5 / 1000 / 1000 | 1015.625 / 1078.125 / 1078.125 |
| startup ExeBytes | 21719040 / 21719040 / 21719040 | 22022656 / 22022656 / 22022656 |
| restore RevealInternalMs | 512.822 / 579.218 / 579.218 | 542.396 / 579.827 / 579.827 |
| restore PublishedMs | 454.46 / 458.11 / 458.11 | 485.256 / 496.151 / 496.151 |
| restore WorkingSetMiB | 127.422 / 130.238 / 130.238 | 127.777 / 128.891 / 128.891 |
| restore PrivateMiB | 128.379 / 129.504 / 129.504 | 128.305 / 128.34 / 128.34 |
| tab RenderMs | 1.092 / 1.473 / 1.605 | 1.063 / 1.288 / 1.358 |
| tab IntervalMs | 16.41 / 18.764 / 20.052 | 16.587 / 19.418 / 19.507 |
| scroll RenderMs | 0.994 / 1.415 / 1.644 | 1.094 / 1.457 / 1.987 |
| scroll IntervalMs | 16.661 / 17.716 / 20.834 | 16.669 / 17.396 / 22.664 |

### Coste de la columna Etiquetas y la accesibilidad

El cambio mostraba Etiquetas de forma predeterminada. Antes de optimizar, la mediana preliminar de dibujo al desplazar pasó de 0.994 a 1.275 ms y el intervalo de 16.661 a 16.659 ms. Al coincidir con otra prueba se registraron 1.342 ms de mediana y 10.671 ms de máximo de dibujo. Repetimos por separado invirtiendo el orden, omitimos convertir rutas sin etiquetas, evitamos una matriz intermedia al unir nombres y reutilizamos traducciones en descripciones de columnas y ayuda de UIA.

[Test-DesktopAutomation](port-audit/scripts/Test-DesktopAutomation.ps1) con -Observe abrió una carpeta con 1.000 elementos en la vista Detalles y recorrió la primera lista. TreeMs incluye llamadas UIA desde PowerShell, obtención de ID por elemento y extracción de filas. El uso de CPU en reposo se calcula dividiendo el tiempo de CPU del proceso principal entre el tiempo transcurrido durante una muestra de dos segundos (un núcleo lógico = 100%). El cliente UIA se conectó justo al inicio y podía quedar trabajo en segundo plano. Una sola prueba por condición no permite generalizar los porcentajes.

| Condición | TreeMs inicial | TreeMs antes de optimizar | CPU inicial | CPU antes de optimizar |
|---|---:|---:|---:|---:|
| Tema claro, un panel, predeterminado | 84.2 | 91.8 | 1.55% | 1.55% |
| Tema oscuro, dos paneles, predeterminado | 94.3 | 205.2 | 3.11% | 6.94% |
| Tema oscuro, dos paneles, Etiquetas ocultas explícitamente | 94.6 | 88.6 | 3.87% | 0.78% |
| Tema oscuro, dos paneles, Etiquetas visibles explícitamente | 124.8 | 204.8 | 3.10% | 0.77% |

### Tiempos de referencia por operación

Antes de optimizar, con los mismos cambios, ejecutamos interop::tests::peer en Release como bench con un perfil aislado. Diez pruebas sin contar la primera dieron estas medianas / P95 (máximo) en ms. Lectura de ajustes 1.025 / 1.131, lectura de sesión 0.086 / 0.176, guardado 11.598 / 16.677, consulta SQLite 0.450 / 0.610 y cambio de asignación 4.205 / 7.203. La optimización de UIA no altera estas operaciones.

[Measure-WorkflowTests](port-audit/scripts/Measure-WorkflowTests.ps1) midió cinco ejecuciones Release por escenario tras una preliminar. La mediana / P95 (máximo) incluye iniciar el proceso de prueba, generar datos, esperar, verificar y salir. No se aísla la respuesta de cada acción. Algunas pruebas carecen de referencia equivalente.

| Escenario | Mediana (ms) | P95 ms |
|---|---:|---:|
| Abrir una carpeta desde el autocompletado | 66.50 | 72.02 |
| Crear una pestaña, separar filtros y cambiar de pestaña | 53.27 | 57.44 |
| Primera división | 54.48 | 60.84 |
| Ocultar, guardar, volver a abrir y recargar el panel derecho | 462.35 | 487.30 |
| Filtrar durante la carga y reevaluar tras cambiar el nombre | 70.29 | 78.98 |

### Interpretación y cuestiones pendientes

- En la secuencia final probamos primero la referencia para el inicio y primero la versión nueva para la restauración. La visibilidad cambió +7.828 ms al iniciar y +29.574 ms al restaurar. Al inicio el conjunto de trabajo cambió +2.102 MiB y los bytes privados +0.204 MiB. La lista normal se publicó 35.149 ms antes. Tres pruebas no bastan para elegir una versión. Ambas superaron los objetivos provisionales de 300 ms y 100 MiB. No se añadieron rutas de búsqueda de ajustes ni se crean todas las filas de UIA al inicio.
- Otras pruebas de referencia / previas a optimizar UIA dieron 430.072 / 432.288 ms en inicio normal y 462.450 / 423.573 ms al restaurar. Tras optimizar, una prueba aislada dio 642.130 y 662.793 ms. También se alargaron la creación del contexto, la enumeración y la ordenación, por lo que repetimos ambas versiones en el mismo periodo. La variación no permite descartar regresiones de inicio, restauración y CPU. Queda alternar versiones con iguales ajustes y columnas y separar la inicialización de la creación de etiquetas predeterminadas en bases nuevas.
- Al desplazar en la versión final, la mediana del intervalo aumentó 0.008 ms y el tiempo de dibujo 0.100 ms. También variaron la visibilidad de Etiquetas y la carga de CPU. La optimización por sí sola no lo explica. El máximo de 22.664 ms impide garantizar 60 FPS constantes.
- Tras optimizar, el mismo -Observe dio 94.4 ms / 2.33% con dos paneles predeterminados y 131.6 ms / 3.85% con uno. Bajó la latencia en vista dividida, pero el aumento con un panel requiere revisión. Durante las pruebas completas, las acciones UIA dieron 297.5 ms con dos paneles y 182.7 ms con uno. Conviene medir por separado los eventos UIA y el trabajo de fotograma para aislar el coste de las llamadas.

---

<a name="shared-settings"></a>

## Mediciones antes y después de compartir la configuración

[日本語](interoperability/report.md#性能測定)

Windows 11 x64, mismo equipo, compilaciones Release. Se indica la **mediana / percentil 95 (máximo)**. Con tan pocas muestras, el P95 por rango más próximo coincide con el máximo. Se creó un archivo de configuración independiente para cada ejecución. No se vació la caché ni se reinició el sistema. Para el arranque se hicieron 5 mediciones tras 1 calentamiento por condición. Cada implementación usó la misma carpeta con 1,000 elementos antes y después del cambio. Los métodos y los puntos de observación difieren entre WPF y Rust, por lo que sus tiempos de arranque no son directamente comparables.

### Arranque normal

|Métrica|WPF antes|WPF después|Rust antes|Rust después|
|---|---:|---:|---:|---:|
|Detección del identificador de la ventana principal (ms)|3048.09 / 3186.48|3082.93 / 3161.73|56.89 / 65.96|54.32 / 55.15|
|Publicación de la lista (ms)|Sin medir|Sin medir|417.44 / 449.51|416.73 / 451.22|
|Fin de la ocultación de la ventana, medición interna (ms)|Sin medir|Sin medir|468.22 / 493.33|469.49 / 491.40|
|Instante de muestreo (ms)|4562.84 / 4690.49|4584.88 / 4668.02|1418.04 / 1464.51|1427.92 / 1460.69|
|Working Set MiB|235.93 / 236.81|239.12 / 239.91|126.31 / 130.61|126.80 / 127.09|
|Private Bytes MiB|157.76 / 158.52|159.44 / 160.93|127.54 / 128.51|129.66 / 129.72|
|Tiempo de CPU del proceso (ms)|5250 / 5328.12|5546.88 / 5718.75|750 / 781.25|640.62 / 671.88|
|Uso medio de todas las CPU lógicas (%)|7.18 / 7.30|7.52 / 7.66|3.26 / 3.41|2.82 / 2.87|

- Para la [medición de WPF](../scripts/Measure-InteropStartup.ps1) también se modificó el código anterior, solo para redirigir la carpeta de configuración de las pruebas. Se alternó el orden en cada par y se tomaron muestras 1.5 segundos después de detectar MainWindowHandle. Esta compilación difiere de la publicada en la Store.
- Para la [medición de Rust](../scripts/Measure-Rust.ps1) se conservó la compilación Release anterior en target/interop-before/FastExplorer.exe. Se usaron el mismo -Folder y -RestoreSession -Repeats 5, con -BeforeInterop solo para la anterior. Ambas leen el archivo session-v1.txt original. Como la ventana auxiliar se detecta antes, la comparación se basa en el momento interno en que la ventana deja de estar oculta. Ambas generaron 24 filas al principio. Se midió solo la memoria del proceso principal 1 segundo después de publicar la lista y detectar el identificador. La mediana del Working Set del proceso de iconos pasó de 35.99 a 36.19 MiB.
- En WPF, la detección del identificador varió +34.84 ms y el Working Set +3.19 MiB. En Rust, la publicación de la lista varió −0.71 ms, el fin de la ocultación +1.27 ms y el Working Set +0.49 MiB. Hay pocas muestras para confirmar una mejora o descartar una regresión. Rust supera los objetivos anteriores de 300 ms y 100 MB.

### Configuración y base de datos

[Test-Interop](../scripts/Test-Interop.ps1) con -Release -Measure. Se hicieron 10 mediciones tras 1 calentamiento. Los tiempos se expresan en microsegundos. Al guardar la configuración se alternó entre activar y desactivar los gestos de deslizamiento. En una base de datos con 5 etiquetas del sistema se alternó entre asignar y quitar una etiqueta a una ruta. WPF consulta la ruta concreta y Rust importa todas las etiquetas compartidas. El alcance de la lectura difiere. Antes del cambio, Rust no usaba esta base de datos SQLite.

|Métrica|WPF antes|WPF después|Rust después|
|---|---:|---:|---:|
|Lectura de la configuración|1467.5 / 63722|1308.5 / 9826|943.5 / 1426|
|Guardado completo de la configuración|4174 / 5627|9055 / 11419|8444.5 / 10474|
|Lectura de SQLite|303.5 / 2314|248.5 / 3421|401.5 / 785|
|Actualización de SQLite|312.5 / 1929|272.5 / 2470|1629.5 / 2290|

En WPF, completar el guardado incluye volver a leer la configuración, aplicar las diferencias y forzar la escritura en disco. La mediana aumentó unos 4.88 ms. Se mantuvo la escritura forzada por seguridad. La aplicación WPF realiza las escrituras en orden en segundo plano. La tabla mide una llamada de guardado síncrona desde fuera de la aplicación. En una prueba con otro hilo en posesión del mutex de configuración, dos solicitudes desde el STA de WPF volvieron en 4 ms en total. Al liberarse el mutex se confirmaron ambas entradas. Este dato corresponde a una sola observación y no mide la espera máxima de entrada de la interfaz.

En el primer prototipo de Rust, al abrir la conexión en cada operación, las medianas de lectura y actualización de la base de datos eran de 6549.5 / 13652.5 µs. Se reutilizó la conexión en el hilo de configuración sin relajar el modo de sincronización. La restauración sin pestañas en Rust tuvo una mediana de 71 µs y un máximo de 140 µs. En WPF, la lectura incluye la deserialización y el tiempo de restauración excluye las consultas individuales de recuento.

### Reinicio rápido y ejecución en segundo plano (datos históricos previos a su retirada)

Se hicieron 3 mediciones por caso con la versión de entonces de Test-InteropWindows. Se sondeó aproximadamente cada 10 ms desde que se empezó a crear el proceso solicitante hasta que reapareció la ventana original con el mismo identificador. Se comprobó la salida del solicitante después de confirmar la reaparición. La memoria en espera se midió antes de cada solicitud, unos 600 ms después de observar que la ventana se había ocultado. El [script actual](../scripts/Test-InteropWindows.ps1) solo mide la reaparición en WPF. Los datos de Rust que siguen no sirven para comparar el arranque del proceso ni el uso de memoria de la versión actual.

|Solo después del cambio|WPF|Rust|
|---|---:|---:|
|Reaparición (ms)|301.88 / 302.22|51.82 / 52.08|
|Detección de la salida del proceso solicitante (ms)|323.18 / 333.67|122.39 / 122.78|
|Working Set en espera (MiB)|242.74 / 246.75|125.79 / 126.34|
|Private Bytes en espera (MiB)|152.43 / 157.79|125.14 / 125.28|

En otra prueba de regresión de la ejecución en segundo plano de WPF se observaron una vez 322 ms para la reaparición y 131 ms en el cliente. Los tiempos de la tabla incluyen el arranque y la salida, de modo que no aíslan la latencia de IPC.
