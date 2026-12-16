# Sürüm notları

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
