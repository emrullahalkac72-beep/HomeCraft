# HomeCraft 1.23.0

<img width="1408" height="704" alt="banner" src="https://github.com/user-attachments/assets/1b3e1b91-53a2-4fbd-915d-08f2e1590e4b" />

<img width="1919" height="1079" alt="HomeCraft 3D Modelling" src="https://github.com/user-attachments/assets/2824e486-6a91-423f-9612-0141f653bd69" />
<img width="1919" height="1079" alt="HomeCraft 3D" src="https://github.com/user-attachments/assets/9ba8f70c-db82-4df9-9c24-311b23a496e6" />
<img width="1919" height="1079" alt="HomeCraft 2D" src="https://github.com/user-attachments/assets/caa00478-086a-4552-941a-b216795539a4" />

[![Sürüm](https://img.shields.io/badge/s%C3%BCr%C3%BCm-1.9.0-f59a23)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-2e8fb0)](#çalıştırma)
[![Dil](https://img.shields.io/badge/dil-Rust-ea6b1f?logo=rust&logoColor=white)](Cargo.toml)
[![Derle ve test et](https://github.com/emrullahalkac72-beep/HomeCraft/actions/workflows/derle.yml/badge.svg)](https://github.com/emrullahalkac72-beep/HomeCraft/actions/workflows/derle.yml)

Rust ile yazılmış, Türkçe arayüzlü akıllı ev planı ve CAD masaüstü uygulaması.

**Yayıncı ve oluşturucu: Emrullah ALKAÇ**

## İndirme

- **Hazır Windows sürümü (64 bit):** [son sürümü indirin](https://github.com/emrullahalkac72-beep/HomeCraft/releases/latest)
  (`HomeCraft 1.23.0.exe`, kurulum gerekmez).
- **Kaynaktan:** aşağıdaki [Çalıştırma](#çalıştırma) bölümünü izleyin.

## Ekran görüntüleri

| 2B Plan | 3B Model |
|---|---|
| ![2B plan ve otomatik yerleşim](docs/screenshots/01-2b-plan.png) | ![3B model görünümü](docs/screenshots/04-3b-model.png) |
| **3B Modelleme** | **Asistan** |
| ![3B modelleme: kutu, silindir, küre ve özellikler](docs/screenshots/05-3b-modelleme.png) | ![Asistan sekmesi ve öneriler](docs/screenshots/02-asistan.png) |

<p align="center"><img src="docs/screenshots/03-alanlar.png" alt="Alanlar, odalar ve kapı-pencere listesi" width="760"></p>

### Uygulamanın ürettiği çıktılar

| Ölçekli kat planı (PNG/PDF çıktısı) | 3B model renderi |
|---|---|
| ![Ölçekli kat planı çıktısı](docs/screenshots/06-kat-plani-ciktisi.png) | ![3B model renderi](docs/screenshots/07-3b-render.png) |

## Apartman ve yapay zekâ

- **Apartman:** Plan sekmesinde *Tür: Apartman* seçin, daire sayısını ve her dairenin ihtiyacını
  girin. Tek bir katı değiştirmek için *Uygula: Yalnız <kat>* seçin; bina dış ölçüsü korunur.
- **Çok bloklu site:** *Blok sayısı* 2–8 (A–H) yapılınca her blok için kat sayısı ve daire
  programı ayrı girilir; *Tüm blokları bu blok gibi yap* ile programı kopyalayın. Bloklar arası
  boşluk ve sıradaki blok sayısı ayarlanır. Komutlarda bloğu yazın ("B blok D2 salonu…").
  *Yalnız <kat>* seçeneği blok sayısı mevcut planla aynıyken çalışır.
- **Yapay zekâ:** *Asistan → Yapay zekâ → Bağlantı ayarları*. İsteğiniz ve plan özeti seçtiğiniz
  sağlayıcıya gönderilir. Anahtar, "sakla" işaretliyse ayar dosyasında şifrelenmeden durur.
  Model koordinat çizmez; ihtiyaç programını veya yapılacak işlemleri söyler, geometriyi uygulama
  üretir.
- **Komutla düzenleme:** "salonu 50 cm büyüt", "mutfağa pencere ekle", "salonu ikiye böl",
  "salon ile mutfağı birleştir". Apartmanda daireyi de yazın ("D2 salonu…"). Değişiklikler önce
  listelenir, *Çizime uygula* ile yapılır, Ctrl+Z ile geri alınır. Anahtar olmadan *Çevrimdışı
  komut* altında da çalışır.
- **Plan denetimi:** *Asistan → Yapay zekâ → Planı denetle*. Etkin kat incelenir; uygulanabilen
  öneriler işaretleyip çizime aktarılır.
- Üretilen planlar ön taslaktır: yangın merdiveni, asansör, otopark, imar ve deprem kuralları
  denetlenmez.

## Renk ve doku

- Oda, duvar veya (hiçbir şey seçili değilken) dış cephe için sağ panelden renk, doku ve desen boyu seçin.
- **3B Model → ✏ Boya** ile yüzeye tıklayarak boyayın: *Tek duvar*, *Tüm oda*, *Tüm kat*; *Silgi* geri alır.
- 12 hazır görünüm ve **Resim yükle…** (PNG/JPG). Resimler proje dosyasının içinde saklanır.
- Dokular 3B görünümde görünür; 2B planda ve PDF'te yalnız zemin rengi kullanılır.

## 3B modelleme

Üst menüde **3B Modelleme** (kısayol 4).

- **Cisim ekle:** kutu, silindir, koni, küre, halka veya plandaki çizimden yükseltme.
- **Pah / yuvarlatma:** sağ panelde miktar ve dilim (1 = düz pah).
- **Boolean:** iki veya daha çok cisim seçip *Birleştir*, *Çıkar*, *Kesiştir*; *Ayır* ile geri.
- **Böl, dizi, aynala, kopyala**, sürükleyerek taşıma.
- **Dışa aktarma:** STL ve OBJ (mm).

**Görünüm:** Ön/Arka/Sol/Sağ/Üst/Alt/Perspektif düğmeleri, Ortografik seçeneği, sağ üstteki yön
göstergesine tıklama, tekerlekle imlece yakınlaştırma, sağ/orta tuşla kaydırma/döndürme, F ile
seçime odaklanma, Tel kafes ve Kenarlar.

**Tutamaçlar:** Q seç, W taşı, E döndür, R ölçekle. Izgaraya yakala açıkken adım adım.

**Ağ düzenleme (Enter):** köşe, kenar veya yüz seçin (tıklama, Shift ile ekleme, Seç aracıyla kutu).
Yüz: çıkar, içeri ekle, böl, yön çevir, sil. Kenar: ortadan böl, büz, sil. Köşe: pah, birleştir, sil.
Parametrik cisim ilk düzenlemede ağa çevrilir (Ctrl+Z ile geri alınır).

Pah, boolean sonucuna değil parçalarına uygulanır. 3B cisimler PDF, DXF, metraj ve maliyete dahil edilmez.

## Çalıştırma

- **Windows (64 bit):** [sürümler sayfasından](https://github.com/emrullahalkac72-beep/HomeCraft/releases/latest)
  `EvPlaniTasarimcisi.exe` dosyasını indirip çalıştırın. Kurulum gerekmez.
  Dosya kod imzası taşımadığı için Windows SmartScreen uyarı gösterebilir
  (“Ek bilgi → Yine de çalıştır”).
- **Kaynaktan:** [Rust](https://rustup.rs) kurduktan sonra `cargo run --release`.
  Derlenen program `target/release/ev_plani_rust.exe` olur.
  Linux'ta ek olarak OpenGL, X11/Wayland geliştirme paketleri ve dosya pencereleri için
  `xdg-desktop-portal` gerekir.
- Bir projeyi doğrudan açmak için: `EvPlaniTasarimcisi.exe evim.evplan`

## Hızlı başlangıç

1. Soldaki **Plan** sekmesinde alan, oda sayıları ve cepheyi seçip **Plan oluştur**'a basın.
2. Alternatifleri puanlarıyla karşılaştırın, birini seçin.
3. Duvar, kapı, pencere ve mobilyaları fareyle düzenleyin.
4. **3B Model** ile evi döndürün veya içinde yürüyün.
5. **Alanlar**, **Maliyet** ve **Kontrol** sekmelerini inceleyin.
6. **Dosya → Dışa aktar** ile PDF, SVG, DXF, PNG, JPG veya CSV alın.

Asistan sekmesi örneği:

> 150 m² tek katlı ev oluştur. 3 yatak odası, geniş salon, ayrı mutfak, 2 banyo, 1 WC,
> çamaşır odası ve teras olsun. Salon bahçeye baksın.

## Tema

Sağ üstteki **Koyu tema / Açık tema** düğmesiyle değiştirilir ve sonraki açılışta hatırlanır.
Dışa aktarılan dosyalar etkilenmez. İkonu yeniden üretmek için: `python3 tools/ikon.py assets` (Pillow ve rsvg-convert gerekir).

## Kısayollar

| Tuş | İşlem |
|---|---|
| Ctrl+N / O / S / Shift+S | Yeni / Aç / Kaydet / Farklı kaydet |
| Ctrl+Z / Y | Geri al / Yinele |
| Ctrl+A / C / V / D | Tümünü seç / Kopyala / Yapıştır / Çoğalt |
| V H W L D K C P M T E | Seç, Kaydır, Duvar, Çizgi, Dikdörtgen, Kare, Çember, Çokgen, Ölçü, Kes, Uzat |
| Y / O | Yay duvar / Daire duvar |
| Rakam + Enter | Çizim sürerken boy veya yarıçap (dikdörtgende `genişlik;yükseklik`) |
| R / Shift+R | 90° döndür |
| G / F | Izgara / Ekrana sığdır |
| 2 / 3 | 2B plan / 3B model |

Koordinat kutusu: `x;y`, `@dx;dy`, `@boy<açı`, `boy` (seçili birimde, Y yukarı).

## Yapı

| Modül | Görev |
|---|---|
| `geometry`, `walls` | Geometri çekirdeği, duvarlar, oda algılama |
| `edit` | Seçme, yakalama, taşıma, kesme/uzatma |
| `doors_windows`, `furniture` | Açıklıklar ve kütüphane |
| `planner`, `constraints` | Otomatik yerleşim, puanlama, kontroller |
| `materials`, `cost` | Metraj ve maliyet |
| `export`, `project` | Dosya biçimi ve dışa aktarma |
| `renderer_3d`, `solid` | 3B model (yazılım çizici), 3B cisimler, Boolean ve ağ düzenleme |
| `finish`, `ai` | Renk/doku/boyama, yapay zekâ sağlayıcı bağlantısı |
| `assistant` | Türkçe komut çözümleyici |
| `ui` | Masaüstü arayüzü |

## Testler

```
cargo test --release
```

Geometri, planlayıcı, metraj, asistan testleri ve gerçek arayüzü başsız çalıştıran
uçtan uca testler içerir.

## Proje dosyası

`.evplan` sürümlü JSON'dur (`format_version: 3`; sürüm 1 ve 2 dosyalar yüklenirken dönüştürülür).
Kaydederken önceki dosya `.bak` olarak saklanır. 60 saniyede bir otomatik yedek alınır.

## Bilinen sınırlar

- Komutla boyut değiştirme düz duvarlarda çalışır; yay duvara bağlı kenarlar taşınmaz. Bir odayı
  kullanılamaz veya erişilemez bırakacak değişiklikler reddedilir.
- "Çevrimdışı komut" kural tabanlıdır; yalnız tanıdığı ifadeleri uygular. Yapay zekâ modu kendi
  sağlayıcı hesabınızı gerektirir ve gerçek sağlayıcılarla henüz sınanmamıştır.
- Birim fiyatlar örnek değerlerdir; güncel piyasa fiyatı değildir.
- Beton ve demir miktarları varsayıma dayalı tahmindir; statik hesap yapılmaz.
- Deprem, yangın, imar, tesisat ve yasal mevzuat uygunluğu **denetlenmez**.
- Yay duvarlar dairesel yaydır (serbest eğri yok) ve uzatma aracıyla uzatılamaz. Çatı,
  yuvarlak planlarda da dikdörtgen tabanlıdır. Çember ve çokgen araçları yalnız çizim nesnesidir.
- DXF dışa aktarılır (R12); DXF/DWG içe aktarma yoktur.
- En fazla 15 kat. Müstakil ev üretimi 1–3 kat ve 30–400 m²; apartman katında 1–8 daire.
  Otomatik planlar dikdörtgen tabanlıdır.

Çıktılar ön tasarım niteliğindedir; uygulamadan önce yetkili mimar ve mühendis onayı gerekir.

## Lisans notu

`assets/DejaVuSans.ttf` kendi lisansıyla dağıtılır (`assets/DejaVu-LICENSE.txt`).
