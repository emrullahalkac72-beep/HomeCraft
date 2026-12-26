# Sürüm notları

## 1.33.2 — Emrullah ALKAÇ
- Gerçekçi önizleme koyu arayüz temasında gece gökyüzü ve neredeyse sıfır ışıkla çiziliyordu; artık tema ne olursa olsun gündüz ışığıyla çiziliyor.

## 1.33.1 — Emrullah ALKAÇ
- Gerçekçi önizleme belirgin biçimde aydınlatıldı: daha güçlü ortam ışığı, iç mekânda daha az kararma, daha yüksek temel pozlama.

## 1.33.0 — Emrullah ALKAÇ
- Yeni çatı biçimleri: tek eğimli, mansard, tonoz (yuvarlak), kubbe, testere dişi (AVM/fabrika); 3B görünümde ve 3B modellemeye aktarımda.
- Yeni merdiven türleri: L tipi, U tipi (sahanlıklı), sarmal (spiral), yürüyen merdiven, rampa.

## 1.32.0 — Emrullah ALKAÇ
- Ağ düzenleme: yeni "Ağ araçları" grubu — yakın köşeleri birleştir (Merge by distance), normalleri dışa çevir, delikleri doldur, yüzü deldir (Poke), üçgenle, köşeleri yumuşat, düzleştir, küreselleştir, kalınlaştır/incelt (Shrink/Fatten).
- Seçimi büyüt / küçült (köşe, kenar ve yüz kipinde).

## 1.31.2 — Emrullah ALKAÇ
- 3B Modelleme sağ paneli tek sütunlu düzene alındı: her düğme ikon + kısa yazı. Panelin üstündeki "Yalnız ikon" düğmesi yazıları gizler (açıklamalar fare ipucunda; bölümler ikonla açılıp kapanır).

## 1.31.0 — Emrullah ALKAÇ
- 3B Modelleme / ağ düzenleme: **Normal boyunca çıkar** (seçili her yüz kendi normali boyunca, birbirinden bağımsız çıkar).
- **Kenar pahı (Bevel)**: genişlik + bölüm sayısı (segment); 1 = düz, 2+ = yuvarlatılmış pah. Artık 4 ve daha çok yüzlü köşelere bağlı kenarlar da pahlanır.
- **Kenar kaydır (Edge Slide)** ve **Köşe kaydır (Vertex Slide)**: seçili kenar halkası/köşeler komşu kenarlar boyunca kaydırılır (oran ± ile yön seçilir).
- **Multires**: ağa yumuşatma seviyeleri ekle, her seviyede köşe ayrıntısı düzenle; alt seviyeye dönünce ayrıntı korunur, alt seviye düzenlemesi üst seviyelere yansır. Seviye ayrıntısını sil, üst seviyeleri sil, Uygula (kalıcı ağ).
- Yumuşatma (Subdivision Surface) artık deterministik köşe sırası üretir.

## 1.30.0 — Emrullah ALKAÇ
- 3B Modelleme: nesne yakalama ile taşıma. Cisim sürüklenirken veya ok tutamağıyla taşınırken köşe ve kenar ortaları diğer cisimlerinkine yapışır (turuncu işaret; Alt geçici kapatır; panelden açılıp kapanır). Ok tutamağında yalnız eksen yönünde yakalanır.
- Kesit düzlemi artık kesit yüzeyini kapatır (içi boş cisimlerde boşluklar korunur); kesit yüzeyi seçme ve ölçümde yakalanabilir.

## 1.29.0 — Emrullah ALKAÇ
- 3B Modelleme CAD ek özellikleri (sol panel "Ölçüm, kesit ve bilgi", araç çubuğunda ölçü simgesi):
  - Ölçüm aracı: köşe / kenar ortası / yüzey / zemin yakalamalı mesafe (ΔX ΔY ΔZ ile) ve 3 nokta açı ölçümü; ölçümler ekranda kalır, tek tek silinir.
  - Kesit düzlemi: X/Y/Z ekseninde konumu ve yönü ayarlanır; cisimler ve kenar çizgileri düzlemde kırpılır.
  - Seçim bilgisi: yüzey alanı, hacim, yoğunluğa göre ağırlık, sınır kutusu ve merkez.

