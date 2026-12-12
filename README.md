# RuzTune

Кроссплатформенный музыкальный плеер для локальной библиотеки, VK Музыки и интернет-радио на едином Rust-ядре (`crates/ruztune-core`) и оболочке **Tauri v2** (`src-tauri/`).

## Установка из Releases

Скачайте готовую сборку на странице **[Releases](https://github.com/metasirony/ruztune/releases)**:

| Платформа | Файл | Как запустить |
|---|---|---|
| **Windows (x64)** | `RuzTune_*_x64-setup.exe`, `.msi` или `RuzTune-windows-x86_64-portable.zip` | Запустите установщик или распакуйте portable-архив и откройте `RuzTune.exe` |
| **Linux (x86_64)** | `.AppImage`, `.deb` или `RuzTune-linux-x86_64.tar.gz` | `chmod +x RuzTune_*.AppImage && ./RuzTune_*.AppImage` (подробнее в [docs/linux.md](docs/linux.md)) |
| **Android (ARM64)** | `RuzTune-android-arm64.apk` | Скачайте и установите APK на устройстве (подробнее в [docs/android.md](docs/android.md)) |
| **iOS (iPhone, ARM64)** | `RuzTune-ios-unsigned.ipa` | Установите через AltStore, SideStore, Sideloadly или TrollStore (подробнее в [docs/ios.md](docs/ios.md)) |

## Архитектура

- `crates/ruztune-core` — общий кроссплатформенный `axum` + `rustls` сервер (локальные треки, состояние, VK Музыка, интернет-радио, стриминг, синхронизация плеера) со встроенным веб-фронтендом `app/`.
- `src-tauri/` — единая оболочка Tauri v2 с нативными мостами:
  - **Linux:** MPRIS2 (управление медиа-клавишами/виджетами), системный трей, HUD-оверлей, VK OAuth.
  - **Windows:** системный трей, HUD-оверлей, VK OAuth, портативный и установочный режимы.
  - **Android:** `ForegroundService` + `MediaSession` (фоновое воспроизведение и шторка уведомлений), встроенный VK OAuth.
  - **iOS:** `AVAudioSession` + `MPNowPlayingInfoCenter` / `MPRemoteCommandCenter` (фоновое аудио и экран блокировки), встроенный VK OAuth.
- `app/` — единый адаптивный веб-интерфейс (десктоп + мобильные экраны и `safe-area`).

## Локальная разработка

```bash
cargo test --workspace
cargo run -p ruztune
# или headless web-сервер:
cargo run -p ruztune -- --headless
```

Спецификация API и реверс-анализа оригинального Windows-бинарника: [docs/reverse-spec.md](docs/reverse-spec.md).
