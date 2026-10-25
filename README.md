# 🎵 SongSpread

<p align="center">
  <img src="assets/icon.png" alt="SongSpread Logo" width="128" height="128" style="border-radius: 24px;"/>
</p>

<p align="center">
  <strong>Modern, Low-Latency Windows Soundpad & Voice Injection</strong><br>
  <strong>ساوندباد عصري واحترافي لنظام ويندوز لبث المؤثرات الصوتية عبر الميكروفون</strong>
</p>

<p align="center">
  <a href="#english">English</a> • <a href="#arabic">العربية</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-blue?logo=windows" alt="Platform">
  <img src="https://img.shields.io/badge/Flutter-3.x-02569B?logo=flutter" alt="Flutter">
  <img src="https://img.shields.io/badge/Engine-C%2B%2B%20WASAPI%20%7C%20miniaudio-00599C?logo=c%2B%2B" alt="Native Engine">
  <img src="https://img.shields.io/badge/License-MIT-green.svg" alt="License: MIT">
  <img src="https://img.shields.io/badge/Open%20Source-Yes-brightgreen" alt="Open Source">
</p>

---

## 📸 Screenshots | لقطات شاشة

<div align="center">

### 1. Main Soundboard & Sound Hub | الواجهة الرئيسية وإدارة الأصوات
![Soundboard Main Screen](docs/screenshots/01_soundboard_main.png)

### 2. Audio Devices & Mic Injection | إعدادات الصوت وتمرير الميكروفون
![Audio Settings & Virtual Cable Routing](docs/screenshots/02_settings_routing.png)

### 3. Global Hotkeys Manager | مدير الاختصارات العالمية
![Global Hotkeys Screen](docs/screenshots/03_hotkeys_manager.png)

### 4. Custom Playlists & Boards | قوائم التشغيل والتصنيفات المخصصة
![Playlists Screen](docs/screenshots/04_playlists_boards.png)

</div>

---

<a name="english"></a>
## 🇬🇧 English

### Overview
**SongSpread** is an open-source, ultra-low latency soundboard application designed for Windows desktop. Built using Flutter and native C++ audio processing (WASAPI & miniaudio), it allows gamers, streamers, and content creators to instantly trigger sound clips and memes directly into Discord, Teams, in-game voice chats, and live streams.

### Key Features
- ⚡ **Ultra-Low Latency Audio**: Native WASAPI duplex engine powered by `miniaudio` and `media_kit` for instantaneous playback with zero perceptible lag.
- 🎙️ **Microphone Voice Injection**: Route sounds directly through virtual audio devices (such as VB-Audio Virtual Cable) so teammates and voice chat hear you and your sounds seamlessly.
- ⌨️ **Global Hotkeys**: Trigger, pause, stop, or cycle through sounds without tabbing out of full-screen games.
- 🎛️ **Dual Volume Control & Realtime Metering**: Independent volume sliders for your headphones (Monitor) and what your listeners hear (Stream), equipped with real-time peak audio meters.
- 🎨 **Modern Multi-Theme UI**: Includes custom dark themes (Dark Gold, Midnight Azure, Crimson Night, Arctic Nord, Synthwave, and more).
- 📂 **Sound Organization**: Create custom playlists, sound categories, color codes, and emojis for rapid access during live matches.
- ✂️ **Built-in Audio Trimmer**: Adjust start and end points of clips directly within the app.
- 🪟 **Mini Player & Transparent Overlay**: Compact floating HUD widget with adjustable opacity for unobtrusive gaming.

### Requirements
- **OS**: Windows 10 (version 1809+) or Windows 11 (64-bit).
- **Virtual Audio Device** (optional for mic injection): [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) or similar software.