## 1.28.3 — Emrullah ALKAÇ
- 3B Modelleme araç çubuğu: yatay kaydırma kaldırıldı; simgeler pencere genişliğine göre tek veya iki şeride otomatik dizilir.

## 1.28.2 — Emrullah ALKAÇ
- 3B Modelleme araç çubuğu: iki-üç satırlık düğme yığını tek şeritte yalnız simgelerle toplandı (ad ve kısayol simgenin üstüne gelince görünür); sığmazsa yatay kayar. Izgara düzlemleri YZ/XZ/XY kısa etiketlerle, ızgara rengi simge menüsüyle.

## 1.28.1 — Emrullah ALKAÇ
- Izgara: 3B Modellemede ızgara artık hareket ederken veya cisimlerin arkasında kalınca kaybolmaz; gizli kalan kısım soluk (x-ışını) çizilir.
- Izgara rengi ve görünürlüğü ayarlanabilir (Görünüm menüsü ve 3B Modelleme araç çubuğu → "Izgara rengi"); 2B planda da geçerlidir ve projeyle kaydedilir.

## 1.28.0 — Emrullah ALKAÇ
- Yeni: Eevee benzeri "Gerçekçi önizleme" (src/preview.rs). 3B Model ve 3B Modelleme görünümlerinde açılır: güneş gölgesi (gölge haritası), ekran uzayı ortam tıkanması, gökyüzü ışığı ve Fresnel yansıması, parlaklık, cam, hafif sis, filmik ton eşleme ve kenar yumuşatma. Güneş yönü/yüksekliği, gölge, AO, yansıma ve pozlama ayarlanır; "Görseli kaydet" de bu kipte yüksek çözünürlükle çıkar. Çok işlemcili yazılım çizicidir.

## 1.27.0 — Emrullah ALKAÇ
- Yeni modül: Tesisat elemanları (elektrik, su, klima, doğalgaz — 15 eleman: priz, anahtar, tavan armatürü, sigorta panosu, musluk/batarya, su sayacı, termosifon, su vanası, split klima iç/dış ünite, menfez, doğalgaz sayacı, kombi, petek, doğalgaz vanası).
- 2B Kütüphane'de dört yeni grup; elemanlar en yakın duvarın yüzüne oturur, duvara dönük yerleşir; özelliklerde "Zeminden yükseklik" ayarlanır.
- 3B modelde elemanlar gerçek montaj yüksekliğinde görünür; evi modele aktarırken ayrı cisim olur.
- 3B Modelleme: "Tesisat elemanı ekle" bölümüyle elemanlar doğrudan düzenlenebilir cisim olarak eklenir.

## 1.26.0 — Emrullah ALKAÇ
- 2B plan: yeni "Açı ölçüsü" aracı (kısayol G). Tepe noktası, iki kolun ucu ve yay yeri tıklanır; yay ve derece yazısı çizilir (kapı açılma açısı vb.). Seçilebilir, taşınır, kopyalanır, aynalanır, özelliklerde yay yarıçapı değiştirilir; SVG/PDF/DXF çıktısında yer alır.

## 1.25.1 — Emrullah ALKAÇ
- SVG/PDF/DXF dışa aktarma: çok bloklu (küçük ölçekli) sayfalarda oda adı, alan, ölçü yazıları ve kapı/pencere kodları artık odaya/ölçü aralığına sığacak şekilde küçültülüyor, okunmayacak kadar küçükse atılıyor; yazı ofsetleri ve zincir ölçü uzaklıkları ölçekle birlikte ayarlanıyor.

