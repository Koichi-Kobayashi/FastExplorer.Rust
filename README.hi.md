<p align="center">
  <a href="README.md">日本語</a> &nbsp;·&nbsp;
  <a href="README.en.md">English</a> &nbsp;·&nbsp;
  <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="README.es.md">Español</a> &nbsp;·&nbsp;
  <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="README.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="README.ko.md">한국어</a> &nbsp;·&nbsp;
  <strong>हिन्दी</strong>
</p>

<p align="center">
  <img src="docs/readme/hi/cover.jpg" width="100%" alt="Fast Explorer — Windows 11 के लिए Rust में बना फ़ाइल मैनेजर">
</p>

<p align="center">
  <strong>अक्सर इस्तेमाल होने वाले फ़ोल्डरों को टैब में रखें। कॉपी करते समय दोनों फ़ोल्डर साथ-साथ देखें।</strong><br>
  Fast Explorer, Windows 11 के लिए एक फ़ाइल मैनेजर है जिसे हम Rust में विकसित कर रहे हैं।
</p>

<p align="center">
  <a href="#try-it"><img src="docs/readme/windows.svg" alt="Windows 11 x64"></a>
  <a href="rust-toolchain.toml"><img src="docs/readme/rust.svg" alt="Rust 1.100.1"></a>
  <a href="Cargo.toml"><img src="docs/readme/egui.svg" alt="egui 0.38.1"></a>
  <a href="LICENSE"><img src="docs/readme/license.svg" alt="MIT लाइसेंस"></a>
</p>

<p align="center">
  <a href="#try-it"><strong>डाउनलोड या बिल्ड करें</strong></a> ·
  <a href="docs/guide.hi.md">उपयोग गाइड</a> ·
  <a href="CHANGELOG.hi.md">बदलावों का इतिहास</a> ·
  <a href="#benchmarks">प्रदर्शन के आँकड़े</a> ·
  <a href="docs/feature-matrix.md">WPF से पोर्ट करने की प्रगति</a>
</p>

