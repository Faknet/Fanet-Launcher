# Fanet Launcher

> Faknet'in hafif Minecraft launcher'ı — **Alpha v0.1.0** (24.09.2026, Windows x64)

Rust tabanlı **Tauri 2** + **Svelte 5** + **Vite 8** + **Tailwind CSS 4** ile geliştirilen masaüstü launcher. Alpha'da profil yönetimi tam çalışır; oyun başlatma ve mod mağazası Beta'da gelecek.

## Özellikler (Alpha)

- 📚 **Kütüphane** — profil kartları, kart içi düzenleme (Kaydet/Vazgeç), silme; "Oyna" butonu Beta bilgilendirme modalı açar
- 👤 **Profiller** — isim + Minecraft sürümü + loader (Vanilla / Fabric / Forge) ile yeni profil oluşturma
- 💾 **Kalıcılık** — profiller Rust komutlarıyla `%APPDATA%\fanet\profiles.json` dosyasına yazılır
- 🧭 **Sol menü** — Kütüphane, Profiller, Modlar 🚧, Mod Paketleri 🚧, Ayarlar
- 🌐 **4 dil** — TR / EN / DE / ES; tarayıcı dili otomatik algılanır, seçim hatırlanır
- 🔑 **Mock Microsoft girişi** — gerçek OAuth Beta'da; şimdilik çevrimdışı oyuncu adıyla giriş
- ⚙️ **Ayarlar** — dil değiştirme + veri klasörü yolunu gösterme

## Geliştirme

```bash
npm install           # bağımlılıkları kur
npm run tauri dev     # geliştirme modu (ilk Rust derlemesi uzun sürer)
npm run build         # sadece frontend
npm run tauri build   # kurulum paketleri üret
```

## Build çıktıları (v0.1.0)

| Dosya | Boyut |
|---|---|
| `src-tauri\target\release\bundle\msi\Fanet Launcher_0.1.0_x64_en-US.msi` | ~2 MB |
| `src-tauri\target\release\bundle\nsis\Fanet Launcher_0.1.0_x64-setup.exe` | ~1 MB |

Yayına hazır kopyaları `..\releases\` klasöründedir.

## Proje yapısı

```
Fanet Launcher/
├── src/                     # SvelteKit frontend
│   ├── lib/components/      # Sidebar, TopBar, ComingSoon
│   ├── lib/views/           # Library, Profiles, Settings
│   ├── lib/i18n/            # tr, en, de, es sözlükleri + store
│   ├── lib/stores.js        # view, profiles, account store'ları
│   └── routes/+page.svelte  # ana yerleşim
└── src-tauri/
    ├── src/lib.rs           # profil komutları + kalıcılık
    ├── tauri.conf.json      # uygulama yapılandırması
    └── capabilities/        # izin tanımları
```

## Veri konumu

Profil verisi: `%APPDATA%\fanet\profiles.json`. Oyun dosyaları ileride aynı kök (`fanet/`) altına kurulacak.

## Yol haritası

- **Beta:** gerçek Microsoft OAuth, oyun başlatma, Java tespiti, Minecraft istemcisi indirme, kod imzalama
- **Beta+:** Modrinth / CurseForge entegrasyonu, Modlar & Mod Paketleri ekranları, Linux/macOS desteği

## Bilinen sorunlar

- Kurulum dosyası imzasız → Windows SmartScreen uyarısı normaldir
- Svelte a11y uyarıları (label ↔ control eşleşmeleri) — derlemeyi engellemez
- Mock girişte isim boş bırakılırsa hesap adı "Oyuncu" olur

---

# 📜 Sohbet Özeti — Gelişim Günlüğü

Projenin başlangıcından Alpha release'ine kadar yapılanların kronolojik özeti:

## 1. Faknet Landing'e 4 dil desteği (23.09.2026)

- Landing sayfasındaki (`../Faknet Landing/`) tüm metinlere `data-i18n` etiketleri eklendi
- Sağ üst köşeye dil dropdown butonu (🌐 TR/EN/DE/ES) konuldu
- `i18n/tr.js`, `en.js`, `de.js`, `es.js` sözlükleri yazıldı (50 anahtar)
- `script.js`'e `applyLang()` + `detectLang()` eklendi: tarayıcı dili algılanır, seçim `localStorage`'da saklanır
- Bu sırada bulunan yan sorun: `href="#"` içeren menü linkleri smooth-scroll kodunu patlatıyordu → düzeltildi
- Değişiklik öncesi yedek: `backup/2026-09-23_20-59_i18n/`

## 2. Landing'deki el değişikliklerinin çevrilmesi

Kullanıcı `index.html`'i elle güncelledi; bu metinler 4 dile çevrilerek i18n sözlüklerine işlendi:

- Proje adı: **Fanet Launcher** (eski: Faknet Launcher)
- Roadmap: "Beta Release" → "Alpha Release", tarihler `26.09.2026` ve `04.10.2026`
- Hero GitHub butonu ve 3. istatistik ("Vibe Coding") çeviri sistemine bağlandı
- Sözlükler 58 anahtara çıktı, 4 dilde de eksiksiz

## 3. Launcher için teknoloji seçimi

React, Svelte, Vue ve Vanilla HTML/JS karşılaştırıldı. Kazanan: **Svelte** — en hafif runtime, en sade sözdizimi, Tauri'nin hafiflik felsefesiyle birebir uyum ("Prism'in hafifliği" vaadi frontend'de de tutarlı kalıyor).

## 4. İskelet kurulumu (24.09.2026)

- `npm create tauri-app` ile Tauri 2 + SvelteKit (JS) + Vite iskeleti kuruldu
- `_scaffold` klasörü `Fanet Launcher` olarak taşındı, markalaşma yapıldı: ürün adı "Fanet Launcher", kimlik `com.faknet.launcher`, sürüm `0.1.0`, pencere 1200×750
- Tailwind CSS 4 kuruldu; Landing'den gelen koyu tema uygulandı (`#0a0a0a` zemin, `#00ff88` accent)