## 1.25.0 — Emrullah ALKAÇ
- 2B çizim: çizgi, kare/dikdörtgen, çokgen ve çember çizildikten sonra düzenlenebilir. Seçili şekilde köşe (kare tutamaç), kenar ortası (baklava tutamaç) ve çember yarıçapı tutamakları sürüklenir: çizgi uçları uzar/kısalır (Shift: yatay/dikey), dikdörtgen köşeden iki yönde, kenardan tek yönde genişler ve dik kalır, çokgen köşe/kenar taşınır, çember yarıçapı değişir. Ölçüler ekranda görünür; çizgi ortası çizgiyi taşır.
- Özellikler panelinde sayısal düzenleme: çizgi boy/açı, çember yarıçapı, dikdörtgen genişlik/yükseklik.
- "Ölçekle (genişlet / küçült)": seçimi merkezi çevresinde katsayıyla ölçekler (şekil, duvar, ölçü; mobilya konumu).

## 1.24.1 — Emrullah ALKAÇ
- 3B Modelleme sağ paneli yeniden düzenlendi: katlanabilir gruplar (Boyutlar, Konum/döndürme/ölçek, Malzeme, İşlemler, Konumlandır ve hizala, Boolean, Parçalara böl, Dizi). Ağ düzenlemede: Seçilen öğe işlemleri, Orantılı düzenleme, Spin, Cisim değiştiricileri, Sayısal dönüşüm, Yüz malzemesi. Açık/kapalı durum hatırlanır.

## 1.24.0 — Emrullah ALKAÇ
- 3B Modelleme (Windows): her eksene kendi ızgarası eklendi: XY (üst-alt/zemin), XZ (ön-arka), YZ (sol-sağ); araç çubuğundan ayrı ayrı açılıp kapatılır. Ön/Arka/Sağ/Sol/Üst/Alt ortografik görünümlerde bakılan düzlemin ızgarası kendiliğinden görünür.

## 1.23.1 — Emrullah ALKAÇ
- Düzeltme (3B Modelleme, Windows): kamera/fare ile hareket ederken zemin ızgarasının kaybolması giderildi (derinlik testi ufuk yakınında ve sürüklerken çizgileri siliyordu; artık eğime duyarlı ve parça parça test ediliyor).
- Izgara için kamera ve sürükleme regresyon testleri eklendi.

## 1.23.0 — Emrullah ALKAÇ
- Modelleme (yalnızca Windows): orantılı düzenleme (O; etki yarıçapı, yumuşak düşüş), kenar halkası seçimi (Alt+tık) ve kenar kesiti (Ctrl+Alt+tık), köprü kurma (Bridge; iki yüz grubu veya iki açık kenar halkası), Spin (seçili yüzleri eksen çevresinde döndürerek yüzey/kapalı cisim oluşturma).

## 1.22.0 — Emrullah ALKAÇ
- Modelleme (yalnızca Windows): Blender benzeri ileri ağ araçları.
  - Kenar pahı (Bevel, Alt+B), döngü kesme (Loop Cut, Alt+R; kesit sayısı ayarlı).
  - Yumuşatma (Subdivision Surface / Catmull-Clark, Alt+W), kalınlaştırma (Solidify, Alt+T).
  - Aynalama (X/Y/Z, ±): ayna kopyası eklenir, düzlemdeki köşeler kaynaşır, iç duvar silinir.
  - Tüm komutlar kısayol düzenleyicisinde, ipuçlarında ve sağ tık menüsünde.

## 1.21.0 — Emrullah ALKAÇ
- iOS/iPadOS için web (WebAssembly) sürümü: Safari'de çalışır, "Ana ekrana ekle" ile uygulama gibi kurulur (PWA, çevrimdışı önbellek).
- Dokunmatik destek: iki parmakla yakınlaştırma/kaydırma (plan, 3B Model, Modelleme), uzun basma ile sağ tık menüsü.
- Küçük ekranlarda arayüz otomatik ölçeklenir.
- Dosya aç/kaydet/dışa aktar tarayıcı üzerinden (indirme ve dosya seçici); yapay zekâ asistanı web sürümünde kapalıdır.
- Platform katmanı (src/platform.rs) eklendi.

