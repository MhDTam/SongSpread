# SongSpread v2 (Pure Rust + Zero-Latency Windows APO)

A complete, private, pure-Rust rewrite of **SongSpread** — ultra-lightweight (~8.5 MB executable, zero WebView2, zero `VCRUNTIME140.dll`, zero mpv/Flutter runtime), featuring a native **Zero-Latency Windows User-Mode Audio Processing Object (`songspread_apo.dll`)** alongside an optional **Virtual Cable (VB-Cable)** fallback.

## Architecture (Cargo Workspace)

- `crates/songspread-ipc`: Lock-free SPMC (Single-Producer, Multi-Consumer) cross-session shared memory ring buffer (`Global\SongSpreadAudioIPC_v2`) + smooth soft-clipper.
- `crates/songspread-apo`: Pure Rust COM `cdylib` (`songspread_apo.dll`, 224 KB, zero external CRT DLLs, `/MANIFEST:NO`) implementing `IAudioProcessingObject`, `IAudioProcessingObjectRT`, `IAudioProcessingObjectConfiguration`, `IAudioSystemEffects`, and `IAudioSystemEffects2`. Supports Mono, Stereo, and multi-channel microphones at any sample rate (8–384 kHz).
- `crates/songspread-apo-installer`: Elevated helper (`songspread-apo-installer.exe`) that copies `songspread_apo.dll` to `C:\ProgramData\SongSpread\`, grants `LOCAL SERVICE` + `ALL APPLICATION PACKAGES` NTFS RX permissions, takes `TrustedInstaller` ownership of `FxProperties`, backs up original OEM APO settings, registers `EFX`/`MFX`/`SFX` + `ProcessingModes`, and restarts `Audiosrv`.
- `crates/songspread-audio`: Pure Rust audio decoder (`symphonia`: MP3/WAV/FLAC/OGG/M4A/AAC), real-time linear resampler, polyphonic WASAPI mixer (`cpal`), multi-headset Audio Mirroring, live APO telemetry, and VB-Cable fallback.
- `crates/songspread-app`: Pure Rust native GUI (`egui` / `eframe`) preserving all SongSpread screens, 8 themes, borderless title bar, floating transparent HUD mini-player, interactive playlists, built-in PCM waveform Audio Trimmer, and Win32 `RegisterHotKey` global hotkeys.

## Running

Launch directly from `dist/songspread.exe` (keep `songspread_apo.dll` and `songspread-apo-installer.exe` in the same folder).

### Activating Zero-Latency Native APO (Soundpad Style)
1. Open **Settings → Audio Devices & Mic Injection**.
2. Keep **Zero-Latency Rust APO (Recommended · 0ms)** selected.
3. Choose your real physical microphone.
4. Click **⚡ Install & Attach APO (Admin)** and accept the UAC prompt.
5. In Discord / Games / OBS, keep your Input Device set to your **normal microphone** — no VB-Cable required!
6. To revert completely at any time, click **Detach & Restore OEM**.

## Building & Testing

```powershell
cd songspread-rs
cargo build --workspace --release
cargo test --workspace
```
