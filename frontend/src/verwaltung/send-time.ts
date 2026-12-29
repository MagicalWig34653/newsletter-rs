// The chosen send time. Day and time are German wall-clock time, whatever zone the computer is in; the server
// reads a time without an offset the same way.
export type SendTime = { when: 'now' | 'later'; day: string; time: string };

const germanNow = () => new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeStyle: 'short', timeZone: 'Europe/Berlin' }).format(new Date()).replace(' ', 'T');

/** Tomorrow 08:00 as the first proposal. */
export function proposal(when: SendTime['when'] = 'now'): SendTime {
  const tomorrow = new Date(`${germanNow().slice(0, 10)}T12:00:00Z`);
  tomorrow.setUTCDate(tomorrow.getUTCDate() + 1);
  return { when, day: tomorrow.toISOString().slice(0, 10), time: '08:00' };
}

/** The fields of a stored (UTC) time, on the German clock. */
export function fromStored(stored: string): SendTime {
  const german = new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeStyle: 'short', timeZone: 'Europe/Berlin' }).format(new Date(`${stored.replace(/Z$/, '')}Z`));
  return { when: 'later', day: german.slice(0, 10), time: german.slice(11, 16) };
}

const complete = (t: SendTime) => t.day !== '' && t.time !== '';

/** An empty or half filled field counts as not yet a time. */
export const pastTime = (t: SendTime) => t.when === 'later' && complete(t) && `${t.day}T${t.time}` <= germanNow();

export const usable = (t: SendTime) => t.when === 'now' || (complete(t) && !pastTime(t));

/** What the server gets: `null` for now. */
export const sendAt = (t: SendTime) => (t.when === 'now' ? null : `${t.day}T${t.time}`);

/** „Mo., 28.12., 08:00 Uhr“ for a button. */
export function spoken(t: SendTime): string {
  if (!complete(t)) return '';
  const day = new Date(`${t.day}T12:00:00Z`).toLocaleDateString('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit', timeZone: 'UTC' });
  return `${day}, ${t.time} Uhr`;
}