## 1.20.0 — Emrullah ALKAÇ

- Sağ tık menüleri: 2B Plan, 3B Model ve 3B Modelleme görünümlerinin her birinde fare sağ tuşu o modülün bütün işlevlerini açar. Plan: düzenleme (geri al, kopyala, yapıştır, çoğalt, döndür, sil, seç), tüm çizim araçları, kapı/pencere, mobilya ve dış çevre, şekil işlemleri, plan işlemleri, paneller, dosya ve görünüm. 3B Model: görünüm kipleri, katmanlar, kat/çatı/duvar yüksekliği, boya, görsel kaydetme. 3B Modelleme: bütün komut grupları kısayollarıyla (ağ düzenleme komutları düzenleme kipinde). Sağ tık, altındaki nesneyi seçer. Çizim sürerken sağ tık eskisi gibi çizimi bitirir/iptal eder.

## 1.19.0 — Emrullah ALKAÇ

- Dış çevre elemanları: Kütüphane panelinde yeni "Dış çevre" grubu — parke taşı alanı, araba park yeri, kamelya, ağaç, havuz, çim alan, bahçe bankı. Her biri 2B planda sembolüyle, 3B modelde hacmiyle görünür; boyutu ve dönüşü Özellikler panelinden değiştirilir, kopyalanır, taşınır, geri alınır. Zemin kaplamaları üst üste/altta çizilir; park yerindeki araba kaplama kalınlığı kadar yükselir.
- Site duvarı: Duvar aracında yeni "Site duvarı (bahçe)" türü (1,8 m yüksekliğinde, 20 cm). Oda oluşturmaz, bina duvarlarına birleşmez, taşıyıcı sistem hesabına katılmaz; üzerine kapı (bahçe kapısı) konabilir.
- Metraj/maliyet: site duvarı (m), parke taşı, çim, havuz, kamelya ve ağaç "Dış çevre" grubunda hesaplanır.

## 1.18.0 — Emrullah ALKAÇ

- Plan oluşturucu: birden fazla balkon. Balkon seçeneğinin yanındaki adet alanıyla (1–4) müstakil evde ve apartman dairelerinde her daire için balkon sayısı verilebilir; her balkon ayrı cepheye/odaya yerleşir ve kendi kapısı açılır. Asistan ("2 balkon", "bir balkon daha") ve yapay zekâ girdisi de balkon sayısını anlar.

## 1.17.0 — Emrullah ALKAÇ

- 3B Modelleme: cisimlerin yüzeylerine renk/doku verilebilir. Tüm cisim için "Malzeme / doku" paneli; ağ düzenlemede seçili yüzlere ayrı "Yüz malzemesi". Doku, 3B görünümde ve evle birlikte çizilen sahnede görünür; yüz malzemeleri çıkarma, bölme vb. işlemlerden sonra korunur.
- Ağ düzenleme: Kenar çıkar (Alt+E) — seçili kenarları komşu yüz normali yönünde çıkarıp kanat yüzü ekler. Köşe çıkar (Alt+V) — köşeyi sivri uca çevirir (negatif mesafe çukur). Mesafe, yüz çıkarmadaki alanla aynıdır.

## 1.16.1 — Emrullah ALKAÇ

- 3B Modelleme: çizimden yükseltilen cisimlerde kapak ve duvarlar artık üçgen yelpaze yerine **tek çokgen yüz** olarak gelir (ağ düzenlemeye girerken aynı düzlemdeki bitişik yüzler otomatik birleştirilir); yüz sayısı onlarca kat azalır.
- İçbükey (L, U vb.) şekiller için kulak kesme üçgenlemesi: kapaklar hem çizimde hem seçimde doğru çalışır.
- Ağ düzenleme panelinde **Düz yüzleri sadeleştir (Shift+Q)** — mevcut modellerdeki gereksiz yüzleri birleştirir.
- Çizimden yükseltmede **Çember kenar sayısı** ayarı (varsayılan 24, eskiden 48).

