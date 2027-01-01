# Cierre de Rust y espera de WPF

<p align="center">
  <a href="resident-process.md">日本語</a> &nbsp;·&nbsp;
  <a href="resident-process.en.md">English</a> &nbsp;·&nbsp;
  <a href="resident-process.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <strong>Español</strong> &nbsp;·&nbsp;
  <a href="resident-process.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="resident-process.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="resident-process.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="resident-process.hi.md">हिन्दी</a>
</p>

[README](../../README.es.md) · [Especificación de los datos compartidos](README.es.md)

## Inicio y cierre de Rust

El inicio normal, el inicio con carpeta y las [solicitudes v1](launch-protocol.es.md) con `Open` o `NewWindow` abren cada ventana en un proceso independiente. No se reenvía el inicio a una ventana existente. Cada ventana puede cerrarse por separado. Al cerrarla, el proceso termina de guardar según las [reglas de la sesión](session-schema.es.md) y sale. Rust no se minimiza al área de notificación, no espera oculto ni se inicia anticipadamente al iniciar sesión.

En `window_settings.json`, `KeepRunningInBackground` pertenece solo a WPF. Rust conserva `true`, `false` o la ausencia de la clave. No permanece en espera aunque el antiguo archivo de Rust `preferences-v1.txt` aún contenga `resident=true`.

## Aviso a WPF en espera con el mismo perfil

1. WPF compatible mantiene un mutex por usuario, sesión de Windows y ubicación de configuración solo mientras espera oculto. Crea el evento de restablecimiento automático `Local\FastExplorer.Standby.v1.{SID}.{hash}.Retire.WPF` para decidir si debe salir. SID representa el SID binario del usuario en hexadecimal y mayúsculas. El hash es el identificador de ruta del [protocolo de guardado](settings-schema.es.md) para `window_settings.json`.
2. Rust [abre y señala el evento existente](../../src/interop/launch.rs) una sola vez, al mostrar correctamente la ventana principal por primera vez. No avisa si se rechazan argumentos, si falla antes de mostrarse o al medir el inicio. Si nadie espera o falta el mecanismo de aviso, el inicio continúa. Rust no adquiere el puesto de espera, no crea eventos ni espera la salida de WPF.
3. Tras recibir el aviso, WPF comprueba con Dispatcher que sigue ocupando el mismo puesto de espera y que la ventana continúa oculta. Solo sale normalmente si sigue en espera y no está actualizando ni cerrándose. Las ventanas visibles, ya restauradas o en otra espera permanecen abiertas.

El aviso no garantiza la transferencia de la ventana ni la exclusión mutua de escrituras. Consulte la [política de compatibilidad](compatibility-policy.es.md) si las rutas difieren o si cambia desde una versión antigua de WPF sin este evento. Aunque WPF antiguo busque el evento inverso `.Retire.Rust`, Rust actual no lo crea.

## Reinicio rápido de WPF e inicio de sesión en Windows

En WPF, `Open` puede conectar con una instancia en espera del mismo WPF. El puesto se libera al volver a mostrar la ventana, si falla el registro del icono o al salir. El icono de vista previa puede permanecer al restaurar la ventana. Cuente por separado iconos y titulares de la espera.

En `FastExplorer.Msix/Package.appxmanifest` de WPF, `FastExplorerStartup` está desactivado por defecto. Solo WPF usa `--startup-task` y el inicio anticipado programado. Rust rechaza este argumento.
