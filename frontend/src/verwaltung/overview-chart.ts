// Data and wording for the three charts of the overview: types of `GET /admin/api/overview/series`, the labels
// on the axes, and the sentences for screen readers. One place, so tile, large view and table say the same.
import { germanDay, zahl } from './api.svelte';

export type Range = '30d' | '12m' | 'all';
export type Send = { id: number; subject: string; approved_at: string; delivered: number; failed: number };
export type Series = {
  range: Range;
  unit: 'day' | 'month';
  subscribers: { date: string; value: number }[];
  changes: { date: string; signups: number; unsubscribes: number }[];
  /** `null` without the right to read sends. */
  sends: Send[] | null;
};

/** One position on the x axis with its values (one per series). */
export type Point = { key: string; axis: string; title: string; row: string; values: number[]; extra?: string };

const MONTH_SHORT = new Intl.DateTimeFormat('de-DE', { month: 'short', timeZone: 'UTC' });
const MONTH_SHORT_YEAR = new Intl.DateTimeFormat('de-DE', { month: 'short', year: '2-digit', timeZone: 'UTC' });
const MONTH_LONG = new Intl.DateTimeFormat('de-DE', { month: 'long', year: 'numeric', timeZone: 'UTC' });
const DAY_SHORT = new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'short', timeZone: 'UTC' });
const DAY_ROW = new Intl.DateTimeFormat('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit', year: 'numeric', timeZone: 'UTC' });
const DAY_LONG = new Intl.DateTimeFormat('de-DE', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

/** `2026-12-04` or `2026-12` as a date in UTC (the server counts days and months in UTC). */
function utc(date: string): Date {
  const [y, m, d] = date.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d ?? 1));
}

export function axisLabel(date: string, unit: Series['unit'], withYear = false): string {
  return unit === 'day' ? DAY_SHORT.format(utc(date)) : (withYear ? MONTH_SHORT_YEAR : MONTH_SHORT).format(utc(date));
}

export function longLabel(date: string, unit: Series['unit']): string {
  return (unit === 'day' ? DAY_LONG : MONTH_LONG).format(utc(date));
}

/** The short form for the first column of the table: "So., 22.11.2026" stays on one line on a phone. */
export function rowLabel(date: string, unit: Series['unit']): string {
  return (unit === 'day' ? DAY_ROW : MONTH_LONG).format(utc(date));
}

const spanYears = (dates: string[]) => new Set(dates.map((d) => d.slice(0, 4))).size > 1;

/** "3 neu · 1 abgemeldet", or "keine Änderung" instead of two zeros. */
export function changeSentence(signups: number, unsubscribes: number): string {
  if (!signups && !unsubscribes) return 'keine Änderung';
  return [signups && `${zahl(signups)} neu`, unsubscribes && `${zahl(unsubscribes)} abgemeldet`].filter(Boolean).join(' · ');
}

/** Subscribers over time as one line. */
export function subscriberPoints(s: Series): Point[] {
  const years = s.unit === 'month' && spanYears(s.subscribers.map((p) => p.date));
  const change = new Map(s.changes.map((c) => [c.date, c]));
  return s.subscribers.map((p) => {
    const c = change.get(p.date);
    return {
      key: p.date,
      axis: axisLabel(p.date, s.unit, years),
      title: longLabel(p.date, s.unit),
      row: rowLabel(p.date, s.unit),
      values: [p.value],
      extra: c ? changeSentence(c.signups, c.unsubscribes) : undefined,
    };
  });
}

/** New sign-ups and unsubscribes as two columns per day or month. */
export function changePoints(s: Series): Point[] {
  const years = s.unit === 'month' && spanYears(s.changes.map((p) => p.date));
  return s.changes.map((c) => ({
    key: c.date,
    axis: axisLabel(c.date, s.unit, years),
    title: longLabel(c.date, s.unit),
    row: rowLabel(c.date, s.unit),
    values: [c.signups, c.unsubscribes],
  }));
}

export const unitWord = (s: Series) => (s.unit === 'day' ? 'Tag' : 'Monat');

export const rangeText: Record<Range, string> = { '30d': 'den letzten 30 Tagen', '12m': 'den letzten 12 Monaten', all: 'der gesamten Zeit' };

/** Nice axis values (whole numbers): a few round steps that cover `min`..`max`. */
export function niceTicks(min: number, max: number, count = 3): number[] {
  if (min === max) {
    const pad = Math.max(1, Math.ceil(Math.abs(max) * 0.05));
    min -= pad;
    max += pad;
  }
  const rough = (max - min) / Math.max(1, count - 1);
  const pow = 10 ** Math.floor(Math.log10(rough));
  // Everything counted here is whole people or mails, so the axis never shows "0,5".
  const step = Math.max(1, Math.ceil([1, 2, 2.5, 5, 10].map((f) => f * pow).find((s) => s >= rough) ?? 10 * pow));
  const from = Math.floor(min / step) * step;
  const ticks: number[] = [];
  for (let v = from; v < max + step * 0.999; v += step) ticks.push(Math.round(v * 1000) / 1000);
  return ticks;
}

// ---------------------------------------------------------------- Text for screen readers

export function subscribersText(s: Series): string {
  const p = s.subscribers;
  if (!p.length) return 'Angemeldete Empfänger: Es gibt noch keine Daten.';
  const first = p[0];
  const last = p[p.length - 1];
  const values = p.map((x) => x.value);
  return `Angemeldete Empfänger von ${longLabel(first.date, s.unit)} bis ${longLabel(last.date, s.unit)}: von ${zahl(first.value)} auf ${zahl(last.value)}. Niedrigster Wert ${zahl(Math.min(...values))}, höchster ${zahl(Math.max(...values))}.`;
}

export function changesText(s: Series): string {
  const c = s.changes;
  if (!c.length) return 'Anmeldungen und Abmeldungen: Es gibt noch keine Daten.';
  const signups = c.reduce((n, x) => n + x.signups, 0);
  const left = c.reduce((n, x) => n + x.unsubscribes, 0);
  return `Neue Anmeldungen und Abmeldungen je ${unitWord(s)} von ${longLabel(c[0].date, s.unit)} bis ${longLabel(c[c.length - 1].date, s.unit)}: zusammen ${zahl(signups)} neue Anmeldungen und ${zahl(left)} Abmeldungen.`;
}

export function sendsText(sends: Send[]): string {
  if (!sends.length) return 'Letzte Versände: Im Zeitraum wurde nichts verschickt.';
  const delivered = sends.reduce((n, x) => n + x.delivered, 0);
  const failed = sends.reduce((n, x) => n + x.failed, 0);
  return `Letzte ${sends.length === 1 ? 'Versand' : `${sends.length} Versände`}: zusammen ${zahl(delivered)} zugestellt und ${zahl(failed)} gescheitert.`;
}

export function sendDate(s: Send): string {
  // A single send has a moment, not a bucket: the German calendar day, as everywhere else.
  return DAY_SHORT.format(utc(germanDay(new Date(`${s.approved_at}Z`))));
}
