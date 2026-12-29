/** Shared types of the domain cards on „Domains & Website“ (card 3E4351D2). */

export type Purpose = 'sender' | 'links' | 'website';

export type EntryState = 'found' | 'missing' | 'wrong' | 'warning' | 'open' | 'unchecked' | 'not_needed';

export type DomainEntry = {
  id: string;
  title: string;
  type: string;
  host: string;
  value: string | null;
  hint: string | null;
  message: string;
  found: string[];
  optional: boolean;
  state: EntryState;
  last_state: EntryState | null;
  last_at: string | null;
};

export type Domain = {
  name: string;
  purposes: Purpose[];
  uses: string[];
  removable: boolean;
  state: 'ok' | 'missing' | 'open' | 'unchecked';
  problems: number;
  stale: boolean;
  checked_at: string | null;
  succeeded_at: string | null;
  entries: DomainEntry[];
};

export const STATE_WORD: Record<EntryState, string> = {
  found: 'gefunden',
  missing: 'fehlt',
  wrong: 'falsch',
  warning: 'bitte prüfen',
  open: 'nicht bestätigt',
  unchecked: 'nicht geprüft',
  not_needed: 'nicht nötig',
};

export const PURPOSES: { id: Purpose; title: string; text: string }[] = [
  { id: 'sender', title: 'Absender', text: 'Mails kommen von einer Adresse dieser Domain' },
  { id: 'links', title: 'Adresse in E-Mails', text: 'Links und Bilder laufen über diese Domain' },
  { id: 'website', title: 'Website', text: 'Anmeldeformulare auf dieser Website' },
];

export function cardState(d: Domain): { tone: 'ok' | 'bad' | 'open'; word: string } {
  if (d.state === 'ok') return { tone: 'ok', word: 'eingerichtet' };
  if (d.state === 'missing')
    return { tone: 'bad', word: d.problems === 1 ? '1 Eintrag fehlt oder ist falsch' : `${d.problems} Einträge fehlen oder sind falsch` };
  if (d.state === 'open') return { tone: 'open', word: 'nicht bestätigt' };
  return { tone: 'open', word: d.checked_at && !d.stale ? 'nicht geprüft' : 'noch nicht geprüft' };
}
