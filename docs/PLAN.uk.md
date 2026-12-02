# План реалізації бети

> Переклад [PLAN.md](PLAN.md). Головне джерело — англійський файл.
> Правила: [CLAUDE.md](../CLAUDE.md) · UI: [DESIGN.md](../DESIGN.md) · Процес: [CONTRIBUTE.md](../CONTRIBUTE.md)

**Мета бети (v0.1.0):** обираєш патч і мапу → бачиш мета-героїв по ролях на основі реальної статистики
Blizzard, з локальним кешем і в межах лімітів продуктивності.

## Ролі

Задачі розподілені **за складністю**: бекенд, конвеєр даних, інтеграція і реліз (критичний шлях)
дістаються **V**; UI-компоненти, фронтенд-хелпери, статичні дані, i18n, CI і налаштування репозиторію — **D**.
Поділ усе одно йде за шарами, тож конфліктів злиття буде мало.

| Хто | GitHub | Бере | Основні папки |
|---|---|---|---|
| **V — Володимир** | `volodaboyar1-star` | Rust-ядро, SQLite, джерело статистики, знімки, інтеграція, продуктивність, реліз | `apps/desktop/src-tauri/`, `data/snapshots/` |
| **D — Дмитро** | `kubarskijj` | Svelte-компоненти, `lib/domain`, i18n, статичні дані, CI, налаштування репозиторію (власник) | `apps/desktop/src/`, `data/static/`, `.github/` |

Спільне: **API-контракт** (Tauri-команди + DTO). Змінюється лише через PR, який схвалюють обидва.

