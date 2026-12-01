---
name: release-setup
description: Собирает установщик Disciplina для Windows или приложение macOS. Применяется, когда нужно собрать setup, exe, MSI, app, DMG или передать сборку на другой компьютер.
---

# Сборка установщика

В ответе напиши, что загружен скилл `release-setup`.

Команды запускай из корня репозитория.

1. Проверь, что на диске есть `src-tauri/resources/default-rain.mp3` и `src-tauri/resources/default-phase.wav`. Без них в установщик не попадут звуки по умолчанию. Эти файлы не коммитятся.
2. Полная сборка: `npm run tauri build`. Первая сборка долгая.
3. Только NSIS: `npm run tauri build -- --bundles nsis`.

Готовые файлы:

- `src-tauri/target/release/bundle/nsis/Disciplina_0.1.0_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/Disciplina_0.1.0_x64_ru-RU.msi`

На macOS та же команда собирает приложение и DMG:

- `src-tauri/target/release/bundle/macos/Disciplina.app`
- `src-tauri/target/release/bundle/dmg/Disciplina_0.1.0_aarch64.dmg` или `Disciplina_0.1.0_x64.dmg`

Установщик крупный из-за файла дождя. Уже отправленный exe новые звуки сам не получит: нужна сборка, сделанная после того, как файлы лежат в `src-tauri/resources`. Для разработки: `npm install`, затем `npm run tauri dev`.

Пиши, что сборка прошла, только если команда действительно завершилась.