### Quick Start / Building from Source
1. **Prerequisites**:
   - [Flutter SDK](https://docs.flutter.dev/get-started/install/windows) (^3.7.0)
   - Visual Studio 2022 (with "Desktop development with C++")
   - Git

2. **Clone the repository**:
   ```bash
   git clone https://github.com/MhDTam/SongSpread.git
   cd SongSpread
   ```

3. **Install dependencies**:
   ```bash
   flutter pub get
   ```

4. **Run in development mode**:
   ```bash
   flutter run -d windows
   ```

5. **Build release executable**:
   ```bash
   flutter build windows --release
   ```

---

<a name="arabic"></a>
## 🇸🇦 العربية

### نظرة عامة
**سونغ سبريد (SongSpread)** هو تطبيق ساوندباد (Soundpad) مفتوح المصدر وفائق السرعة لنظام ويندوز، مطوّر بواسطة Flutter مع محرك صوتي أصلي بلغة ++C (باستخدام WASAPI و miniaudio). صُمم خصيصاً للاعبين، والستريمرز، وصناع المحتوى لبث المقاطع والمؤثرات الصوتية والميمز في الدردشات الصوتية (Discord، وألعاب الأونلاين، وOBS) بنقرة زر أو باختصار لوحة مفاتيح.

### أبرز المميزات
- ⚡ **زمن استجابة فائق السرعة (Low Latency)**: تشغيل فوري بدون أي تأخير ملحوظ بفضل محرك C++ WASAPI الأصلي.
- 🎙️ **تمرير الصوت للميكروفون (Mic Injection)**: دمج المؤثرات الصوتية مباشرة مع صوت الميكروفون عبر كابل صوت افتراضي (مثل VB-Audio Virtual Cable) لتسمعها ويسمعها زملاؤك في اللعبة في نفس الوقت.
- ⌨️ **اختصارات عالمية (Global Hotkeys)**: تشغيل الأصوات والتحكم بها أثناء اللعب في وضع الشاشة الكاملة دون الحاجة لمغادرة اللعبة.
- 🎛️ **تحكم مزدوج بمستوى الصوت وعداد ذروة حي**: التحكم في مستوى صوت ما تسمعه في سماعتك (Monitor) بشكل منفصل عن مستوى الصوت الذي يسمعه الآخرون (Stream) مع مؤشر مستوى صوتي دقيق.
- 🎨 **واجهة عصرية مع دعم ثيمات متعددة**: واجهة داكنة مريحة للعين مع دعم عدة ثيمات لونية (Dark Gold، Midnight Azure، Crimson Night، Synthwave والمزيد).
- 📂 **تنظيم ذكي للمؤثرات**: دعم قوائم التشغيل (Playlists)، والتصنيفات المخصصة، وألوان مميزة، وإيموجي لكل مقطع صوتي.
- ✂️ **محرر وقاطع صوتي مدمج**: إمكانية قص بداية ونهاية أي مقطع صوتي مباشرة من داخل التطبيق.
- 🪟 **المشغل المصغر (Mini Player Overlay)**: وضع شاشة مصغر شفاف وقابل للتحريك فوق الألعاب دون حجب الرؤية.

### المتطلبات
- **نظام التشغيل**: ويندوز 10 أو 11 بمعمارية 64-بت.
- **كابل صوت افتراضي** (اختياري لبث الصوت عبر الميكروفون): [VB-Audio Virtual Cable](https://vb-audio.com/Cable/).

### طريقة البناء من المصدر (Build from Source)
1. **المتطلبات الأساسية**:
   - تثبيت حزمة [Flutter SDK](https://docs.flutter.dev/get-started/install/windows)
   - تثبيت Visual Studio 2022 (مع أدوات تطوير C++ لسطح المكتب)
   - Git

2. **استنساخ المشروع**:
   ```bash
   git clone https://github.com/MhDTam/SongSpread.git
   cd SongSpread
   ```

3. **تحميل المكتبات**:
   ```bash
   flutter pub get
   ```

4. **تشغيل التطبيق**:
   ```bash
   flutter run -d windows
   ```

5. **بناء النسخة النهائية (Release)**:
   ```bash
   flutter build windows --release
   ```

---

## 📜 الترخيص | License
هذا المشروع مفتوح المصدر ومرخص تحت رخصة **MIT License** - راجع ملف [LICENSE](LICENSE) للمزيد من التفاصيل.

This project is licensed under the **MIT License** - see the [LICENSE](LICENSE) file for details.
