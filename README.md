# Fonix J.A.R.V.I.S. (Tauri + Rust)

Fonix masaüstü arayüzünün Tauri v2 / Rust portu. Arayüz, `FONIX-GEN1/Fonix/Desktop UI`
paketinden olduğu gibi kopyalanmıştır; Electron `window.electronAPI` köprüsü
`ui/public/tauri-bridge.js` ile Tauri komutlarına bağlanır.

Varsayılan dil Türkçe'dir (`JARVIS_LANG=tr`). `auto` ve `en` desteklenir.

## Gereksinimler

- Node.js 18+
- Rust (stable) + Cargo
- Windows'ta WebView2 (Windows 11'de hazır)
- Tauri CLI (`npm run tauri` üzerinden kullanılır)

## Kurulum

```powershell
npm install
copy .env.example .env
```

`.env` içinde en az:

```ini
JARVIS_LANG=tr
# Serbest sohbet için (opsiyonel)
JARVIS_API_KEY=
```

## Çalıştırma

```powershell
# Tauri + Vite birlikte
npm run tauri:dev

# Sadece arayüz (tarayıcıda mock köprü ile)
npm run dev attestation
```

Üretim derlemesi:

```powershell
npm run tauri:build
```

## Windows / GNU toolchain notu

Proje yolu boşluk içerdiği için (`Fonix AI RUST`) GNU `windres` hata verebilir.
`.cargo/config.toml` hedef dizinini boşluksuz bir yola taşır:

```toml
[build]
target-dir = "C:/Users/sachi/AppData/Local/Temp/fonix-jarvis-target"
```

Bu ayar kaldırılırsa `cargo build` linker aşamasında başarısız olabilir. MSVC
toolchain'e geçilirse bu geçici çözüm gerekmez.

## Giriş sistemi (Neon Auth)

Giriş, Fonix website Worker'ı üzerinden Neon Auth (Managed Better Auth) ile yapılır:

1. Uygulama `auth-start-callback-server` çağırır.
2. Rust, PKCE `verifier` + `state` üretir ve
   `https://<worker>/api/auth/app/start?challenge=...&state=...` adresini döndürür.
3. Arayüz bu adresi sistem tarayıcısında açar; Google girişi Neon Auth'ta tamamlanır.
4. Worker, `/app-signin#ticket=...&state=...` sayfasına döner; sayfa
   `fonix://auth?ticket=...&state=...` derin bağlantısını açar.
5. Rust `state` değerini doğrular, ticket + verifier'ı
   `/api/auth/app/exchange` ile değiştirir ve device token'ı `user-profile.json`
   içine yazar. Arayüze `jarvis://auth-callback-received` olayı gider.

Worker adresi `STONIC_API_BASE` (veya `FONIX_API_BASE`) ile değiştirilebilir.
Varsayılan: `https://fonix-ai-webside.sachin-sapkota-dev.workers.dev`.

### Önemli: `fonix://` kaydı

Uygulama açılışta `fonix://` şemasını kendi çalıştırılabilir dosyasına kaydeder
(`tauri-plugin-deep-link`). Aynı şema Electron uygulamasında da kayıtlıysa son
çalıştırılan uygulama kazanır. İki uygulamayı aynı anda kullanacaksanız Rust
sürümü için farklı bir şema kullanmak gerekir; bu durumda Worker'daki
`/app-signin` sayfasının da güncellenmesi gerekir.

### Neon şeması

Giriş için gereken tablo ve fonksiyonlar:

- `public.device_sessions` (`expires_at`, `rotated_at`, `rotated_from`)
- `public.rate_limits` + `fonix_rate_limit`
- `public.auth_events` + `fonix_log_auth_event`
- `fonix_touch_device_session`, `fonix_rotate_device_session`,
  `fonix_revoke_device_session`

Migration'lar `FONIX-GEN1/Fonix Ai Webside/neon/migrations/` altındadır ve
`npm run neon:migrate` (FONIX-GEN1 kökünde) ile uygulanır. Production dalında
`0002`–`0005` eksikse giriş sonrası device token yazımı ve Bearer oturumları
başarısız olur.

## Uygulanan IPC kanalları

- Uygulama/pencere: sürüm, pencere kontrolleri, tam ekran, dış bağlantı açma
- Sistem: sistem bilgisi, çalışma süresi, pil, disk, ağ, işlem listesi
- Giriş: `auth-*`, `license-*`, `access-check`, `stonic-cloud-*`
- Sohbet/ayarlar: sohbet kaydı, geçmiş, notlar, görevler, ayarlar, token/sır saklama
- Ses/PTT/gesture/presence: Electron ile aynı durum şemaları (işlevsel motor yok)
- Dosya/bellek: güvenli varsayılanlar; bellek özelliği bu sürümde kapalı

Bilinmeyen kanallar `null` veya güvenli varsayılan döndürür; arayüz çökmez.

## Bilinen sınırlar

- Electron'daki tüm yerel motorlar (visuel hub, ekran kontrolü, gerçek PTT,
  wallpaper, güncelleme imzası) henüz port edilmedi.
- Google dışı giriş yöntemleri Worker tarafında kapalıdır.
- Lisans/plan kapısı ilk sürümde yerel olarak `approved: true` döner.
- Arayüz paketi minify edilmiştir; kaynak olarak `FONIX-GEN1` kullanılır.

## Güvenlik

- Renderer'dan rastgele komut çalıştırılamaz; yalnızca whitelist'teki
  uygulamalar ve `http(s)`/`mailto` adresleri açılır.
- API anahtarları renderer'a dönmez; Rust tarafında tutulur.
- Giriş `state` + PKCE verifier ile korunur; verifier yalnızca bellekte kalır.