> [!IMPORTANT]
> **अगर आप WPF संस्करण इस्तेमाल करते हैं**
>
> सामान्य रूप से शुरू करने पर दोनों संस्करण एक ही सेटिंग्स, पसंदीदा, टैब, टैग और कॉलम की चौड़ाई का इस्तेमाल करते हैं। सार्वजनिक रूप से उपलब्ध WPF संस्करण में दोनों ऐप के एक साथ डेटा सहेजने पर टकराव हो सकता है। पहले WPF संस्करण पूरी तरह बंद करें, भले ही वह बैकग्राउंड में चल रहा हो। अपनी सेटिंग्स का बैकअप लें और पहली बार [जाँच के लिए अलग प्रोफ़ाइल से शुरू करें](#try-it)।

प्रदर्शन, सेटिंग की संगतता और WPF से पोर्ट करने की प्रगति से जुड़े तकनीकी दस्तावेज़ जापानी में हैं।

## काम के हिसाब से टैब के समूह बनाएँ

जिन जगहों पर आपने तस्वीरें ली हैं, उनके फ़ोल्डर “शिन्शू की यात्रा” समूह में रखें। संपादन और छपाई के लिए भेजी जाने वाली फ़ाइलों के फ़ोल्डर “पतझड़ की फ़ोटोबुक” समूह में रखें। किसी टैब पर राइट-क्लिक करके समूह को नाम और रंग दें। अब समूह के शीर्षक पर एक क्लिक से उसके सभी टैब समेट सकते हैं।

<img src="docs/readme/hi/tabs.jpg" width="100%" alt="हल्की थीम में नीले और नारंगी वर्टिकल टैब समूह और उनके बगल में कामिकोची की तस्वीरों की सूची">

टाइटल बार के तीरों से आप पहले चुने गए टैब पर उसी क्रम में वापस जा सकते हैं। <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>T</kbd> से बंद टैब को उसके फ़िल्टर और स्क्रॉल की पिछली स्थिति के साथ फिर से खोलें। [टैब का इस्तेमाल](docs/guide.hi.md#guide-vertical-tabs)

## दो फ़ोल्डर साथ-साथ खोलें

बाईं ओर तस्वीरों की सूची खुली रखकर दाईं ओर वह फ़ोल्डर खोजें जहाँ से आपको फ़ोटोबुक छपाई के लिए भेजनी है। दोनों फलकों के टैब, नेविगेशन का इतिहास और चुने गए आइटम अलग-अलग रहते हैं।

<img src="docs/readme/hi/split.jpg" width="100%" alt="गहरी थीम में Fast Explorer के दो फलक। बाईं ओर कामिकोची की तस्वीरें और दाईं ओर फ़ोटोबुक तैयार करने की फ़ाइलें">

टूलबार में विभाजित फलक के बटन से इस दृश्य को खोलें या बंद करें। किसी फ़ाइल को दूसरे फलक में खींचते समय कॉपी करने के लिए <kbd>Ctrl</kbd> दबाए रखें। उसी ड्राइव में फ़ाइल को दूसरी जगह ले जाने के लिए <kbd>Shift</kbd> दबाए रखें। अगर आप किसी दूसरी ड्राइव से Rust संस्करण की फ़ाइल सूची में फ़ाइल खींचते हैं, तो <kbd>Shift</kbd> दबाने पर भी फ़ाइल कॉपी होती है। [विभाजित फलक और अलग विंडो](docs/guide.hi.md#guide-split-view)

## कीबोर्ड से आज़माएँ

| काम | तरीका |
| --- | --- |
| केवल JPG तस्वीरें देखना | <kbd>Ctrl</kbd> + <kbd>F</kbd> दबाकर `*.jpg` लिखें। फ़िल्टर हटाने के लिए <kbd>Esc</kbd> दबाएँ। |
| तस्वीर या टेक्स्ट फ़ाइल की झलक देखना | <kbd>Alt</kbd> + <kbd>P</kbd> से प्रीव्यू खोलें। एक फ़ाइल से दूसरी पर जाने के लिए <kbd>↑</kbd> और <kbd>↓</kbd> दबाएँ। |
| किसी फ़ाइल को अक्सर इस्तेमाल होने वाले फ़ोल्डर में भेजना | एक फ़ाइल चुनें और <kbd>Space</kbd> दो बार दबाएँ। गंतव्य चुनकर <kbd>Enter</kbd> दबाएँ। |
| एक्सटेंशन बदले बिना नाम बदलना | <kbd>F2</kbd> से उसी पंक्ति में नाम बदलें। पुष्टि के लिए <kbd>Enter</kbd> या रद्द करने के लिए <kbd>Esc</kbd> दबाएँ। |
| ZIP या 7z की फ़ाइलें निकालना | फ़ाइलें कहाँ निकालनी हैं यह तय करने के लिए <kbd>Ctrl</kbd> + <kbd>E</kbd> दबाएँ। स्मार्ट एक्सट्रैक्शन के लिए <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd> दबाएँ। |
| केवल दाएँ फलक में बदलाव की तारीख के हिसाब से क्रम लगाना | दोनों फलक खुले होने पर `/R sort date` चलाएँ। सभी कमांड देखने के लिए `/help` चलाएँ। |

[सभी कीबोर्ड शॉर्टकट](docs/guide.hi.md#guide-shortcuts) · [रंगीन टैग](docs/guide.hi.md#guide-tags) · [Git की स्थिति](docs/guide.hi.md#guide-overlays) · [पूर्ववत करना और दोहराना](docs/guide.hi.md#guide-history) · [थीम और बैकग्राउंड की तस्वीर](docs/guide.hi.md#guide-settings)

<a id="benchmarks"></a>

## एक लाख आइटम वाला फ़ोल्डर खोलना

Fast Explorer बैकग्राउंड में फ़ाइलों की सूची बनाता है और उन्हें क्रम में लगाता है। यह केवल उतनी पंक्तियाँ बनाता है जितनी स्क्रीन पर दिखाई देती हैं। समय मापने के लिए हमने एक ऐसा सत्र बहाल किया जिसमें एक लाख आइटम वाला फ़ोल्डर खुला था।

<table align="center">
  <tr>
    <th>फ़ाइलों की सूची बनाना</th>
    <th>क्रम में लगाना</th>
    <th>शुरू करने के अनुरोध से रेंडरिंग की लॉग एंट्री तक</th>
    <th>पहली बार रेंडर की गई पंक्तियाँ</th>
  </tr>
  <tr>
    <td align="center"><strong>269 ms</strong></td>
    <td align="center"><strong>41 ms</strong></td>
    <td align="center"><strong>501 ms</strong></td>
    <td align="center"><strong>24 पंक्तियाँ</strong> / 1,00,000 आइटम</td>
  </tr>
</table>

माप Windows 11 x64 पर Rust संस्करण `2ff73ad` के Release बिल्ड में लिए गए। विवरण दृश्य में एक टैब खुला था और Shell आइकन चालू थे। समय के आँकड़े पाँच वॉर्म स्टार्ट की माध्यिका हैं। जैसे ही स्क्रीन पर चित्र बनाने के निर्देश तैयार होते हैं, ऐप लॉग में समय दर्ज करता है। इसके बाद नतीजा स्क्रीन पर दिखने या ऐप के इस्तेमाल के लिए तैयार होने तक का समय इन आँकड़ों में शामिल नहीं है।

मुख्य प्रोसेस के वर्किंग सेट (Working Set) की माध्यिका **151.4 MiB** थी। उन्हीं परिस्थितियों में नवीनतम WPF संस्करण से तुलना अभी बाकी है। [माप की परिस्थितियाँ, सभी नतीजे और जाँच दोहराने का तरीका](docs/performance.md) · [सेटिंग्स साझा करने से पहले और बाद के आँकड़े](docs/interoperability/report.md#性能測定)

<a id="try-it"></a>

## आज़माएँ

### [v0.4.0 पूर्व-रिलीज़](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases/tag/v0.4.0_%282027-01-01%29)

`FastExplorer.exe` डाउनलोड करें। डाउनलोड वाले फ़ोल्डर में नई PowerShell विंडो खोलें और नीचे दिए गए कमांड चलाएँ। परीक्षण की सेटिंग्स अलग सहेजी जाएँगी। फ़ाइलों पर किए गए बदलाव असली फ़ाइलों पर भी लागू होते हैं, इसलिए कॉपी पर परीक्षण करें। काम पूरा होने पर यह PowerShell विंडो बंद कर दें।

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = Join-Path $env:LOCALAPPDATA 'FastExplorer-Preview-0.4.0'
.\FastExplorer.exe
```

### डेवलपमेंट के लिए ज़रूरी चीज़ें

- Windows 11 x64 और OpenGL का समर्थन करने वाला ग्राफ़िक्स ड्राइवर
- Visual Studio Build Tools में “Desktop development with C++” वर्कलोड, MSVC x64 टूलसेट और Windows SDK
- rustup और [Rust 1.100.1](rust-toolchain.toml)
- नीचे दिए गए चरणों और प्रदर्शन मापने की स्क्रिप्ट के लिए PowerShell 7

### बिल्ड करना और पहली बार शुरू करना

रिपॉज़िटरी के मुख्य फ़ोल्डर से ये कमांड चलाएँ। ये `measurements` में सेटिंग्स के लिए अलग फ़ोल्डर और काम के लिए एक खाली फ़ोल्डर बनाती हैं। [डेवलपमेंट लॉन्चर](scripts/Start-Interop.ps1) Rust संस्करण को एक नई विंडो में खोलता है।

```powershell
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "बिल्ड विफल रहा" }

$test = Join-Path (Get-Location) ("measurements/demo-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

उसी प्रोफ़ाइल से दोबारा शुरू करने के लिए उसी PowerShell विंडो में आखिरी पंक्ति फिर से चलाएँ। सेटिंग्स अलग रखने पर भी ऐप में खोली गई फ़ाइलों में किए गए बदलाव असली फ़ाइलों पर लागू होते हैं। [WPF संस्करण के साथ इस्तेमाल करने से पहले](docs/interoperability/README.md)

<details>
<summary><strong>नए इंस्टॉल किए गए Windows 11 पर ऐप चलाना</strong></summary>

`target\release\FastExplorer.exe` को ऐसे पीसी पर कॉपी करें जिसके ग्राफ़िक्स ड्राइवर में OpenGL का समर्थन हो। उस पीसी पर Windows App Runtime, .NET या Rust इंस्टॉल करने की ज़रूरत नहीं है।

डबल-क्लिक करके सामान्य रूप से शुरू करने पर ऐप `%LOCALAPPDATA%\FastExplorer` में साझा डेटा पढ़ता और लिखता है। शुरुआत में कौन-सा फ़ोल्डर खोलना है, यह तय करने के लिए PowerShell में `& .\FastExplorer.exe 'C:\कार्य फ़ोल्डर'` चलाएँ।

अंग्रेज़ी अक्षरों और अंकों के लिए ऐप Segoe UI को और जापानी के लिए Yu Gothic UI को प्राथमिकता देता है। अगर जापानी फ़ॉन्ट नहीं हैं, तो उन्हें Windows की भाषा सेटिंग्स से जोड़ें। अगर Yu Gothic UI नहीं मिलता, तो ऐप पहले Meiryo UI और फिर MS UI Gothic खोजता है। इमोजी एक ही रंग में दिखते हैं।

</details>

<details>
<summary><strong>गुणवत्ता की जाँच और किसी खास प्लेटफ़ॉर्म के लिए बिल्ड</strong></summary>

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
```

प्लेटफ़ॉर्म तय करने पर बिल्ड की फ़ाइल `target\x86_64-pc-windows-msvc\release\FastExplorer.exe` में मिलती है। साथ दी गई स्क्रिप्ट `target\release\FastExplorer.exe` का इस्तेमाल करती हैं। प्लेटफ़ॉर्म तय किए बिना बिल्ड करने पर फ़ाइल यहाँ मिलती है।

</details>

## प्रोजेक्ट

[रिलीज़ की प्रक्रिया](docs/release.md) · [प्रकाशन के लिए PowerShell स्क्रिप्ट](scripts/Publish-Release.ps1)

हम [Fast Explorer के WPF संस्करण](https://github.com/Koichi-Kobayashi/FastExplorer) को Rust में पोर्ट कर रहे हैं ताकि इसे इस्तेमाल करने का तरीका जाना-पहचाना रहे। इंटरफ़ेस को रेंडर करने के लिए [egui](https://docs.rs/egui/0.38.1/egui/) और [eframe](https://docs.rs/eframe/0.38.1/eframe/) के साथ OpenGL का इस्तेमाल होता है। फ़ाइलों से जुड़े कामों और राइट-क्लिक मेनू के लिए ऐप Windows Shell के साथ काम करता है।

[डिज़ाइन और आगे की योजना](docs/architecture.md) · [सुविधाओं की सूची](docs/feature-matrix.md) · [साझा डेटा का विनिर्देश](docs/interoperability/README.md) · [पुराने Windows Reactor संस्करण की जाँच](docs/reactor-limitations.md)

[MIT लाइसेंस](LICENSE)
