/** Shared types of the domain cards on „Domains & Website“ (card 3E4351D2). */

export type Purpose = 'sender' | 'links' | 'website';

export type EntryState = 'found' | 'missing' | 'wrong' | 'warning' | 'open' | 'unchecked' | 'not_needed';

export type DomainEntry = {
  id: string;
  title: string;
  type: string;
  host: string;
  value: string | null;
  needs_sender?: boolean;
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

/** The key is made with the sender: before that there is no entry that could be confirmed or missing. */
export const entryWord = (e: DomainEntry) => (e.needs_sender ? 'folgt später' : STATE_WORD[e.state]);

const concrete = (e: DomainEntry) => !e.host.startsWith('<');

/** The entries still to do, as text for the person who manages the domain; empty if there is nothing to hand over. */
export function entriesText(d: Domain): string {
  const open = d.entries.filter((e) => e.value && concrete(e) && !['found', 'not_needed', 'unchecked'].includes(e.state));
  if (!open.length) return '';
  const blocks = open.map((e) =>
    [`${e.title}${e.optional ? ' (freiwillig)' : ''}`, `Art: ${e.type}`, `Name: ${e.host}`, `Wert: ${e.value}`, e.hint].filter(Boolean).join('\n'),
  );
  const later = d.entries.some((e) => e.needs_sender) ? ['Der Eintrag für die Unterschrift (DKIM) folgt später.'] : [];
  return [`Bitte diese DNS-Einträge für ${d.name} anlegen:`, ...blocks, ...later].join('\n\n') + '\n';
}

export function cardState(d: Domain): { tone: 'ok' | 'bad' | 'open'; word: string } {
  if (d.state === 'ok') return { tone: 'ok', word: 'eingerichtet' };
  if (d.state === 'missing')
    return { tone: 'bad', word: d.problems === 1 ? '1 Eintrag fehlt oder ist falsch' : `${d.problems} Einträge fehlen oder sind falsch` };
  if (d.state === 'open') {
    const onlyKey = d.entries.every((e) => e.optional || e.state !== 'open' || e.needs_sender);
    return { tone: 'open', word: onlyKey ? 'wartet auf Absender' : 'nicht bestätigt' };
  }
  return { tone: 'open', word: d.checked_at && !d.stale ? 'nicht geprüft' : 'noch nicht geprüft' };
}
