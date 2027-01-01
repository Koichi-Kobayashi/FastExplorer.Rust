# Fast Explorer के WPF और Rust संस्करणों का साथ में इस्तेमाल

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

[README](../../README.hi.md) · [डिज़ाइन और आगे की योजना](../architecture.hi.md) · [पुराने Windows Reactor संस्करण की जाँच](../reactor-limitations.hi.md)

यह साझा विनिर्देशों का आधिकारिक संदर्भ है। ये Windows 11 x64 पर WPF `6dd0b8c` और Rust `7e6308f` से शुरू हुए विकासाधीन संस्करणों पर लागू होते हैं।

**अभी मूल्यांकन के लिए अलग प्रोफ़ाइल ही इस्तेमाल करें।** सामान्य रूप से शुरू होने पर Rust का प्रोडक्शन कोड मौजूदा WPF संस्करण की सेटिंग्स और डेटाबेस पढ़ता और लिखता है। WPF के बदलाव FastExplorer रिपॉज़िटरी में लागू हो चुके हैं। [परीक्षण दोहराने का पैच](wpf.patch) शुरुआती कमिट से परीक्षण की कॉपी बनाने के लिए है। जिस वर्किंग ट्री में बदलाव मौजूद हैं, उस पर पैच दोबारा लगाने की ज़रूरत नहीं है। सुधार से पहले के WPF संस्करण टकराव रोकने और प्रतीक्षा की स्थिति सँभालने की साझा व्यवस्था में शामिल नहीं हैं। असली डेटा पर दोनों संस्करण एक साथ चलाने से पहले [वितरण और पुराने संस्करण पर लौटने के निर्देश](compatibility-policy.hi.md) पढ़ें।

|उद्देश्य|संदर्भ|
|---|---|
|साझा आधार का शुरुआती कार्यान्वयन और उस समय के परीक्षण और माप के नतीजे|[कार्यान्वयन और जाँच की जापानी रिपोर्ट](report.md)|
|सहेजने की जगह, प्रॉपर्टी, डिफ़ॉल्ट मान, अज्ञात फ़ील्ड, इतिहास और एक समय में एक ही प्रोसेस को पहुँच देना|[सेटिंग्स और पसंदीदा आइटम](settings-schema.hi.md)|
|टैब, समूह, विभाजित दृश्य और सहेजते समय टकराव|[सत्र](session-schema.hi.md)|
|टेबल, डेटा प्रकार, पाबंदियाँ और शुरुआती डेटा|[SQLite](sqlite-schema.hi.md), [टैग का DDL](data-v1.sql), [कॉलम की चौड़ाई का DDL](widths-v1.sql)|
|लॉक, WAL, कनेक्शन और माइग्रेशन|[एक साथ इस्तेमाल](sqlite-concurrency.hi.md), [SQLite बिल्ड की जानकारी](sqlite-options.txt)|
|संस्करण चुनना, अनुरोध का फ़ॉर्मैट, IPC और विफलता का प्रबंधन|[ऐप शुरू करना](launch-protocol.hi.md)|
|विंडो बंद करने पर व्यवहार, WPF को सूचना और Windows में साइन इन|[Rust का बंद होना और WPF की प्रतीक्षा](resident-process.hi.md)|
|परीक्षण दोहराना और जाँच के बचे हुए मामले|[परीक्षणों की सूची (जापानी में)](test-matrix.md)|

## असली डेटा के बिना शुरू करना

[बिल्ड और जाँच के निर्देशों (जापानी में)](test-matrix.md) से परीक्षण के एक्ज़ीक्यूटेबल तैयार करें। फिर नीचे दिए गए कमांड से नई प्रोफ़ाइल बनाएँ। ये कमांड स्थानीय परीक्षण बिल्ड चलाते हैं। डेवलपमेंट लॉन्चर सेटिंग्स स्क्रीन या Windows स्टार्टअप में पंजीकरण को नहीं बदलता।

```powershell
$test = Join-Path (Get-Location) ("measurements/manual-" + [guid]::NewGuid().ToString("N"))
$null = New-Item -ItemType Directory -Path "$test/files"
$null = New-Item -ItemType File -Path "$test/.interop-test"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation WPF -Folder "$test/files"
./scripts/Start-Interop.ps1 -ProfilePath $test -Implementation Rust -Folder "$test/files" -NewWindow
```

सत्र बहाल करने की जाँच के लिए `-Folder` छोड़ दें। `-NewWindow` दिया हो या नहीं, Rust अलग प्रोसेस में शुरू होता है और विंडो बंद करने पर समाप्त हो जाता है। WPF में तेज़ी से दोबारा शुरू करने का विकल्प चालू करने पर भी Rust प्रतीक्षा नहीं करता।

दोनों प्रोसेस एक ही FAST_EXPLORER_SETTINGS_DIR का इस्तेमाल करते हैं। फ़ाइलों पर हर कार्रवाई केवल परीक्षण फ़ोल्डर में करें। सेटिंग्स सहेजने की जगह अलग करने से ऑपरेटिंग सिस्टम में फ़ाइलों तक पहुँच की अनुमतियाँ सीमित नहीं होतीं।
