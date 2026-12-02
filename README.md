# Tauri + React + Typescript

This template should help get you started developing with Tauri, React and Typescript in Vite.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Импорт в VPN Plus

В разделе «Добавить сервер» выберите «Профиль» для одной ссылки или конфигурации AmneziaWG. Например, `http://proxy.example:8080` или `socks5://user:p%40ss@[2001:db8::1]:1080#Office`. В имени пользователя и пароле специальные символы кодируются через `%`. Фрагмент после `#` задаёт имя профиля. При пропуске порта приложение использует 80 для HTTP CONNECT и 1080 для SOCKS5.

Во вкладке «Подписка» укажите HTTP(S)-адрес списка профилей. Кнопка обновления в списке серверов повторно загружает последнюю успешно импортированную подписку.

### Проверка импорта

Из корня проекта установите зависимости и запустите браузерные тесты.

```sh
npm ci
npx playwright install chromium
npm test
```

Для тестов Rust на Windows выполните в PowerShell следующую команду. Если ресурсы sing-box и WinTun ещё не загружены через `build.bat`, для тестового запуска задайте `$env:TAURI_CONFIG = '{"bundle":{"resources":[]}}'` в отдельном сеансе PowerShell.

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --bin tauri-app
```
