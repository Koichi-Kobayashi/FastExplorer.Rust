# सेटिंग्स और पसंदीदा आइटम

<p align="center">
  <a href="settings-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="settings-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="settings-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="settings-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="settings-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="settings-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="settings-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <strong>हिन्दी</strong>
</p>

[README](../../README.hi.md) · [साझा डेटा का विनिर्देश](README.hi.md)

[कौन-सी फ़ाइल खोलें](#locations) · [साझा करना और एक बार डेटा ले जाना](#migration) · [फ़ॉर्मैट और पढ़ने के नियम](#format) · [WPF की प्रॉपर्टी](#properties) · [सहेजने का प्रोटोकॉल](#save) · [पसंदीदा आइटम](#favorites)

<a name="locations"></a>

## कौन-सी फ़ाइल खोलें

|शुरू करने का तरीका|window_settings.json और favorites.json की जगह|
|---|---|
|स्थानीय रूप से चलाया गया WPF संस्करण या बिना पैकेज का Rust संस्करण|आम तौर पर %LOCALAPPDATA%\FastExplorer|
|Microsoft Store का WPF संस्करण|वही तार्किक पाथ। असली फ़ाइल सामान्य जगह या %LOCALAPPDATA%\Packages\FastExplorerStudio.FastExplorer_gzfcetpznq84y\LocalCache\Local\FastExplorer में हो सकती है।|
|Rust संस्करण में FAST_EXPLORER_SETTINGS_DIR एनवायरनमेंट वेरिएबल सेट हो|दिया गया पूरा पाथ। Rust की अपनी txt और DB फ़ाइलों की जगह भी बदल जाती है।|

Windows 11 में MSIX वर्चुअलाइज़ेशन के कारण नई फ़ाइलें पैकेज के निजी क्षेत्र में बन सकती हैं। पढ़ते समय पहले निजी क्षेत्र देखा जाता है। वहाँ फ़ाइल न हो तो सामान्य जगह देखी जाती है। मौजूदा फ़ाइल सीधे अपडेट करने और अस्थायी फ़ाइल बनाकर उसे बदलने के नतीजे अलग हो सकते हैं। सिर्फ़ इंस्टॉल करने के क्रम पर भरोसा न करें। **हर फ़ाइल की असली जगह अलग से जाँचें।** [वर्चुअलाइज़ेशन के बारे में Microsoft का विनिर्देश](https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization) भी देखें।

सेटिंग्स तभी साझा होती हैं जब दोनों संस्करण एक ही असली फ़ाइल खोलें। सामान्य रूप से शुरू होने पर Rust संस्करण पैकेज के निजी क्षेत्र में फ़ाइलें नहीं खोजता। दोनों जगह JSON होने पर वह अपडेट के समय के हिसाब से एक फ़ाइल नहीं चुनता और उन्हें अपने आप मिलाता भी नहीं है। सेटिंग्स की जगह बदलने का कोई कमांड लाइन आर्ग्युमेंट नहीं है। फ़ोल्डर को शुरुआती आर्ग्युमेंट में देने से वही जगह खुलती है। सत्र की जाँच के लिए बिना आर्ग्युमेंट के ऐप नए सिरे से शुरू करें।

<a name="migration"></a>

### साझा करना और एक बार डेटा ले जाना

- **साझा करने** के लिए असली फ़ाइल और लॉक के लिए इस्तेमाल होने वाला पाथ दोनों एक जैसे रखें। संगतता के लिए अपडेट किए गए दोनों संस्करण हर फ़ाइल के लिए नाम वाला Mutex इस्तेमाल करते हैं। पैकेज के अंदर के तार्किक पाथ और बाहर से दिए गए रीडायरेक्ट किए गए पाथ के लॉक नाम अलग होते हैं। पहले जारी हुए संस्करण सहेजते समय साझा लॉक और सिर्फ़ बदलाव सहेजने की व्यवस्था का पालन करें, इसकी गारंटी नहीं है। दोनों संस्करणों से एक साथ न लिखें। संस्करण बदलने से पहले दूसरे को पूरी तरह बंद करें, भले ही WPF या पुराना Rust संस्करण ट्रे में प्रतीक्षा कर रहा हो। खुली हुई स्क्रीन पर किए गए बदलाव दूसरे संस्करण में तुरंत दिखने की गारंटी नहीं है।
- **एक बार डेटा ले जाने** के लिए दोनों संस्करण बंद करके स्रोत और गंतव्य का बैकअप लें। निजी क्षेत्र और सामान्य जगह की हर फ़ाइल का मिलान करें। चुनी हुई JSON फ़ाइलों की कॉपी अलग, खाली डायरेक्टरी में रखें। Rust की ज़रूरी सहायक सेटिंग्स सुरक्षित रखें और एनवायरनमेंट वेरिएबल केवल शुरू किए जाने वाले प्रोसेस के लिए सेट करें। Store संस्करण की मूल फ़ाइलों का पाथ सीधे देने पर Rust बंद होते समय उन्हीं में बदलाव लिखेगा। पूरे उपयोगकर्ता खाते के एनवायरनमेंट वेरिएबल न बदलें। StoreProfile उपयोगकर्ता के चुने हुए नाम का एक उदाहरण है। इसका कोई विशेष अर्थ नहीं है।
- सत्र की जाँच में विभाजित दृश्य चालू है या नहीं, दोनों ओर टैब का क्रम, चयन, लॉक और समूह आईडी एक साथ जाँचें। पसंदीदा आइटम और इतिहास का मिलान अलग-अलग करें। सामान्य रूप से बंद होने और दोबारा शुरू होने की पुष्टि तक बैकअप रखें। टैग और हर जगह की कॉलम चौड़ाई वाले डेटाबेस JSON के साथ नहीं ले जाए जाते।

भविष्य में दोनों संस्करण एक MSIX पैकेज में देने पर एक ही पैकेज आईडी और वर्चुअलाइज़ेशन सेटिंग्स से दोनों में पढ़ना और लिखना जाँचें। अपडेट से पहले और बाद की असली फ़ाइलें भी जाँचें। सहेजने की जगह बदलने पर संभावित स्रोत तभी खोजें जब उपयोगकर्ता डेटा ले जाने का विकल्प चुने। दोनों जगह डेटा मिले तो सारांश दिखाकर उपयोगकर्ता से जगह चुनने को कहें। अलग क्षेत्र में जाँच के बाद ही नई जगह अपनाएँ और विफलता पर वापस लौटने की सुविधा रखें।

<a name="format"></a>

## फ़ॉर्मैट और पढ़ने के नियम

साझा डेटा की डिफ़ॉल्ट जगह `%LOCALAPPDATA%\FastExplorer` है। जाँच के लिए दोनों प्रोसेस में `FAST_EXPLORER_SETTINGS_DIR` का मान एक ही पूरा पाथ रखें। सापेक्ष पाथ अस्वीकार होते हैं। मौजूदा WPF की `window_settings.json` UTF-8 में एक JSON ऑब्जेक्ट है। कुंजियों में बड़े और छोटे अक्षर अलग माने जाते हैं। संस्करण संख्या न जोड़ें। पढ़ते समय BOM, टिप्पणियाँ और अंत में अतिरिक्त कॉमा स्वीकार हैं। तारीख और समय का प्रदर्शन फ़ॉर्मैट एक enum मान है। इतिहास में समय UTC ticks में रहता है। पाथ के लिए Windows की स्ट्रिंग को JSON के अनुसार एस्केप करें। छूटी हुई जानकारी भरने के लिए मौजूदा WPF की सिस्टम सेटिंग्स या उपयोगकर्ता की असली फ़ाइलें न खँगालें।

Rust, `%LOCALAPPDATA%\FastExplorer.Rust` में preferences-v1, library-v1, columns-v1 और session-v1 की txt फ़ाइलें स्थानीय सहायक डेटा के रूप में रखता है। साझा सेटिंग्स में स्पष्ट रूप से दिए गए मानों को प्राथमिकता मिलती है। दोबारा सहेजते समय असमर्थित मौजूदा फ़ील्ड और भविष्य के enum मानों के मूल नोड जस के तस रहते हैं। अज्ञात मान और यूआई के डिफ़ॉल्ट मान में अंतर करने के लिए लोड होने पर यूआई में दिखे मानों की तुलना संपादन के बाद के मानों से होती है। खाली जगह, प्रॉपर्टी के क्रम या टिप्पणियों के सुरक्षित रहने की गारंटी नहीं है। एक ही कुंजी कई बार रखने वाला JSON समर्थित नहीं है।

साइड मेनू खुला है या बंद, यह `IsNavigationPaneOpen` से साझा होता है। WPF में खुले मेनू की चौड़ाई `OpenPaneLength="250"` पर तय है। इसलिए Rust खुले मेनू की सिर्फ़ चौड़ाई `preferences-v1.txt` के `sidebar_width` में सहेजता है। वर्टिकल टैब की चौड़ाई के लिए अब भी बाईं और दाईं ओर अलग-अलग `LeftSideTabWidth` और `RightSideTabWidth` इस्तेमाल होते हैं।

<a name="properties"></a>

## WPF की प्रॉपर्टी

तालिका के डिफ़ॉल्ट मान WPF में WindowSettings बनाते समय के मान हैं। सभी प्रॉपर्टी वैकल्पिक हैं। नई फ़ाइल लिखते समय null केवल उन फ़ील्ड के लिए लिखा जाता है जिन्हें स्पष्ट रूप से nullable कहा गया है। टैब के ऐरे का क्रम और समूह आईडी समझने के लिए [सत्र](session-schema.hi.md) देखें।

|कुंजी|प्रकार और डिफ़ॉल्ट मान|Rust में अर्थ|
|---|---|---|
|Width, Height, Left, Top|double 1100, 650, "NaN", "NaN"|बहाल करने की जगह और आकार। जो मान संख्या नहीं है वह स्ट्रिंग में रहता है।|
|State|int 0|0 सामान्य, 2 अधिकतम। छोटी की गई विंडो को सामान्य स्थिति में लौटाएँ।|
|SettingsWindowPlacement|object? null|सेटिंग्स संवाद की जगह दोनों संस्करण अलग-अलग सँभालते हैं। WPF का मान सुरक्षित रहता है।|
|ShowWindowBorder|bool true|कई विंडो के बॉर्डर|
|Theme|string System|System, Light, Dark|
|ThemeColorName, ThemeColorCode, ThemeSecondaryColorCode, ThemeThirdColorCode|string? null|रंग का नाम, मुख्य रंग, बार का रंग और उभारने वाला रंग। प्रीसेट और अलग-अलग RGB मान दोनों समर्थित हैं।|
|TabPaths, LeftPaneTabPaths, RightPaneTabPaths|string[] खाली|टैब का क्रम|
|TabLocks, LeftPaneTabLocks, RightPaneTabLocks|bool[] खाली|लॉक|
|TabGroupIds, LeftPaneTabGroupIds, RightPaneTabGroupIds|(string/null)[] खाली|टैब किस समूह में है|
|TabGroups, LeftPaneTabGroups, RightPaneTabGroups|object[] खाली|समूहों का क्रम|
|SelectedTabIndex, SelectedLeftPaneTabIndex, SelectedRightPaneTabIndex|int 0|चुना हुआ टैब|
|IsSplitPaneEnabled|bool false|बाएँ और दाएँ फलक में विभाजन|
|LeftSideTabWidth, RightSideTabWidth|double 180|वर्टिकल टैब की चौड़ाई|
|LeftSideTabVerticalOffset, RightSideTabVerticalOffset|double 0|वर्टिकल टैब की स्क्रॉल स्थिति|
|DisplayDensity|string Standard|Compact, Standard, Comfortable। पुराने पूर्णांक 0, 1, 2 भी पढ़े जाते हैं।|
|SideTabInsertionPosition|int 0|अंत में 0, चुने गए टैब के ठीक बाद 1|
|FolderSortMode|int 0|फ़ोल्डर हमेशा पहले 0, Explorer का क्रम 1|
|TabDisplayMode|int 0|ऊपर 0, किनारे पर वर्टिकल टैब 1|
|ShowHorizontalGridLines, ShowVerticalGridLines|bool false|ग्रिड की रेखाएँ|
|KeepRunningInBackground|bool false|[केवल WPF के लिए तेज़ी से दोबारा शुरू करना](resident-process.hi.md)। Rust इसे अपनी सेटिंग्स या सहेजे जाने वाले बदलावों में शामिल नहीं करता। true, false या कुंजी का न होना जस का तस रहता है।|
|IsTouchpadHistorySwipeEnabled|bool false|स्वाइप|
|BackgroundTabRefreshMode, BackgroundTabRefreshThreshold|int 1, 5|हमेशा 0, बहुत से टैब होने पर 1, बंद 2। सीमा 2 से 100 तक।|
|BackgroundImagePath, BackgroundImageOpacity|string? null, double 1|पाथ और अपारदर्शिता। Rust अपारदर्शिता के दशमलव मान भी सुरक्षित रखता है, जैसे 0.125।|
|BackgroundImageStretch|string FitToWindow|FitToWindow, Fill, None, HalfSize, Tile|
|BackgroundImageVerticalAlignment, BackgroundImageHorizontalAlignment|string Center|दोनों अक्षों पर Start (ऊपर या बाएँ), Center (बीच में), End (नीचे या दाएँ)। नीचे दाएँ के लिए दोनों End। पुराने Rust संस्करण के Top/Bottom और Left/Right भी पढ़े जा सकते हैं।|
|LanguageCode|string ja-JP|भाषा कोड। भाषा बदलने तक अज्ञात मान सुरक्षित रहते हैं।|
|ContextMenuType|int 2|केवल WPF। UseFastExplorerContextMenu पर JsonIgnore लगा है।|
|ContextMenuFavorites|string[] खाली|समर्थित BuiltIn पहचानकर्ता। असमर्थित पहचानकर्ता सुरक्षित रहते हैं।|
|ShowLegacyContextMenu|bool true|पारंपरिक मेनू दिखाना|
|DateFormat|int 0|App 0, System 1, Universal 2|
|QuickAccessRecentFoldersMaxCount|int 10|WPF में तय संख्या का इस्तेमाल|
|QuickAccessFolderUsages, QuickAccessRecentFolderPaths|object[], string[] खाली|इतिहास और पुराने फ़ॉर्मैट के पाथ|
|IsNetworkPlacesWidgetEnabled, IsQuickAccessWidgetEnabled, IsRecentFilesWidgetEnabled|bool true|होम के अलग-अलग हिस्से|
|IsCommandBarVisible, IsRowSelectionFirstColumnOnly|bool false|कमांड बार और चयन का दायरा|
|DetailsColumns|object[] खाली|Id:string, Width:double, DisplayIndex:int, IsVisible:bool। साझा कॉलम Name, Size, Extension, LastModified, CloudStatus और TagsText हैं। FullPath टैग वाले दृश्य पर और OriginalPath और DeletedDate रीसायकल बिन के दृश्य पर लागू होते हैं। बनने की तारीख और समय केवल Rust में हैं।|
|IsNavigationPaneOpen, IsPaneToggleOnEmptySpaceEnabled|bool true, false|नेविगेशन फलक खोलना और बंद करना|

सामान्य विंडो सेटिंग्स में कंप्रेशन फ़ॉर्मैट, एक्सटेंशन छिपाने, छिपी फ़ाइलों और Windows साइन इन पर ऐप शुरू करने के पंजीकरण की अलग कुंजियाँ नहीं हैं। अपरिभाषित कुंजियाँ न बनाएँ। कॉलम की चौड़ाई के लिए Rust पहले उस फ़ोल्डर के डेटाबेस में सहेजी चौड़ाई, फिर साझा DetailsColumns.Width और अंत में कॉलम का डिफ़ॉल्ट मान लेता है।

स्थिति कॉलम केवल OneDrive में दिखता है। नई सेटिंग्स, कॉलम रीसेट, पुराने पाँच कॉलम वाले फ़ॉर्मैट या CloudStatus की जगह के बिना WPF सेटिंग्स में इसे नाम के ठीक बाद रखें। स्पष्ट रूप से दिए गए DisplayIndex और Rust के सात कॉलम वाले फ़ॉर्मैट में सहेजे क्रम का पालन करें, भले ही वे पुराने डिफ़ॉल्ट क्रम से मेल खाते हों। साझा सेटिंग्स में दिया गया क्रम प्राथमिकता लेता है। columns-v1.txt में कॉलम की चौड़ाइयों का क्रम तय है और प्रदर्शन क्रम से अलग है। इसे न बदलें।

<a name="save"></a>

## सहेजने का प्रोटोकॉल

1. हर फ़ाइल के लिए उसके पूरे पाथ को .NET के Path.GetFullPath और ToUpperInvariant के बराबर प्रक्रिया से बदलकर UTF-8 बाइट में एन्कोड करें। इन बाइट का SHA-256 बड़े अक्षरों के 64 हेक्साडेसिमल अंकों में `Local\FastExplorer.SettingsWrite.` के बाद जोड़ें। नाम में एक्सटेंशन भी शामिल करें। छोटे पाथ को मौजूदा पैरेंट फ़ोल्डर तक लंबे नामों में बदलें। सिंबॉलिक लिंक के लक्ष्य तक न जाएँ।
2. Mutex का स्वामित्व पाने की समय सीमा 2 सेकंड है। छोड़े गए Mutex का स्वामित्व मिलना सफलता मानें और [Windows में प्रतीक्षा के नतीजों](https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject) के अनुसार नवीनतम फ़ाइल हमेशा दोबारा पढ़ें। जिस थ्रेड को Mutex मिला था उसी पर finally या Drop से उसे छोड़ें। Rust सेटिंग्स थ्रेड पर सहेजता है। WPF ऐप स्नैपशॉट बनाकर क्रमबद्ध बैकग्राउंड कतार में सहेजता है। WPF ऐप के बाहर से सेवा इस्तेमाल करने पर सिंक्रोनस तरीके से सहेजें। बंद होते समय बाकी काम पूरे होने का इंतज़ार करें।
3. नवीनतम JSON में केवल बदले हुए फ़ील्ड लागू करें। अंदर के फ़ील्ड के लिए मौजूदा नोड को आधार बनाएँ। समूह और कॉलम का मिलान Id से करें। एक ही सेटिंग के लिए आख़िरी बार सहेजा गया बदलाव लागू होता है। इतिहास में हर Path के लिए AccessCount की बढ़ोतरी और LastAccessedUtcTicks का सबसे बड़ा मान लागू करें। Rust में फ़ोल्डर खोलने की गिनती लॉक के भीतर सीधे बढ़ती है।
4. उसी डायरेक्टरी में अनूठे नाम वाली अस्थायी फ़ाइल में लिखकर डेटा फ़्लश करें। नई फ़ाइल के लिए WPF में Move और मौजूदा फ़ाइल के लिए Replace इस्तेमाल करें। Rust में Windows के rename से फ़ाइल बदलें। केवल शेयरिंग या लॉक के उल्लंघन पर 10, 30 और 60 मिलीसेकंड बाद फिर कोशिश करें। बची हुई tmp फ़ाइल को मुख्य फ़ाइल की तरह न पढ़ें।
5. JSON ख़राब हो तो Rust से उसे ओवरराइट न करें। WPF में ख़राब फ़ाइल को अलग रखते समय लॉक के भीतर फिर से जाँचकर .bak में सहेजें। बैकअप न बन सके तो मूल फ़ाइल में सहेजने से इनकार करें। अज्ञात प्रकार, दोहराई गई कुंजी या गैर-Unicode पाथ मिलने पर अपने आप सुधारने के बजाय जाँच करें।

<a name="favorites"></a>

## पसंदीदा आइटम

`favorites.json` एक ऐरे है। Id एक GUID स्ट्रिंग है। Name और Path स्ट्रिंग हैं, NameResourceKey वैकल्पिक स्ट्रिंग है और IsPinned एक bool है जिसका डिफ़ॉल्ट मान true है। हर फ़ाइल पर नाम वाले Mutex के वही नियम लागू करें। Rust केवल उन पूरे पाथ के रिकॉर्ड अपडेट करता या हटाता है जिन पर कार्रवाई की गई है। WPF सहेजते समय Id और पाथ से अपडेट का मिलान करता है। Shell के सभी वर्चुअल आइटम और स्थानीयकरण कुंजियाँ Rust से संपादित नहीं की जा सकतीं।
