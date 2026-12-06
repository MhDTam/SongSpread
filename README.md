# 🎵 SongSpread v2.0

<p align="center">
  <img src="assets/icon.jpg" alt="SongSpread Logo" width="128" height="128" style="border-radius: 24px;"/>
</p>

<p align="center">
  <strong>Ultra-Lightweight, Zero-Dependency Windows Soundpad & Native Mic APO — Rewritten 100% in Rust</strong><br>
  <strong>ساوندباد عصري وخفيف للغاية لنظام ويندوز بلغة Rust خالصة مع حقن فوري في المايك وتحديثات ضمنية تلقائية</strong>
</p>

<p align="center">
  <a href="https://github.com/MhDTam/SongSpread/releases/latest"><strong>⬇ Download SongSpread_Setup.exe (v2.0.0 · ~4.5 MB)</strong></a>
</p>

<p align="center">
  <a href="#english">English</a> • <a href="#arabic">العربية</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20x64-0078D6?logo=windows" alt="Platform">
  <img src="https://img.shields.io/badge/Engine-100%25%20Pure%20Rust-DEA584?logo=rust" alt="Pure Rust">
  <img src="https://img.shields.io/badge/RAM-~15%20MB%20%7C%200.0%25%20Idle%20CPU-brightgreen" alt="Lightweight">
  <img src="https://img.shields.io/badge/Dependencies-Zero%20(No%20VB--Cable%20%7C%20No%20FFmpeg)-blueviolet" alt="Zero Dependencies">
  <img src="https://img.shields.io/badge/License-MIT-green.svg" alt="License: MIT">
</p>

---

<a name="english"></a>
## 🇬🇧 English

### What's New in v2.0.0 (Pure Rust Rewrite)
- ⚡ **Ultra-Lightweight Performance**: ~7.5 MB app binary, **~7–15 MB RAM** resident footprint, and **0.0% idle CPU** usage.
- 🎙️ **Zero-Latency Native Rust Mic APO**: Inject sound clips directly into your real microphone via a custom Windows Audio Processing Object (`songspread_apo.dll`) — **no VB-Audio Virtual Cable, no FFmpeg, no WebView2, no external runtimes required**.
- 🎧 **Dual-Headset Low-Latency Mirroring**: Stream both soundboard clips and full PC audio simultaneously to multiple headsets using native WASAPI Loopback with sub-millisecond drift-compensated sync (`<0.4 ms` internal lag).
- 🛡️ **SteelSeries GG Sonar Friendly**: Uses targeted per-endpoint `IPolicyConfig` reload so attaching/detaching the APO never disconnects your headset or wipes SteelSeries Sonar's saved routing.
- 🔄 **Seamless In-App Auto-Updates**: Future releases download and install directly inside the app via native Windows `WinHTTP` — no browser or manual GitHub downloads ever needed.
- ⌨️ **Instant Global Hotkeys (`<1 ms`)**: Trigger clips, pause, stop, skip, or adjust volumes directly via `WM_HOTKEY` even when minimized or inside full-screen games (including Numpad).
- 🌍 **Full Arabic & English Support**: True native right-to-left (RTL) Arabic shaping, editing, and mirrored layout, plus first-launch language picker & one-click setup wizard.
- 🎨 **11 Desktop Themes & Floating Mini-Player HUD**: Includes Dark Gold, Midnight Green, Semi-Light themes (`Slate Mist`, `Warm Stone`), crisp vector icons, soft micro-animations, built-in audio trimmer, and an ultra-compact always-on-top Mini-Player deck.
- 📦 **Seamless Upgrade from v1.0.0**: Running `SongSpread_Setup.exe` cleanly upgrades v1.0.0 in-place and automatically migrates your existing v1 sound library.

### Requirements
- **OS**: Windows 10 (1809+) or Windows 11 (64-bit).
- **External Dependencies**: **None.**

### Building from Source (v2 — Rust)
1. Install [Rust (MSVC toolchain)](https://rustup.rs/) and Visual Studio 2022 Build Tools (Windows 10/11 SDK).
2. Clone and build:
   ```powershell
   git clone https://github.com/MhDTam/SongSpread.git
   cd SongSpread\songspread-rs
   cargo build --workspace --release
   cargo test --workspace
   ```
3. Output binaries are located in `songspread-rs\target\release\`:
   - `songspread.exe`
   - `songspread_apo.dll`
   - `songspread-apo-installer.exe`
4. *(Optional)* Compile the Windows installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php):
   ```powershell
   iscc songspread-rs\installer\songspread_v2.iss
   ```

---

<a name="arabic"></a>
## 🇸🇦 العربية

### الجديد في الإصدار v2.0.0 (إعادة بناء كاملة بلغة Rust)
- ⚡ **أداء فائق وخفة استثنائية:** حجم المثبت **4.5 ميجابايت** فقط، واستهلاك رام منخفض للغاية (**~7 إلى 15 ميجابايت** في مدير المهام) و **0.0% معالج** في وضع السكون.
- 🎙️ **حقن فوري في الميكروفون (Zero-Latency Rust APO):** دمج المؤثرات الصوتية مباشرة في مايكك الحقيقي عبر محرك `songspread_apo.dll` أصلي — **بدون الحاجة إلى VB-Cable أو FFmpeg أو أي برامج خارجية**، وتفعيل لمرة واحدة فقط يبقى شغالاً حتى بعد إعادة تشغيل الحاسبة.
- 🎧 **ميزة تكرار الصوت لسماعات متعددة (Sound Mirroring):** مشاركة صوت الحاسبة والمقاطع على سماعتين أو أكثر بنفس اللحظة عبر `WASAPI Loopback` بتأخير داخلي أقل من `0.4 ms` وبدون أي انزياح زمني.
- 🛡️ **متوافق مع SteelSeries GG Sonar:** يستخدم إعادة تحميل مستهدفة للمايك فقط عبر `IPolicyConfig` دون إيقاف خدمة `AudioEndpointBuilder` حتى لا تتأثر إعدادات السماعة والمايك في برامج الصوت الاحترافية.
- 🔄 **تحديثات ضمنية تلقائية داخل التطبيق:** جميع التحديثات القادمة تُحمّل وتُثبّت مباشرة من داخل البرنامج تلقائياً دون الحاجة لفتح موقع GitHub.
- ⌨️ **اختصارات عالمية فورية (`<1 ms`):** تشغيل المقاطع أو إيقافها أو التحكم بالصوت أثناء اللعب بملء الشاشة وحتى عند تصغير البرنامج (مع دعم أزرار Numpad).
- 🌍 **دعم كامل للغة العربية والإنجليزية:** واجهة عربية أصلية بمحاذاة يمين-إلى-يسار (RTL) وحقل كتابة عربي سليم لإعادة التسمية، مع نافذة ترحيب لاختيار اللغة وتفعيل سريع بنقرة واحدة.
- 🎨 **11 ثيم احترافي ومشغل مصغر (Mini Player):** يتضمن ثيمات داكنة وثيمات شبه فاتحة (`Slate Mist` و`Warm Stone`) وثيم أخضر داكن (`Midnight Green`)، وحركات انتقال ناعمة، وقاطع صوتي مدمج، ومشغل عائم مدمج فوق الألعاب.
- 📦 **ترقية سلسة من الإصدار الأول v1.0.0:** تشغيل ملف التثبيت `SongSpread_Setup.exe` يرقّي النسخة السابقة تلقائياً في نفس المسار وينقل مكتبة الأصوات الخاصة بك تلقائياً.

---

## 📄 License | الرخصة
Released under the [MIT License](LICENSE).