## 1.16.0 — Emrullah ALKAÇ

- 3B Modelleme / ağ düzenleme: **Yüzleri birleştir (Shift+J)** — bitişik, aynı düzlemdeki yüzleri tek yüzde birleştirir (Yüz: böl işleminin tersi).
- **Yüzü çizgiyle böl (Shift+K)** — tek yüz seçili iken yüzün üzerinde iki nokta tıklanır; yüz bu noktalardan geçen çizgi boyunca bölünür. Noktalar köşe ve kenar ortalarına yapışır; komşu yüzlerle ağ kapalı kalır.
- **Dairesel / açılı dizi** — dönme ekseni (X/Y/Z), merkez (orijin, seçim veya elle), toplam süpürme açısı (360° tam daire) ya da her kopya arası açı; kopyalar isteğe bağlı olarak kendi eksenlerinde de döner.

## 1.15.0 — Emrullah ALKAÇ

- Plan çizimi: yeni **Yuvarlat (J)**, **Pah (N)** ve **Köşe (I)** araçları. Çokgen/dikdörtgen köşesine tıklanır ya da iki çizgi/duvar korunacak taraflarından tıklanır; duvarlarda yuvarlatma gerçek yay duvar üretir. Yarıçap/pah ölçüsü şeritteki kutudan girilir.
- Seçili şekiller için **Şekil işlemleri** (sağ panel): Birleştir, Çıkar, Kesiştir (dikdörtgen, çokgen, çember), Parçala (çokgeni çizgilere böler), Kapat (uç uca çizgileri çokgene çevirir), Tüm köşeleri yuvarlat / pahla.
- Delikli sonuç doğuran işlemler açık bir hata mesajıyla reddedilir.

## 1.14.0 — Emrullah ALKAÇ

- 3B Modelleme: bütün düğmelerin üzerine fareyle gelince komutun adı, ne işe yaradığı ve güncel kısayolu (kullanıcı değiştirdiyse yenisi) gösterilir.

- 3B Modelleme: bütün işlevler (araçlar, cisim ekleme, düzen, hizalama, boolean/bölme, görünümler, ağ düzenleme işlemleri) için kısayol atandı; araç ipuçları güncel tuşu gösterir.
- Yeni "Modelleme kısayolları" düzenleyici penceresi (araç çubuğunda Kısayollar düğmesi veya Ctrl+K): arama, tuş yakalama, çakışmada otomatik devralma, komut başına Temizle/Varsayılan ve "Hepsini varsayılana döndür". Ayarlar kisayol3d.txt dosyasında saklanır.
- Modelleme görünümünde Ctrl+A, Ctrl+D, Del, Esc ve F da düzenlenebilir kısayol sistemine taşındı.

## 1.13.0 — Emrullah ALKAÇ

- Taşıyıcı sistem: Plan sekmesine "Taşıyıcı sistem" bölümü eklendi. Kullanıcı yalnız kolon, yalnız kiriş ya da kolon + kiriş seçer; boyutları (kolon genişlik/derinlik, kiriş genişlik/derinlik) ve en büyük açıklığı belirler; "Taşıyıcı sistemi oluştur" duvarlardan kolon ve kirişleri otomatik üretir (tüm bina veya yalnız etkin kat). "Kaldır" hepsini siler.
- Şeride Kolon (U) ve Kiriş (B) araçları eklendi: kolon tıklayarak yerleşir, kiriş iki uç tıklanarak (zincirleme) çizilir; ölçüler sağdaki Özellikler'de düzenlenir.
- Görünüm menüsüne Kolonlar ve Kirişler seçenekleri, 3B Model araç çubuğuna Kolon ve Kiriş kutuları eklendi; PDF/SVG/DXF çıktıları da bu seçimlere uyar.
- Proje dosyası taşıyıcı sistem ayarlarını saklar (eski dosyalar açılmaya devam eder).

