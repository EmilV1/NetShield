# NetShield

Универсальное автономное Windows-приложение «3-в-1» для обхода блокировок в современном минималистичном интерфейсе:

- **VPN** на базе **Xray-core 26.7.28** и **sing-box 1.12.12** (VLESS / Reality, VMess, Trojan, Shadowsocks, JSON-подписки формата Happ)
- **Zapret 2.0.0** (`winws2.exe`) для Discord и YouTube с встроенным автоподбором батника и фоновой службой Windows
- **Telegram WS-прокси 1.12.0** (`TgWsProxy`) с обходом через Cloudflare и подключением в 1 клик

---

## Скачать готовую сборку

Ничего дополнительно устанавливать **не нужно** (ни Happ, ни Zapret, ни TgWsProxy) — все движки уже внутри архива.

- **[Скачать NetShield v1.2.0 (Windows x64 Portable)](https://github.com/EmilV1/NetShield/releases/latest/download/NetShield-1.2.0-Portable.zip)** (~61 МБ)
- [Все релизы](https://github.com/EmilV1/NetShield/releases/latest)

### Быстрый старт за 30 секунд

1. Скачай и распакуй `NetShield-1.2.0-Portable.zip` **целиком** в любую папку (например, `C:\NetShield`).  
   Не запускай `NetShield.exe` прямо из архива и не отделяй его от папки `resources`.
2. *(По желанию)* Запусти **`Создать ярлык на рабочем столе.bat`**.
3. Запусти **`NetShield.exe`** и подтверди запрос прав администратора (нужны для драйверов `WinDivert` и `TUN`-режима VPN).

---

## Возможности

### VPN (Xray / sing-box)
- Подписки по URL (`https://...`, `happ://add/...`, `v2raytun://import/...`, `hiddify://import/...`, `v2box://import/...`) — поддерживаются как обычные списки ссылок, так и JSON-массивы формата Happ.
- Добавление одиночных ссылок и массовый импорт из буфера (`vless://`, `vmess://`, `trojan://`, `ss://`).
- Два режима работы: **Системный прокси** (с автосбросом при выходе) и **TUN-режим** (весь трафик ПК, включая игры).
- Пинг всех серверов и кнопка **«Самый быстрый»**.
- Маршрутизация: обход РФ (`geosite:category-ru`, `geoip:ru`), обход LAN (`geoip:private`), свои правила `direct` / `proxy` / `block` и раздельное туннелирование по `.exe` для TUN.
- Просмотр и копирование сгенерированных `xray.json` и `sing-box.json`.

### Zapret 2.0.0 (Discord + YouTube)
- Все **24 стратегии `.bat`** с `winws2.exe` и поддержкой **YouTube WS** (`Выкл` / `Стандарт` / `Усиленный` / `Фейк-пакеты`).
- **Встроенный автоподбор батника**: перебирает стратегии в фоне (без чёрных окон консоли), показывает статус Discord/YouTube и задержку в реальном времени и помечает лучший вариант.
- **Постоянный фоновый режим**: устанавливается как служба Windows (`start= auto`) — работает при закрытом приложении и после перезагрузки ПК, пока сам её не выключишь.
- **Game Filter**, **IPSet Filter** и редактор пользовательских списков на понятном русском языке.
- **Автообновление Zapret** с GitHub или из локальной папки с сохранением твоих списков и настроек.

### Telegram WS-прокси 1.12.0
- Локальный WebSocket/TLS мост (Flowseal TG WS Proxy) с автообходом через Cloudflare и ускорением медиа (HTTP/2).
- Кнопка **«Подключить в Telegram»** открывает `tg://proxy?...` прямо в Telegram Desktop в 1 клик.
- Работает в фоне и автоматически запускается вместе с Windows (`NetShieldTgProxy`), пока не выключишь его вручную.
- Живая статистика (активные сессии, трафик ↓ / ↑) и проверка обновлений на GitHub.

### Общее
- **Глобальные горячие клавиши**: переключение VPN (`Ctrl+Alt+V`), Zapret (`Ctrl+Alt+Z`), Telegram (`Ctrl+Alt+T`), «Чистый интернет» (`Ctrl+Alt+C`) и показ/скрытие окна — работают даже в фоне/игре, поддерживаются одиночные клавиши (`F1`–`F12`) и любые комбинации.
- **Самообновление с GitHub**: автоматическая проверка новых релизов `EmilV1/NetShield` при запуске с кнопкой **«Обновить»** прямо в нижней панели.
- **Перехват ссылок `happ://`**: ссылки добавления подписки из браузера и Telegram автоматически открываются и импортируются в NetShield.
- Кнопка **«Чистый интернет»** (в сайдбаре, на «Обзоре» и в меню трея) — в 1 клик полностью выключает VPN, сбрасывает системный прокси, останавливает Zapret (со службой) и Telegram-прокси.
- Переключатель **«Только один обход одновременно»** и **«Умная защита VPN + Zapret»** (автоисключение IP VPN-сервера из Zapret).
- **4 стиля оформления** (**Obsidian**, **Nordic Emerald**, **Amber Studio**, **Linear Mono**) + **Тёмная / Светлая тема** без градиентов и свечений.
- Личные подписки и настройки хранятся локально в `%APPDATA%\NetShield\`.

---

## Требования

- Windows 10 / 11 (64-bit)
- Microsoft Edge WebView2 (встроен в Windows 10/11)

---

## Сборка из исходников

Стек: **Tauri 2 (Rust) + React + TypeScript + Vite**.

```bash
npm install
npm run build
# Поместите автономные движки в src-tauri/resources/{vpn,zapret,tg}
npx tauri build --no-bundle
```

Тесты парсеров и валидации конфигов через реальные бинарники `xray.exe` и `sing-box.exe`:

```bash
cd src-tauri
cargo test --lib
```

---

## Благодарности

- [Xray-core](https://github.com/XTLS/Xray-core)
- [sing-box](https://github.com/SagerNet/sing-box)
- [Flowseal / zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube)
- [Flowseal / tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy)
- [Tauri 2](https://tauri.app/)

## Лицензия

[MIT](LICENSE)
