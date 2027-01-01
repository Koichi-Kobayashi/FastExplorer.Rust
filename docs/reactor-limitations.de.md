# Untersuchung zu Windows Reactor 0.100.0

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <strong>Deutsch</strong> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.hi.md">हिन्दी</a>
</p>

[README](../README.de.md) · [Architektur und Roadmap](architecture.de.md) · [Spezifikation der gemeinsamen Daten](interoperability/README.de.md)

> Diese Untersuchung betrifft die frühere Version mit Windows Reactor (`4826d90`). Die aktuelle Version nutzt [egui und eframe](architecture.de.md). Die folgenden Anforderungen an die Windows App Runtime gelten nur für die frühere Version.

Wir haben die über Cargo veröffentlichte Version `windows-reactor 0.100.0` fest vorgegeben. Die Datei `.cargo_vcs_info.json` des veröffentlichten Crates verweist auf den Microsoft-Commit `a57cc321bfdbac6bb98c488ba49f399da8fcb98a`. Unter anderem weicht `window_frame` im Entwicklungszweig von der veröffentlichten Version ab. [Öffentliche API](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [Beispiele aus dem zugehörigen Commit](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| Komponente | Entscheidung für 0.100.0 |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Typisierte Message in Component definieren und Ereignisse der Steuerelemente über ViewContext anbinden |
| Hintergrundverarbeitung | `spawn_background_with_rejection` und `CancellationToken` |
| WindowRef | Die öffentliche Schnittstelle dient vor allem zum Öffnen und Schließen von Fenstern. Es gibt keine öffentliche API für den direkten Zugriff auf das HWND oder beliebige XAML-Objekte |
| TitleBar, TabView, Symbolleiste | Native Steuerelemente für Titel und Tabs. Symbolleiste mit Grid und Button im Layout der WPF-Version. In Zeilen und Symbolleiste liegen klickbare Schaltflächen über Symbolen und Text, damit der Innenabstand der Schaltflächen nichts abschneidet |
| NavigationView, SplitView | SplitView bietet mehr Freiheit bei der Gestaltung von Inhalt und Navigationsbereich |
| TreeView | In 0.100.0 lässt sich der Aufruf eines Eintrags erfassen. Eigene Schaltflächen je Ebene laden Unterordner erst beim Aufklappen |
| ListView, ItemsRepeater, VirtualSource | Die veröffentlichte ListView unterstützt keine Zuweisung von VirtualSource. Daher liegt ItemsRepeater in einem ScrollViewer mit begrenzter Höhe. Die Anwendung verwaltet die Auswahl |
| BreadcrumbBar | Native Navigationsleiste für den Wechsel zu übergeordneten Ebenen. Da die öffentliche API beim Anklicken den angezeigten Text liefert, erhalten gleichnamige Ebenen unterschiedliche Beschriftungen. Für die Navigation dient der ursprüngliche PathBuf |
| KeyAccelerator | Strg+R nutzt die öffentliche API. Wegen beschränkter Tasten und Modifikatoren verwenden Strg+T und ähnliche Kürzel einen auf den UI-Thread dieser Anwendung begrenzten Win32-Hook |
| Kontextmenü | Da die Menüs dieser Reactor-Version bei normalem Klick öffnen, verwendet der Rechtsklick auf Dateizeilen ein Win32-Popupmenü. Zusätzliche vom Explorer registrierte Menüs von Shell-Erweiterungen sind ausgenommen |
| Drag-and-drop | Die vom Border in Reactor empfangenen StorageItems werden der Shell zum Kopieren übergeben. Der Prototyp akzeptiert unter anderem das Ablegen aus dem Explorer |
| Hell/Dunkel, Mica | `WindowVisuals` aktiviert Mica. `on_color_scheme` wechselt zwischen den Standardfarben der WPF-Version. Undurchsichtige Listen und Bedienleisten bleiben vom Hintergrund unbeeinflusst |
| Bereitstellung | Frameworkabhängig. Die Metadaten von 0.100.0 setzen mindestens die x64 Runtime 2.4.0 voraus. `windows-reactor-setup::as_self_contained` derselben Version ermöglicht eine eigenständige Bereitstellung |

Als Vorlage für Hintergrundverarbeitung und Virtualisierung dienten `virtual/src/lib.rs` und `samples/examples/async_state.rs` aus dem festgelegten Commit. Das veröffentlichte Framework bietet keinen Zugriff auf native Elemente. Ansätze mit eigenen COM-Bindungen oder Abhängigkeiten von internen Strukturen von Windows Reactor gehören nicht zur Roadmap. [Beispiel zur Virtualisierung](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [Bereitstellung der Laufzeit](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Für den Funktionsumfang des Explorers benötigen Kontextmenüs beliebiger Shell-Erweiterungen, individuelle Überlagerungen und Miniaturansichten pro Datei sowie die Ansage der Auswahl durch Bildschirmleseprogramme weitere Implementierung und Tests. Auf einem realen Gerät geprüft wurden Scrollen mit Pos1/Ende, Strg+A, Strg+T/W/Tab und Esc beim Umbenennen. Die vollständigen Abläufe für die Zwischenablage mit dem Explorer, den Papierkorb und das Ablegen wurden auf einem realen Gerät noch nicht geprüft.
