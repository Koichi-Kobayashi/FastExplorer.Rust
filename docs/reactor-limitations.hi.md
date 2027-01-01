# Windows Reactor 0.100.0 की जाँच

<p align="center">
  <a href="reactor-limitations.md">日本語</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.en.md">English</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.es.md">Español</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="reactor-limitations.ko.md">한국어</a> &nbsp;·&nbsp;
  <strong>हिन्दी</strong>
</p>

[README](../README.hi.md) · [डिज़ाइन और आगे की योजना](architecture.hi.md) · [साझा डेटा का विनिर्देश](interoperability/README.hi.md)

> यह Windows Reactor इस्तेमाल करने वाले पुराने संस्करण (`4826d90`) की जाँच का रिकॉर्ड है। मौजूदा संस्करण [egui और eframe](architecture.hi.md) इस्तेमाल करता है। नीचे दी गई Windows App Runtime की ज़रूरतें सिर्फ़ पुराने संस्करण पर लागू होती हैं।

हमने Cargo पर प्रकाशित `windows-reactor 0.100.0` को तय संस्करण के रूप में चुना। वितरित क्रेट की `.cargo_vcs_info.json` फ़ाइल Microsoft के कमिट `a57cc321bfdbac6bb98c488ba49f399da8fcb98a` की ओर इशारा करती है। डेवलपमेंट ब्रांच में `window_frame` जैसी सुविधाएँ प्रकाशित संस्करण से अलग हैं। [सार्वजनिक एपीआई](https://docs.rs/windows-reactor/0.100.0/windows_reactor/) · [संबंधित कमिट के उदाहरण](https://github.com/microsoft/windows-rs/tree/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor)

| घटक | 0.100.0 में चुना गया तरीका |
| --- | --- |
| Component, ComponentContext, ViewContext, Message | Component में निश्चित टाइप वाला Message परिभाषित किया और ViewContext से कंट्रोल के इवेंट जोड़े। |
| बैकग्राउंड में काम | `spawn_background_with_rejection` और `CancellationToken` |
| WindowRef | सार्वजनिक इंटरफ़ेस मुख्य रूप से विंडो खोलने और बंद करने के लिए है। मूल HWND या मनचाहा XAML ऑब्जेक्ट पाने का कोई सार्वजनिक एपीआई नहीं है। |
| TitleBar, TabView, टूलबार | शीर्षक और टैब के लिए नेटिव कंट्रोल इस्तेमाल हुए। टूलबार को WPF संस्करण के लेआउट के अनुसार Grid और Button से बनाया। पंक्तियों और टूलबार में क्लिक के बटन आइकन और टेक्स्ट पर रखे ताकि बटन की अंदरूनी खाली जगह के कारण सामग्री न कटे। |
| NavigationView, SplitView | सामग्री और नेविगेशन फलक का लेआउट अपनी ज़रूरत के मुताबिक तय करने के लिए SplitView चुना। |
| TreeView | 0.100.0 में आइटम सक्रिय करने की सूचना मिलती है। हर स्तर को फैलाने के बटन से तभी उसके सबफ़ोल्डर लोड किए जाते हैं। |
| ListView, ItemsRepeater, VirtualSource | प्रकाशित ListView में VirtualSource सेट नहीं किया जा सकता, इसलिए ItemsRepeater को सीमित ऊँचाई वाले ScrollViewer में रखा। चयन ऐप संभालता है। |
| BreadcrumbBar | ऊपर के स्तर पर जाने के लिए नेटिव ब्रेडक्रम्ब बार इस्तेमाल हुआ। सार्वजनिक एपीआई क्लिक की सूचना में दिखाया गया टेक्स्ट लौटाता है। एक ही नाम के स्तरों के लिए अलग लेबल रखे गए और वहाँ जाने के लिए मूल PathBuf इस्तेमाल हुआ। |
| KeyAccelerator | Ctrl+R के लिए सार्वजनिक एपीआई इस्तेमाल हुआ। कुंजियों और मॉडिफ़ायर के सीमित विकल्पों के कारण Ctrl+T जैसे शॉर्टकट के लिए Win32 हुक केवल इसी ऐप के यूआई थ्रेड पर लगाया गया। |
| राइट-क्लिक मेनू | Reactor के इस संस्करण में मेनू सामान्य क्लिक पर खुलता है, इसलिए फ़ाइल की पंक्ति पर राइट-क्लिक के लिए Win32 का पॉपअप मेनू इस्तेमाल हुआ। Explorer के पंजीकृत अतिरिक्त Shell एक्सटेंशन मेनू शामिल नहीं हैं। |
| खींचना और छोड़ना | Reactor के Border को मिले StorageItems, Shell को कॉपी करने के लिए दिए जाते हैं। प्रोटोटाइप में Explorer और दूसरे ऐप से खींचकर छोड़े गए आइटम स्वीकार होते हैं। |
| हल्की और गहरी थीम, Mica | `WindowVisuals` से Mica तय होता है। `on_color_scheme` से WPF संस्करण के डिफ़ॉल्ट रंग बदले जाते हैं। अपारदर्शी सूची और कार्रवाई बार पर बैकग्राउंड का असर नहीं पड़ता। |
| वितरण | फ़्रेमवर्क पर निर्भर है। 0.100.0 में शामिल मेटाडेटा के अनुसार कम से कम x64 Runtime 2.4.0 चाहिए। उसी संस्करण के `windows-reactor-setup::as_self_contained` से रनटाइम समेत वितरण का विकल्प चुन सकते हैं। |

बैकग्राउंड में काम और वर्चुअलाइज़ेशन के लिए हमने तय कमिट की `virtual/src/lib.rs` और `samples/examples/async_state.rs` देखीं। वितरित फ़्रेमवर्क में नेटिव एलिमेंट तक सीधी पहुँच नहीं मिलती, जिससे एकीकरण सीमित रहता है। अपनी COM बाइंडिंग या Windows Reactor की आंतरिक संरचना पर निर्भर समाधान आगे की योजना में शामिल नहीं हैं। [वर्चुअलाइज़ेशन का उदाहरण](https://github.com/microsoft/windows-rs/blob/a57cc321bfdbac6bb98c488ba49f399da8fcb98a/crates/samples/reactor/virtual/src/lib.rs) · [रनटाइम वितरित करने के निर्देश](https://learn.microsoft.com/windows/apps/windows-app-sdk/deploy-unpackaged-apps)

Explorer जैसी सुविधाओं के लिए अलग-अलग Shell एक्सटेंशन के राइट-क्लिक मेनू, हर फ़ाइल के ओवरले और थंबनेल और चयन की स्थिति पढ़कर सुनाने पर अभी और काम और जाँच की ज़रूरत है। असली पीसी पर Home और End से स्क्रॉल करना, Ctrl+A, Ctrl+T, Ctrl+W, Ctrl+Tab और नाम बदलते समय Esc की जाँच की गई। Explorer के साथ क्लिपबोर्ड, रीसायकल बिन और आइटम खींचकर छोड़ने की पूरी प्रक्रिया असली पीसी पर जाँचना बाकी है।
