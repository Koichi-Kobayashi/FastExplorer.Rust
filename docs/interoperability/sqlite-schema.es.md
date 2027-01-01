# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

Se guardan dos archivos en el mismo directorio de datos. No se accede en ejecución a FastExplorer.sqlite3 de la raíz del repositorio. El SQL siguiente procede del código de inicialización de WPF. Rust lo incorpora con include_str! y lo ejecuta. Al modificarlo, cree las bases de datos con ambas versiones y compare tablas, columnas, índices y claves externas.

- [data-v1.sql](data-v1.sql) define data.db y las cinco etiquetas iniciales del sistema. Registre aparte en meta los valores schema_version=1, app_name=FastExplorer, app_version=1.0.0 y created_utc. WPF almacena schema_version como TEXT "1". No se usa user_version. La clave rust_tags_v1 en meta marca la importación de etiquetas antiguas de Rust.
- [widths-v1.sql](widths-v1.sql) define folder_column_widths.db. La clave primaria compuesta consta de folder y column_id. El ancho usa REAL. Los campos modified y accessed se expresan en ticks UTC. WPF limita el almacenamiento a 10.000 carpetas. Rust lee después de la primera notificación de configuración y solo actualiza columnas conocidas en rutas de unidad normales y UNC. Falta verificar la coincidencia exacta con WPF en la expansión de variables de entorno y alias de rutas.

## Interpretación de los datos

| Elemento | Reglas |
|---|---|
| tag_keys | Se distinguen tag_key_id de tipo INTEGER, key con restricción UNIQUE y el nombre visible. Color #RRGGBB, orden entero e is_system 0/1. Se rechaza eliminar etiquetas del sistema o en uso. |
| tags | Hace referencia a tag_key_id. Solo se comparten filas con owner igual a NULL de SQL. No elimine en bloque las asignaciones con propietario. |
| tag_assignments | Clave primaria compuesta por path y tag_id. La hora de asignación se expresa en UTC con CURRENT_TIMESTAMP. Al renombrar una etiqueta se conserva la hora. |
| folder_stats, keyword_rules, move_penalties | Se mantienen columnas, datos y restricciones. El aprendizaje estadístico queda fuera del alcance de Rust. |
| Fechas | meta.created_utc usa el formato de ida y vuelta en UTC. Las fechas de etiquetas existentes en created_utc y assigned_utc son cadenas UTC de SQLite. |
| Comparación | Las claves del DDL usan BINARY por defecto. Registre WINDOWS_PATH y ORDINAL_NOCASE en cada conexión cuando lo requiera el SQL. C# usa OrdinalIgnoreCase y Rust usa CompareStringOrdinal. Falta comprobar casos especiales de mayúsculas según el sistema operativo. |
| Enumeraciones y GUID | Las columnas SQL de v1 no tienen una representación específica. No añada como enteros propios los valores de enumeración internos del proceso. |

Consulte los archivos SQL para las claves externas y los índices. La versión 1 no contiene desencadenadores, vistas, tablas virtuales FTS ni restricciones CHECK personalizadas. No requiere extensiones de SQLite. Se importan una sola vez las etiquetas y asignaciones de tags-v1.txt de Rust por coincidencia de nombre, sin borrar el archivo. En caso de conflicto de nombres prevalecen los valores de la base de datos, como el color.