## 1.12.3 — Emrullah ALKAÇ

- 3B Modelleme: ortografik görünümde uzaklaştırınca nesnelerin ve zeminin kaybolması giderildi (derinlik aralığı genişletildi).
- 3B Modelleme: perspektifte çok yakınlaşınca nesnelerin kırpılması giderildi (yakın düzlem ve en küçük uzaklık ayarlandı).
- Izgara yeniden yazıldı: kademeler arası geçiş sürekli (açılıp kapanma/titreme yok), görünen alanın tamamını kaplar, uzaklık ve piksel aralığına göre yumuşakça solar.
- Araç çubuğu dar pencerede yan yana kalır (metin sıkışması giderildi).

## 1.12.2 — Emrullah ALKAÇ

- 3B Modelleme: tüm araç çubuğu, sol/sağ panel ve ağ düzenleme düğmelerine simgeler eklendi (araçlar, görünümler, boolean, konumlandırma, köşe/kenar/yüz işlemleri, dışa aktarma).

## 1.12.1 — Emrullah ALKAÇ

- 3B Modelleme: ızgara sonsuz; kameraya göre her karede çizilir, yakınlaşınca incelir/kalınlaşır, uzakta solar. Nesneler ızgaranın önünü kapatır.

## 1.12.0 — Emrullah ALKAÇ

- Uygulamanın adı **HomeCraft** oldu (pencere başlığı, hakkında, raporlar, dosya bilgisi). Ayarlar ve otomatik yedek klasörü eski konumunda kaldı; mevcut ayarlarınız korunur.

## 1.11.1 — Emrullah ALKAÇ

- 3B Modelleme: ızgara artık tüm sahneyi kaplar (yakında 50 cm, uzaklaştıkça 1 m ve 5 m aralık).

## 1.11.0 — Emrullah ALKAÇ

- Dil seçeneği: **Türkçe / English**. Görünüm menüsü → “Dil / Language”. Seçim bir sonraki açılışta hatırlanır.
- Arayüzdeki tüm metinler (menüler, araç çubukları, paneller, raporlar, durum iletileri, ipuçları) görüntü katmanında çevrilir; dışa aktarılan PDF/SVG/DXF/PNG paftaları ve raporları da seçili dilde çıkar.
- Yapay zekâ asistanı İngilizce modda İngilizce yanıt verir.
- Bilinen sınır: kural tabanlı “Çevrimdışı komut” ayrıştırıcısı yalnız Türkçe komutları anlar. Kullanıcının yazdığı proje/oda adları olduğu gibi kalır.

## 1.10.0 — Emrullah ALKAÇ

- Ev 3B modellemeye aktarılır: duvarlar (kapı/pencere açıklıkları oyulmuş), döşemeler, kapı ve pencereler, mobilya/merdiven/kolon/kiriş ve çatı ayrı cisimler olur; hepsi taşınır, döndürülür, ağ olarak düzenlenir, boolean uygulanır, STL/OBJ'ye aktarılır. Yeniden aktarma öncekini değiştirir.
- Kenar çizgilerinde gizli çizgi ayıklama (arkada kalan kenarlar görünmez).

## 1.9.0 — Emrullah ALKAÇ

- 3B Modelleme: standart görünümler (Ön, Arka, Sol, Sağ, Üst, Alt, Perspektif), ortografik kamera, imlece yakınlaştırma, gerçek kaydırma, seçime odaklanma, yön göstergesi (eksene tıklayınca o yönden bakış).
- Taşı / Döndür / Ölçekle tutamaçları (Q W E R): eksen ve düzlem taşıma, halkalarla döndürme, eksen ve düzgün ölçekleme; ızgara yakalama açıkken adımlı.
- Ağ düzenleme (Enter): köşe, kenar, yüz seçimi (tıklama, Shift ile ekleme, kutu seçimi); yüz çıkarma, içeri ekleme, bölme, yön çevirme, silme; kenar bölme/büzme; köşe pahı, köşe birleştirme; seçimi sürükleyerek veya sayısal dönüştürme.
- Görüntü: tel kafes, kenar çizgileri, eksenler; hizalama, eşit dağıtma, zemine oturtma, merkeze alma, yalnız seçileni gösterme.