Облік: кожна задача нижче є issue на GitHub (посилання в колонці `#`) з milestone M0–M4,
на дошці [OW Meta — Beta](https://github.com/users/volodaboyar1-star/projects/2). Колонка виконавця: **V**, **D** або ✅ = вже зроблено.

## Як працюємо паралельно

1. **Спершу контракт.** У Milestone 0 обидва погоджують назви команд і форму DTO (`docs/api.md`).
2. **D працює з моком.** `lib/api` має мок-реалізацію, що повертає фікстури з погодженими DTO,
   тож UI не чекає на бекенд.
3. **V працює з тестами.** Сервіси й джерела покриті `cargo test` із записаними JSON-фікстурами,
   тож бекенд не чекає на UI.
4. **Точки інтеграції** позначені явно (🔗 у таблицях нижче): тільки в ці моменти один блокує іншого.

## API-контракт (чернетка, фіналізуємо в M0)

```ts
// Команди (lib/api ↔ src-tauri/commands)
getCatalog(): Promise<Catalog>                       // герої, мапи, патчі — статичні, з БД
getMapMeta(q: MetaQuery): Promise<MapMeta>           // тільки локальна БД, ніколи мережа
refreshStats(f: StatsFilters): Promise<RefreshResult> // мережа → знімок → БД

type Role = "tank" | "damage" | "support";
interface Catalog { heroes: Hero[]; maps: GameMap[]; patches: Patch[] }
interface Hero    { id: string; name: string; role: Role; portraitUrl: string }
interface GameMap { id: string; name: string; mode: string }
interface Patch   { version: string; releasedAt: string }           // ISO-дата

interface StatsFilters { rankTier: string; input: "pc" | "console" }
interface MetaQuery extends StatsFilters { patch: string; mapId: string }

interface MapMeta {
  entries: HeroMeta[];
  fetchedAt: string | null;   // null = даних ще немає
  isStale: boolean;           // старше за TTL
}
interface HeroMeta {
  heroId: string; role: Role;
  winRate: number; pickRate: number; metaScore: number;
  winRateDelta: number | null; pickRateDelta: number | null;  // відносно попереднього патча
  lowSample: boolean;
}
interface RefreshResult { patch: string; fetchedAt: string; entriesSaved: number }
```

Рішення: `metaScore` рахується в **Rust `domain`**; літери тірів (S–D) виводяться з нього в
**TS `lib/domain`** (це питання подання, див. DESIGN.md).

## Етапи (milestones)

Оцінки розраховані на роботу не на повну ставку (~10–15 год/тиждень у кожного). Кожен рядок ≈ один issue ≈ один PR.

### M0 — Фундамент (тиждень 1)

| # | Задача | Хто | Залежить від |
|---|---|---|---|
| 0.1 [#5](https://github.com/kubarskijj/Overwatch-Tracker/issues/5) | Каркас Tauri 2 + Svelte 5 + TS в `apps/desktop`, pnpm workspace, `.gitignore`, `.gitattributes` | ✅ | — |
| 0.2 [#6](https://github.com/kubarskijj/Overwatch-Tracker/issues/6) | Лінт/формат: ESLint, Prettier, svelte-check, rustfmt, clippy; `pnpm`-скрипти з CLAUDE.md | ✅ | 0.1 |
| 0.3 [#7](https://github.com/kubarskijj/Overwatch-Tracker/issues/7) | GitHub Actions CI: лінт + тести для TS і Rust на PR (Windows-раннер) | D | 0.2 |
| 0.4 [#8](https://github.com/kubarskijj/Overwatch-Tracker/issues/8) | `docs/api.md`: фіналізувати API-контракт вище | V + D | — |
| 0.5 [#9](https://github.com/kubarskijj/Overwatch-Tracker/issues/9) | **Spike:** перевірити джерело статистики (OverFast `/heroes/stats` чи офіційна сторінка): фільтр мапи, параметри рангу/пристрою, ліміти запитів, формат відповіді. Висновки в `docs/adr/0001-stats-source.md` | V | — |
| 0.6 [#10](https://github.com/kubarskijj/Overwatch-Tracker/issues/10) | Налаштування GitHub: мітки з CONTRIBUTE.md, шаблон PR, захист гілки `main` (PR + 1 approve + зелений CI, тільки squash) | D | 0.3 |
| 0.7 [#36](https://github.com/kubarskijj/Overwatch-Tracker/issues/36) | Перенести дошку в акаунт власника репозиторію, прив'язати до репозиторію, дати V права адміна | D | — |

✅ Готово, коли: порожнє вікно застосунку відкривається; CI зелений; контракт і джерело даних погоджені.

### M1 — Модель даних і каркас UI (тиждень 2)

| # | Задача | Хто | Залежить від |
|---|---|---|---|
| 1.1 [#11](https://github.com/kubarskijj/Overwatch-Tracker/issues/11) | Статичні дані: `data/static/heroes.json`, `maps.json`, `patches.json` | D | 0.5 |
| 1.2 [#12](https://github.com/kubarskijj/Overwatch-Tracker/issues/12) | Схема SQLite + міграції; репозиторії для героїв/мап/патчів/статистики | V | 0.1 |
| 1.3 [#13](https://github.com/kubarskijj/Overwatch-Tracker/issues/13) | Доменні типи Rust + `meta_score()` з юніт-тестами | V | 0.4 |
| 1.4 [#14](https://github.com/kubarskijj/Overwatch-Tracker/issues/14) | Команда `get_catalog` (наповнення БД зі статичних JSON при першому запуску) | V | 1.1, 1.2 |
| 1.5 [#15](https://github.com/kubarskijj/Overwatch-Tracker/issues/15) | `tokens.css` + базові стилі з DESIGN.md | ✅ | 0.1 |
| 1.6 [#16](https://github.com/kubarskijj/Overwatch-Tracker/issues/16) | Типізовані обгортки `lib/api` + мок-реалізація з фікстурами | D | 0.4 |
| 1.7 [#17](https://github.com/kubarskijj/Overwatch-Tracker/issues/17) | `lib/domain`: тір за перцентилем, форматування рейтів/дельт, з тестами Vitest | D | 0.4 |
| 1.8 [#18](https://github.com/kubarskijj/Overwatch-Tracker/issues/18) | `lib/i18n` (en, uk) з початковими ключами | D | 0.1 |

✅ Готово, коли: бекенд віддає каталог; у фронтенду є токени, API-клієнт (на моках) і протестовані доменні функції.

### M2 — Конвеєр статистики і головний екран (тижні 3–4)

| # | Задача | Хто | Залежить від |
|---|---|---|---|
| 2.1 [#19](https://github.com/kubarskijj/Overwatch-Tracker/issues/19) | Трейт `StatsSource` + реалізація для обраного джерела; тести на записаних фікстурах | V | 0.5, 1.3 |
| 2.2 [#20](https://github.com/kubarskijj/Overwatch-Tracker/issues/20) | Обмеження частоти запитів, загальний User-Agent, перетворення помилок в `AppError` | V | 2.1 |
| 2.3 [#21](https://github.com/kubarskijj/Overwatch-Tracker/issues/21) | Сервіс знімків: позначка поточним патчем, збереження в БД; команда `refresh_stats` | V | 1.2, 2.1 |
| 2.4 [#22](https://github.com/kubarskijj/Overwatch-Tracker/issues/22) | Команда `get_map_meta` з TTL (`isStale`) і дельтами відносно попереднього патча | V | 2.3 |
| 2.5 [#23](https://github.com/kubarskijj/Overwatch-Tracker/issues/23) | Макет: `TopBar` (селекти), `MapSidebar` (пошук, групи, клавіатура) | D | 1.5, 1.6 |
| 2.6 [#24](https://github.com/kubarskijj/Overwatch-Tracker/issues/24) | `RoleColumn`, `HeroRow`, `TierBadge`, `Delta`; вкладки при ширині < 1100 px | D | 1.7 |
| 2.7 [#25](https://github.com/kubarskijj/Overwatch-Tracker/issues/25) | Стор застосунку (`*.svelte.ts`): обрані патч/мапа/фільтри, зберігаються між запусками | D | 1.6 |

✅ Готово, коли: бекенд повертає реальну мету для мапи; UI рендерить повний головний екран на мок-даних.

### M3 — Інтеграція (тиждень 5)

| # | Задача | Хто | Залежить від |
|---|---|---|---|
| 3.1 [#26](https://github.com/kubarskijj/Overwatch-Tracker/issues/26) | 🔗 Переключити `lib/api` з моку на реальні команди; разом виправити розбіжності контракту | V (D рев'юїть) | 2.4, 2.7 |
| 3.2 [#27](https://github.com/kubarskijj/Overwatch-Tracker/issues/27) | Стани UI: перший запуск, банер застарілих даних, оновлення, офлайн/помилка, порожньо — за DESIGN.md | D | 3.1 |
| 3.3 [#28](https://github.com/kubarskijj/Overwatch-Tracker/issues/28) | Завантаження портретів героїв + кеш на диску (WebP), віддача в UI | V | 1.4 |
| 3.4 [#29](https://github.com/kubarskijj/Overwatch-Tracker/issues/29) | Стартові знімки: отримати поточний патч для всіх мап → `data/snapshots/<patch>.json`; імпорт при першому запуску | V | 2.3 |
| 3.5 [#30](https://github.com/kubarskijj/Overwatch-Tracker/issues/30) | Екран About: джерело, останнє оновлення, дисклеймер, версія | D | 3.1 |

✅ Готово, коли: наскрізний сценарій працює на реальних даних, офлайн після першого оновлення.

### M4 — Стабілізація і реліз бети (тиждень 6)

| # | Задача | Хто | Залежить від |
|---|---|---|---|
| 4.1 [#31](https://github.com/kubarskijj/Overwatch-Tracker/issues/31) | Перевірка продуктивності щодо лімітів (RAM у простої, холодний старт, перемикання < 100 мс, розмір інсталятора); виправити регресії; результати в PR | V | 3.x |
| 4.2 [#32](https://github.com/kubarskijj/Overwatch-Tracker/issues/32) | Перевірка доступності: порядок фокусу, рамка фокусу, гарячі клавіші (`Ctrl+K`, `Ctrl+R`, `1/2/3`), контраст | D | 3.2 |
| 4.3 [#33](https://github.com/kubarskijj/Overwatch-Tracker/issues/33) | Workflow релізу: GitHub Action збирає Windows-інсталятор на тег `v*` | V | 0.3 |
| 4.4 [#34](https://github.com/kubarskijj/Overwatch-Tracker/issues/34) | Версія 0.1.0, changelog, тег, GitHub Release | V + D | 4.1–4.3 |
| 4.5 [#35](https://github.com/kubarskijj/Overwatch-Tracker/issues/35) | Перехресне тестування: кожен тестує частину іншого на своєму ПК і заводить баги | V + D | 3.x |

✅ Готово, коли: інсталятор `v0.1.0` опубліковано; усі ліміти дотримано.

## Карта залежностей

```
0.1 ─┬─ 0.2 ─ 0.3 ─ 0.6 ─ 0.7
     ├─ 1.2 ─┬─ 1.4 ──────────────── 3.3
     │       └─ 2.3 ─ 2.4 ─┐
0.5 ─┴─ 1.1  2.1 ─ 2.2     │
0.4 ─┬─ 1.3 ─ 2.1          ├─ 🔗 3.1 ─ 3.2 ─ 4.2
     ├─ 1.6 ─ 2.5, 2.7 ────┘          └ 3.5
     └─ 1.7 ─ 2.6
```

Критичний шлях: **0.5 (spike джерела даних) → 2.1 → 2.3 → 2.4 → 3.1**. Якщо spike покаже, що
придатного фільтра мапи немає, переплановуємо до M2 (запасний варіант: парсити офіційну сторінку напряму).

## Командні ритуали

- **Асинхронний daily** (у чаті, 2 рядки): що зроблено / що роблю / що блокує.
- **Щотижнева зустріч** (30 хв): демо змердженого, закриття етапу або перенесення задач, оновлення цього плану.
- **Issues:** кожна задача вище стає issue з міткою `area:*` і milestone; береш задачу, призначивши себе.
- **Рев'ю** протягом 24 год (CONTRIBUTE.md §6). Інтеграційні PR (🔗) рев'юять обидва.
- **Зміни контракту:** PR у `docs/api.md` + Rust DTO і TS-типи в тому ж PR.

## Ризики

| Ризик | Вплив | Як зменшуємо |
|---|---|---|
| У джерела немає фільтра мапи або змінився формат | Блокує M2 | Спершу spike 0.5; трейт `StatsSource` дозволяє замінити джерело; записані фікстури в тестах |
| Джерело обмежує / блокує запити | Оновлення не працює | Кеш (TTL 6 год), обмеження частоти, стартові знімки в комплекті із застосунком |
| Визначення поточного патча | Неправильні позначки знімків | У беті ведемо `patches.json` вручну; знімок бере останній патч із `releasedAt ≤ дата отримання` |
| Розходження контракту між Rust і TS | Помилки під час роботи | PR контракту змінюють обидві сторони; пізніше розглянути генерацію TS-типів (напр. `ts-rs`) |
| Хтось недоступний | Етап зсувається | Маленькі PR, актуальна документація, будь-хто може взяти будь-яке відкрите issue |

## Поза рамками бети

Профілі гравців, історія матчів, сторінки героїв, графіки історії, оверлей, автооновлення, збірки для macOS/Linux.
Ідеї записуємо в issues з мітками `type:feat` + `later`.
