# Страница карты Genesis (client)

Браузерная часть `genesis view` (или `genesis run --view`): карта мира, агенты, события, «Почему?»,
консоль оператора и перемотка. Работает по договору `docs/api-v1.md`.

Собранные файлы лежат в `dist/` (`index.html`, `app.js`, `app.css`) и
хранятся в репозитории: программа встраивает их через `include_bytes!`, поэтому
для сборки `genesis` нужен только Rust. Node.js нужен лишь тому, кто меняет
страницу.

## Команды

```sh
npm ci            # поставить зависимости по package-lock.json
npm run check     # проверка типов (TypeScript 7, strict)
npm run build     # src/ -> dist/app.js (один файл, esbuild) + index.html и app.css
npm run mock      # учебный сервер с выдуманным миром на http://127.0.0.1:7979
```

После `npm run build && npm run mock` откройте
`http://127.0.0.1:7979/#token=devtoken`.

Учебный сервер (`mock/server.mjs`, только встроенные модули Node) отдаёт все
адреса договора, проверяет заголовок `Host` (иначе 403) и ключ
`X-Genesis-Token` у POST (иначе 401), а запреты профиля публикации отдаёт
как `403` с `"type": "disabled-by-publication-profile"`. `/v1/openapi.json`
он читает из `../docs/openapi-v1.json`; хеши паспорта у него выдуманные
(SHA-256, а не BLAKE3). Переменные: `PORT` (7979), `GENESIS_TOKEN`
(`devtoken`), `GENESIS_PROFILE` (`personal` или `public`), `GENESIS_OFF` —
возможности профиля через запятую, которые выключить (например
`console.spawn_agent,console.tend_agent`), `GENESIS_FORBID` — запрещённые
действия через запятую (`control_clock`, `propose`, `confirm`).

Попробовать отказ по профилю:

```sh
GENESIS_PROFILE=public GENESIS_OFF=console.spawn_agent npm run mock
```

## Устройство

| Файл | Что делает |
| --- | --- |
| `src/main.ts` | запуск: ключ доступа, вкладки, связывает модули |
| `src/api.ts` | типы по договору, запросы, поток `/v1/stream`, запасной опрос |
| `src/state.ts` | общее состояние и рассылка изменений |
| `src/terrain.ts` | разбор `/v1/terrain` (DataView, GNTR v1), цвета карты и слоёв |
| `src/map.ts` | PixiJS (WebGL): рельеф, слои, жетоны агентов, камера, мышь |
| `src/layers.ts` | слои «Еда» и «Где ходили», легенда |
| `src/timeline.ts` | перемотка по `/v1/track`, режим «Повтор» |
| `src/panels/*.ts` | верхняя полоса (профиль, пауза, шаг, скорость), вкладки «Агент», «События», «Консоль оператора» |
| `static/` | `index.html` и `app.css`, копируются в `dist/` как есть |