## 1.8.1 — Emrullah ALKAÇ

- Çok bloklu projelerde PDF raporu ve baskı önizlemesi: her blok (A, B, C…) kendi sayfasında, kendi ölçeğinde.

## 1.8.0 — Emrullah ALKAÇ

- Duvar, zemin ve dış cephe için renk ve doku; kendi resminizi doku olarak yükleme.
- 3B görünümde tıklayarak boyama (tek duvar, tüm oda, tüm kat, silgi); “Doku” görünüm seçeneği.
- Zemin ve duvar kaplama türleri artık 3B görünümde kendi dokularıyla gösterilir.

## 1.7.0 — Emrullah ALKAÇ

- 3B Modelleme modülü: kutu, silindir, koni, küre, halka, çizimden yükseltme; pah/yuvarlatma;
  boolean (birleştir, çıkar, kesiştir, ayır); parçalara bölme, dizi, aynalama; STL/OBJ dışa aktarma.
- Cisimler proje dosyasına kaydedilir ve 3B Model görünümünde evle birlikte gösterilir.
- Düzeltme: 3B Model görünümü evi aynalı gösteriyordu; yürümede sağ/sol tuşları da düzeldi.

## 1.6.0 — Emrullah ALKAÇ

- Çok bloklu site: tek planda 8 bloka kadar (A–H); her bloğun kat sayısı ve daire programı ayrı.
- Bloklar arası boşluk ve bir sıradaki blok sayısı ayarlanabilir; ölçüler ve çatı blok bazındadır.
- Daire raporu ve oda adları blok harfiyle; komutlar, yapay zekâ ve çevrimdışı komutlar blokları tanır.
- Düzeltme: apartman modunda gereksiz alan uyarısı gösterilmez.

## 1.5.0 — Emrullah ALKAÇ

- Komutla düzenleme: oda büyütme/küçültme, pencere ve kapı ekleme/kaldırma, oda birleştirme ve
  bölme; yapay zekâ ile ayrıca oda adı, işlevi ve mobilya. Değişiklikler önce listelenir, onayla
  çizime uygulanır, Ctrl+Z ile tek adımda geri alınır.
- Plan denetimi: "Planı denetle" düğmesi etkin katı ölçü, kapı, pencere ve mobilyalarıyla yapay
  zekâya inceletir; uygulanabilen öneriler işaretlenerek çizime aktarılır.
- Yapay zekâya artık oda adları ve alanların yanında kat dökümünün tamamı gönderilir.

## 1.4.0 — Emrullah ALKAÇ

- Apartman tasarımı: ortak kat holü, merdiven ve asansör çevresinde bir katta 1–8 daire; her
  dairenin alanı, yatak odası, banyo, WC, mutfak ve balkonu ayrı seçilir.
- Katlar ayrı tasarlanabilir ("Yalnız etkin kat"); kat kopyalama, boşaltma ve 15 kata kadar destek.
- Daire bazında net alan raporu; oda özelliklerinde daire numarası.
- Yapay zekâ asistanı: Claude, Gemini, OpenAI uyumlu hizmetler veya yerel Ollama. Kendi API
  anahtarınız gerekir (Ollama hariç). Önceki kural tabanlı komutlar "Çevrimdışı komut" altında.
- Balkon kapısı artık doğal ışık sayılır.

## 1.3.0 — Emrullah ALKAÇ

- Üst şeritteki her işleve simge eklendi: araç düğmeleri (üstte simge, altında ad), görünüm ve
  çizim ayarları, menü satırları. Simgeler vektördür ve açık/koyu temaya uyar.

## 1.2.0 — Emrullah ALKAÇ

