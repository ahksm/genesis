// Календарь мира на странице: даты по календарному дню, месяцы, времена года.
// Названия месяцев и дней в месяцах присылает сервер (/v1/world, calendar).

import type { Calendar, SeasonId } from './api';
import { pad2 } from './format';

/** Короткие названия месяцев для осей графиков. */
export const MONTH_SHORT = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
/** Они же после числа: «12 мая», «3 янв». */
export const MONTH_SHORT_OF = MONTH_SHORT;

export interface CalDate {
  year: number;
  /** 1–12 */
  month: number;
  day: number;
  /** День года от 0. */
  doy: number;
}

export class WorldCalendar {
  readonly cal: Calendar;
  readonly daysPerYear: number;
  /** Номер первого дня каждого месяца в году, от 0. */
  private readonly monthStart: number[] = [];

  constructor(cal: Calendar) {
    this.cal = cal;
    this.daysPerYear = cal.days_per_year > 0 ? cal.days_per_year : 365;
    let acc = 0;
    for (const m of cal.months) {
      this.monthStart.push(acc);
      acc += m.days;
    }
  }

  /** Календарный день (дней с 1 января 1-го года) → дата. */
  date(calendarDay: number): CalDate {
    const cd = Math.max(0, Math.floor(calendarDay));
    const year = Math.floor(cd / this.daysPerYear) + 1;
    const doy = cd % this.daysPerYear;
    let month = 1;
    for (let i = this.monthStart.length - 1; i >= 0; i--) {
      if (doy >= (this.monthStart[i] ?? 0)) {
        month = i + 1;
        break;
      }
    }
    return { year, month, day: doy - (this.monthStart[month - 1] ?? 0) + 1, doy };
  }

  /** «12 April, year 1» */
  dateText(calendarDay: number): string {
    const d = this.date(calendarDay);
    return `${d.day} ${this.cal.months[d.month - 1]?.genitive ?? ''}, year ${d.year}`;
  }

  /** «12 Apr, yr 1» — for tables. */
  compactText(calendarDay: number): string {
    const d = this.date(calendarDay);
    return `${d.day} ${MONTH_SHORT[d.month - 1] ?? ''}, yr ${d.year}`;
  }

  /** «12 April, year 1, 06:00»; minuteOfDay — от полуночи. */
  dateTimeText(calendarDay: number, minuteOfDay: number): string {
    const m = Math.max(0, Math.floor(minuteOfDay));
    return `${this.dateText(calendarDay)}, ${pad2(Math.floor(m / 60) % 24)}:${pad2(m % 60)}`;
  }

  /** «12 Apr» — for chart axes. */
  shortText(calendarDay: number): string {
    const d = this.date(calendarDay);
    return `${d.day} ${MONTH_SHORT_OF[d.month - 1] ?? ''}`;
  }

  /** Календарный день первого числа месяца. */
  monthStartDay(year: number, month: number): number {
    return (year - 1) * this.daysPerYear + (this.monthStart[month - 1] ?? 0);
  }

  season(month: number): SeasonId {
    return this.cal.months[month - 1]?.season ?? 'spring';
  }

  seasonName(id: SeasonId): string {
    return this.cal.seasons.find((s) => s.id === id)?.name ?? '';
  }
}