## 5. Alpha arayüzü

- **Sidebar** — Kütüphane, Profiller, Modlar 🚧, Mod Paketleri 🚧, Ayarlar + v0.1.0-alpha ibaresi
- **TopBar** — aktif ekran başlığı + dil dropdown + Microsoft giriş butonu (mock modal)
- **Library / Profiles / Settings** ekranları + **ComingSoon** bileşeni
- Landing'deki i18n mimarisi Svelte store'a taşındı (localStorage anahtarı: `fanet-lang`)

## 6. Siyah ekran hata avı 🐛

Uygulama penceresi açılıyor ama siyah kalıyordu. Üç ayrı hata bulundu ve düzeltildi:

1. `main.rs` hâlâ eski `_scaffold_lib::run()`'u çağırıyordu → E0433 derleme hatası; `fanet_launcher_lib` olarak düzeltildi
2. Asıl siyah ekran sebebi: `TopBar.svelte` ve `Settings.svelte`'te düz obje olan `langLabels`'a `$langLabels` store sözdizimiyle erişim → runtime çöküşü; 4 kullanım düzeltildi
3. "Mod Paketleri" butonu dar ekranda iki satıra taşıyordu → `truncate` + sabit ikon genişliği ile düzeltildi

## 7. Rust tarafı: profil kalıcılığı

- `Profile` / `NewProfile` modelleri (serde) ve komutlar: `list_profiles`, `create_profile`, `delete_profile`, `update_profile`, `get_data_dir`
- Veri artık `%APPDATA%\fanet\profiles.json`'da kalıcı (kullanıcı onaylı karar)
- Doğrulamalar: isim 1-32 karakter, loader yalnızca vanilla/fabric/forge, çift isim engeli
- Frontend `invoke()` ile bağlandı; tarayıcı önizlemesinde Tauri yoksa bellek-içi yedek davranış devreye girer; hatalar Kütüphane/Profil ekranlarında kırmızı satırda gösterilir

## 8. Kütüphaneye düzenleme + Oyna

- Profil kartlarında satır içi düzenleme formu (isim/sürüm/loader, Kaydet/Vazgeç)
- "Oyna" → Beta bilgilendirme modalı (seçili profil bilgisiyle)

## 9. Son i18n hatası

Kullanıcı raporu: giriş modalındaki "Oyuncu adı" placeholder'ı bütün dillerde Türkçe görünüyor. Sebep: placeholder HTML'e hardcoded yazılmıştı. `$t('account.playerName')`'e bağlandı; ayrıca "Çıkış" tooltip'i için `account.logout` anahtarı eklendi (4 dil).

## 10. İlk release build (24.09.2026) ✅

`npm run tauri build` başarılı — çıktılar:

- `Fanet Launcher_0.1.0_x64_en-US.msi` (~2 MB)
- `Fanet Launcher_0.1.0_x64-setup.exe` (~1 MB, NSIS kurulum sihirbazı)

Her ikisi `../releases/` klasörüne kopyalandı; Landing'deki İndir butonu buraya bağlanacak.

## Alınan kararlar

| Karar | Sonuç |
|---|---|
| MS OAuth | Beta'ya ertelendi; Alpha'da mock giriş |
| Veri klasörü | `%APPDATA%\fanet` |
| Hedef sırası | Önce Windows x64, sonra Linux/macOS |
| Frontend | Svelte (React/Vue/Vanilla elendi) |

## Sonraki adım

Landing sayfasındaki İndir butonunu `../releases/` dosyalarına bağlamak.