- Fareyle çizerken ölçü girişi: başlangıç noktasından sonra boyu yazıp Enter'a basın; imleç
  yanında yazılan değer ve önizleme görünür (duvar, çizgi, dikdörtgen, kare, çember, çokgen).
- Yuvarlak duvarlar: **Yay duvar** (Y) ve **Daire duvar** (O) araçları; seçili duvarı ortasındaki
  tutamaçtan sürükleyerek veya **Kavis** değeriyle yuvarlatma. Oda algılama, kapı/pencere,
  3B, metraj ve dışa aktarma yay duvarları destekler.
- Proje dosyası biçimi 3 oldu; eski dosyalar açılır, 1.2.0 ile kaydedilenler eski sürümlerde açılmaz.

## 1.1.1 — Emrullah ALKAÇ

- Uygulama ikonu baştan tasarlandı: izometrik kat planı kesiti; küçük boyutlar için sade çizim.

## 1.1.0 — Emrullah ALKAÇ

- Uygulama ikonu: pencerede, görev çubuğunda ve Windows `.exe` dosyasında.
- Koyu tema: sağ üstteki düğmeden veya **Görünüm → Koyu tema** ile açılır; tercih hatırlanır.
  PDF, SVG, görsel ve baskı çıktıları her zaman açık zeminlidir.

## 1.0.0 — Emrullah ALKAÇ

İlk tam sürüm. Önceki 170 satırlık prototip (sürgüler, şematik odalar, SVG) yerine
uygulama baştan yazıldı. Aşağıda yol haritasının aşamalarına göre değişiklikler yer alır.

### Aşama 1 — Temel uygulama
Türkçe arayüz; yeni, aç, kaydet, farklı kaydet; yakınlaştırma ve kaydırma; ızgara;
araç çubukları; özellik panelleri; durum çubuğu; kısayollar; kaydedilmemiş değişiklik onayı.

### Aşama 2 — Otomatik plan
İhtiyaç programı girdileri (30–400 m², 1–3 kat), doğrulama ve uyarılar, oda listesi,
alan dağılımı, ölçülü 2B plan ve alan toplamları.

### Aşama 3 — Akıllı yerleşim
Komşuluk, mahremiyet, ıslak hacim ve dolaşım kuralları; 7 ölçütle puanlanan alternatifler;
katlar arası merdiven hizası.

### Aşama 4 — 2B CAD
Duvar, çizgi, dikdörtgen, kare, çember, çokgen; çoklu seçim; taşıma, döndürme, kopyalama,
silme; kesme ve uzatma; yakalama; koordinat girişi; ölçülendirme; geri al/yinele; mm, cm, m.

### Aşama 5 — Yapı elemanları
Kapı ve pencere türleri, merdiven, kolon, kiriş; açılma yönü; duvara bağlı açıklıklar;
geçersiz yerleşim uyarıları; sürükle-bırak.

### Aşama 6 — Odalar ve mobilya
Otomatik net alan, ad ve işlev, zemin ve duvar kaplaması, mobilya ve tesisat kütüphanesi,
otomatik yerleştirme, çakışma kontrolü.

### Aşama 7 — 3B model
2B plandan duvar, açıklık, döşeme, tavan, merdiven ve çatı; döndürme, yakınlaştırma,
iç mekânda yürüme; PNG/JPG görsel.

### Aşama 8 — Metraj ve maliyet
Duvar, beton, blok, sıva, boya, kaplama, çatı, doğrama ve işçilik kalemleri; düzenlenebilir
fiyat; fire, KDV, beklenmeyen gider; varsayım listesi.

### Aşama 9 — Kayıt ve dışa aktarma
Sürümlü proje dosyası, yedekler, ölçekli PDF paftaları ve raporlar, SVG, DXF, PNG, JPG,
CSV, yazdırma önizlemesi.

### Aşama 10 — Asistan
Türkçe doğal dil komutları, kabul/düzenle akışı, öneriler ve proje kontrol raporu.
