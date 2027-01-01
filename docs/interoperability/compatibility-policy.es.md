# Compatibilidad y reversión

<p align="center">
  <a href="compatibility-policy.md">日本語</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.en.md">English</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="compatibility-policy.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="compatibility-policy.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

La especificación común de referencia está en docs/interoperability de FastExplorer.Rust. WPF referencia una revisión concreta. Rust incorpora el mismo DDL al compilar. Compare sqlite_master en los archivos data.db generados por ambos lenguajes. Revise a la vez el DDL integrado en WPF y los cambios en la base de anchos. No se necesita distribuir otra especificación ni una DLL compartida.

## Evaluación de cambios

1. Añada claves JSON opcionales y mantenga los valores predeterminados antiguos. Omita los valores no admitidos sin eliminarlos al guardar otros ajustes. Elija claves estables como ID o ruta antes de compartir arrays. Si cambia un nombre o un tipo con cambio de significado, siga leyendo la clave antigua durante un periodo de transición.
2. Los ajustes de WPF existentes no tienen versión. Para cambios incompatibles use otro archivo o una sección nueva con versión explícita. Mantenga ambos formatos hasta poder impedir escrituras de procesos antiguos. No divida las unidades de actualización como los arrays de pestañas.
3. Mantenga las bases compartidas en v1. Incluso los cambios aditivos requieren comprobar la lectura y la integridad con ambas implementaciones y la última versión publicada. Actualice a la vez el DDL y las pruebas. Evite cambios destructivos, reinicializaciones implícitas y la eliminación no autorizada de formatos antiguos.
4. Separe los puntos de entrada de IPC por versión. El lanzador debe comprobar qué implementación está disponible antes de invocarla. No envíe argumentos v1 a ejecutables antiguos que no acepten las solicitudes actuales. Mantenga el significado de las canalizaciones existentes.

## Distribución y reversión

- Revise primero los cambios de WPF y compruebe que actualizar desde la versión publicada conserva ajustes, etiquetas y sesiones. Después ofrezca Rust como opción y mantenga WPF como predeterminada. WPF sin corregir no conserva campos JSON desconocidos ni combina cambios parciales ni recibe avisos de cierre en espera. No use versiones antiguas en pruebas de escritura simultánea.
- Al iniciarse normalmente, Rust accede a los datos existentes de WPF. Antes de usar datos reales, cierre todas las ventanas y las instancias de WPF o de Rust antiguo en el área de notificación. Espere a que terminen las escrituras. Guarde copias completas de ambos directorios en otro lugar. Para SQLite en uso emplee un método coherente como la API de copia de seguridad.
- Rust actual termina al cerrar y conserva la configuración de espera de WPF. Tras iniciar y mostrar la ventana por primera vez con éxito, [avisa a WPF en espera con el mismo perfil](resident-process.es.md). WPF decide si termina. Confirme el cierre por separado antes de cambiar, aunque se haya enviado el aviso.
- Para volver atrás, cierre Rust normalmente e inicie directamente WPF corregido. No hace falta reconvertir la base de datos. Si solo dispone de WPF antiguo, pruébelo antes en una copia aislada. Si los ajustes se dañan, detenga las escrituras y conserve aparte el archivo afectado, las copias y los temporales. Valide la última copia en buen estado. Nunca use automáticamente un temporal sin comprobar como archivo principal.
- En MSIX, coloque los ejecutables del mismo nombre en directorios separados. Compruebe la redirección de datos, las rutas reales antes y después de actualizar, el registro de StartupTask y su desactivación desde el sistema, las asociaciones y los identificadores de reanudación de la Store. Antes de la distribución general falta comprobar los atributos de pestañas, los avisos de conflictos, la prevención de reintentos duplicados y el uso simultáneo prolongado, y repetir las mediciones de rendimiento.
