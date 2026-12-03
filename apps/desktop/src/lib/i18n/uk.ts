import type { Messages } from './en';

/** Ukrainian UI strings. Keys and placeholders mirror `en`. */
export const uk: Messages = {
  'role.tank': 'Танк',
  'role.damage': 'Шкода',
  'role.support': 'Підтримка',

  'mode.control': 'Контроль',
  'mode.escort': 'Супровід',
  'mode.hybrid': 'Гібрид',
  'mode.push': 'Штовхання',
  'mode.flashpoint': 'Гаряча точка',
  'mode.clash': 'Сутичка',

  'rank.all': 'Усі ранги',
  'rank.bronze': 'Бронза',
  'rank.silver': 'Срібло',
  'rank.gold': 'Золото',
  'rank.platinum': 'Платина',
  'rank.emerald': 'Смарагд',
  'rank.diamond': 'Діамант',
  'rank.master': 'Майстер',
  'rank.grandmaster': 'Грандмайстер',

  'input.pc': 'ПК',
  'input.console': 'Консоль',

  'region.europe': 'Європа',
  'region.americas': 'Америка',
  'region.asia': 'Азія',

  'filter.patch': 'Патч',
  'filter.rank': 'Ранг',
  'filter.input': 'Пристрій',
  'filter.region': 'Регіон',

  'action.refresh': 'Оновити',
  'action.showLatestPatch': 'Показати останній патч',
  'action.back': 'Назад до мети',

  'maps.title': 'Мапи',
  'maps.search': 'Пошук мап',
  'maps.noResults': 'Мап не знайдено',

  'stat.winRate': 'Відсоток перемог',
  'stat.pickRate': 'Частота вибору',
  'stat.lowSample': 'Мала вибірка: дані можуть бути неточними',
  'stat.fetchedAt': 'Отримано {time}',
  'tier.label': 'Тір {tier}',
  'roles.label': 'Ролі',

  'status.loading': 'Завантаження статистики…',
  'status.refreshing': 'Оновлення…',
  'status.updatedAt': 'Оновлено {time}',
  'status.stale': 'Статистиці понад 6 годин.',
  'status.showingCached': 'Показано збережену статистику.',
  'status.empty': 'Немає статистики для цієї мапи в патчі {patch}.',

  'error.invalid-input': 'Некоректний запит.',
  'error.network': 'Немає з’єднання.',
  'error.rate-limited': 'Забагато запитів. Спробуйте за хвилину.',
  'error.source-unavailable': 'Джерело статистики недоступне.',
  'error.source-format': 'Джерело статистики змінило формат.',
  'error.storage': 'Не вдалося прочитати або зберегти локальні дані.',
  'error.internal': 'Щось пішло не так.',

  'about.title': 'Про застосунок',
  'about.version': 'Версія {version}',
  'about.sourceLabel': 'Джерело даних',
  'about.never': 'ще не було',
  'about.source': 'Дані: офіційна статистика героїв Overwatch.',
  'about.lastRefresh': 'Останнє оновлення: {time}',
  'about.disclaimer':
    'Фанатський інструмент, не пов’язаний із Blizzard Entertainment і не схвалений нею. Overwatch і зображення героїв є торговельними марками Blizzard Entertainment, Inc.',
};
