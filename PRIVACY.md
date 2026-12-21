# Privacy Policy — SongSpread

**Effective Date:** December 21, 2026  
**Publisher:** Mohammad RAZOOQI

## Summary

SongSpread is a **100% offline, local-only** Windows desktop soundboard and audio routing utility. It does **not** collect, transmit, sell, or share any personal data, audio files, microphone recordings, playlists, or usage analytics.

## Data Processed Locally on Your Device

All data SongSpread accesses remains strictly on your local computer inside standard Windows user directories:

- **Sound Library & Playlists (`%APPDATA%\SongSpread\`):** Stores your playlists, clip names, hotkeys, volume levels, and UI preferences.
- **Audio Processing (Local Only):** Audio files you choose to add (MP3, WAV, FLAC, OGG, M4A, AAC) are decoded and mixed locally in memory through Windows WASAPI. No audio is ever uploaded, recorded to the cloud, or transmitted over the network.
- **Optional Microphone APO Helper:** If you explicitly choose to install the zero-latency Windows Audio Processing Object (`songspread_apo.dll`), Windows prompts for UAC administrator confirmation first. You can revert completely at any time using **Detach & Restore OEM**.

## Network Access & Third Parties

SongSpread performs **no telemetry, analytics, advertising, or personal data transmission**.

- **Microsoft Store builds:** Make **zero** outbound network requests; updates are handled entirely by the Microsoft Store.
- **Direct GitHub builds (optional):** Checks `https://api.github.com/repos/MhDTam/SongSpread/releases/latest` anonymously over HTTPS strictly to notify you about newer releases. No personal information or identifiers are sent.

## Contact

For privacy questions or support, please open an issue at:  
https://github.com/MhDTam/SongSpread/issues
