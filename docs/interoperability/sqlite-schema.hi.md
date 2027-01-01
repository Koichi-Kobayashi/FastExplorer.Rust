# SQLite v1

<p align="center">
  <a href="sqlite-schema.md">日本語</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.en.md">English</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.es.md">Español</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="sqlite-schema.ko.md">한국어</a> &nbsp;·&nbsp;
  <strong>हिन्दी</strong>
</p>

[README](../../README.hi.md) · [साझा डेटा का विनिर्देश](README.hi.md)

एक ही डेटा डायरेक्टरी में दो फ़ाइलें रखें। इन बदलावों के तहत रनटाइम पर रिपॉज़िटरी की मूल डायरेक्टरी वाली FastExplorer.sqlite3 का इस्तेमाल नहीं होता। नीचे दी गई SQL को WPF के शुरुआती सेटअप के कोड से लिया गया है। Rust में इसे include_str! से शामिल करके चलाया जाता है। बदलाव करते समय दोनों भाषाओं से डेटाबेस बनाकर टेबल, कॉलम, इंडेक्स और फ़ॉरेन की का मिलान करें।

- [data-v1.sql](data-v1.sql) में data.db का DDL और पहली बार जोड़े जाने वाले पाँच सिस्टम टैग हैं। meta में schema_version=1, app_name=FastExplorer, app_version=1.0.0 और created_utc अलग से दर्ज करें। WPF में schema_version का मान TEXT में "1" है। user_version का इस्तेमाल नहीं होता। Rust के पुराने टैग आयात हो चुके हैं या नहीं, इसका संकेत meta में rust_tags_v1 है।
- [widths-v1.sql](widths-v1.sql) folder_column_widths.db के लिए है। folder और column_id मिलकर प्राइमरी की बनाते हैं। चौड़ाई REAL में और modified और accessed UTC ticks में हैं। WPF में सीमा 10,000 फ़ोल्डर है। Rust सेटिंग्स की पहली सूचना के बाद डेटा पढ़ता है और केवल ज्ञात कॉलम अपडेट करता है। सामान्य ड्राइव पाथ और UNC शामिल हैं। एनवायरनमेंट वेरिएबल के विस्तार और पाथ के वैकल्पिक नामों में WPF से पूरे मिलान की पुष्टि बाकी है।

## डेटा का अर्थ

|विषय|नियम|
|---|---|
|tag_keys|INTEGER प्रकार का tag_key_id, UNIQUE वाली key और दिखने वाला नाम अलग-अलग हैं। रंग #RRGGBB में, क्रम पूर्णांक में और is_system का मान 0 या 1 होता है। सिस्टम टैग और इस्तेमाल हो रहे टैग हटाने से इनकार करें।|
|tags|tag_key_id का संदर्भ देता है। केवल वे पंक्तियाँ साझा टैग हैं जिनमें owner का मान SQL NULL है। किसी स्वामी से जुड़े संबंध एक साथ न हटाएँ।|
|tag_assignments|path और tag_id मिलकर प्राइमरी की बनाते हैं। टैग लगाने का समय CURRENT_TIMESTAMP के UTC रूप में है। टैग का नाम बदलने पर यह समय न बदलें।|
|folder_stats, keyword_rules, move_penalties|मौजूदा कॉलम, डेटा और पाबंदियाँ बनाए रखें। Rust में आँकड़ों से सीखने की प्रक्रिया इस विनिर्देश के दायरे से बाहर है।|
|तारीख और समय|meta.created_utc का फ़ॉर्मैट UTC राउंड-ट्रिप है। मौजूदा टैग में created_utc और assigned_utc SQLite की UTC स्ट्रिंग हैं।|
|मिलान|DDL की कुंजियों के लिए डिफ़ॉल्ट BINARY है। जिस SQL में ज़रूरत हो उसके कनेक्शन पर WINDOWS_PATH और ORDINAL_NOCASE पंजीकृत करें। C# में OrdinalIgnoreCase और Rust में CompareStringOrdinal इस्तेमाल करें। अलग-अलग ऑपरेटिंग सिस्टम पर बड़े और छोटे अक्षरों के रूपांतरण के विशेष मामलों की जाँच बाकी है।|
|enum और GUID|v1 के SQL कॉलम में इनके लिए कोई ख़ास रूप तय नहीं है। प्रोसेस के अंदर के enum मानों के लिए अपने पूर्णांक न जोड़ें।|

फ़ॉरेन की और इंडेक्स के लिए SQL देखें। v1 में ट्रिगर, व्यू, FTS वर्चुअल टेबल या अपनी CHECK पाबंदियाँ नहीं हैं। SQLite एक्सटेंशन लोड करना भी अनिवार्य नहीं है। Rust के पुराने tags-v1.txt को जस का तस रखें। नामों का मिलान करके टैग और उनके संबंध सिर्फ़ एक बार आयात करें। एक ही नाम के टैग में रंग जैसी जानकारी का टकराव हो तो मौजूदा डेटाबेस का मान प्राथमिकता पाता है।
