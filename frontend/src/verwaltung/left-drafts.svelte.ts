// A draft left while its last change is not stored yet (saving failed or has no answer). The page that was left hands
// over what it holds: every other page says so and leads back, and the editor takes the typed content over again.
// Kept in memory, so only for this tab and until it is reloaded.
import { app } from './api.svelte';
import type { Autosave } from './draft-autosave.svelte';

/** How long a save may be under way before the person is told. */
export const GRACE_MS = 3000;

type Owner = { user: number; newsletter: number };

export class LeftDraft<T> {
  /** Saving takes long enough to be mentioned. */
  slow = $state(false);
  /** The person has seen the note, so they are also told once it is stored. */
  told = false;
  end: () => void = () => {};
  /** Words typed under „Text ändern“ have not reached the content yet: nothing to take over so far. */
  arriving = false;

  constructor(
    readonly id: string,
    readonly owner: Owner,
    readonly autosave: Autosave,
    /** Everything the editor needs to show the draft again, read at the moment it is asked for. */
    readonly snapshot: () => T,
    readonly subject: () => string,
    /** Why the last attempt failed, in words. */
    readonly reason: () => string,
  ) {}

  get visible() {
    const s = this.autosave.state;
    return s === 'failed' || s === 'conflict' || s === 'invalid' || this.slow;
  }
}

const same = (a: Owner, b: Owner) => a.user === b.user && a.newsletter === b.newsletter;
const current = (): Owner | null => (app.sitzung?.mandant ? { user: app.sitzung.benutzer.id, newsletter: app.sitzung.mandant.id } : null);

class LeftDrafts {
  #all = $state.raw<LeftDraft<unknown>[]>([]);
  /** Stored after the person was told otherwise; shown on the page that is open then. */
  stored = $state.raw<{ subject: string; path: string } | null>(null);
  /** Counts the drafts stored after they were left, so a list can load anew. */
  storedCount = $state(0);

  /** Those of the signed-in person in the chosen newsletter. */
  get list() {
    const now = current();
    return now ? this.#all.filter((e) => same(e.owner, now)) : [];
  }

  /** Something typed exists only in this tab. */
  get holds() {
    return this.#all.length > 0;
  }

  hold<T>(entry: LeftDraft<T>) {
    this.drop(entry.id);
    this.#all = [...this.#all, entry];
    const timer = setTimeout(() => (entry.slow = true), GRACE_MS);
    entry.autosave.onsaved = () => {
      if (entry.told) this.stored = { subject: entry.subject(), path: app.pfad };
      this.storedCount++;
      this.drop(entry.id);
    };
    entry.end = () => {
      clearTimeout(timer);
      entry.autosave.onsaved = null;
    };
  }

  /** The editor takes over: the old page stops saving. Not while words are still arriving; then the old page finishes
   *  its save and the editor reads the result. */
  take<T>(id: string): T | null {
    const entry = this.list.find((e) => e.id === id);
    if (!entry || entry.arriving) return null;
    const content = entry.snapshot() as T;
    this.drop(id);
    return content;
  }

  drop(id: string) {
    for (const e of this.#all.filter((e) => e.id === id)) {
      e.end();
      e.autosave.stop();
    }
    this.#all = this.#all.filter((e) => e.id !== id);
  }

  /** After sign-out nothing is kept; after a sign-in nothing of another person. */
  keepOnly(user: number | null) {
    for (const e of this.#all.filter((e) => e.owner.user !== user)) this.drop(e.id);
  }
}

export const leftDrafts = new LeftDrafts();

/** Asked before something drops the whole tab's content (sign-out, newsletter switch). */
export function mayDropLeftDrafts(): boolean {
  return !leftDrafts.holds || confirmDrop();
}

export function confirmDrop(): boolean {
  return confirm('Eine Änderung an einem Entwurf ist noch nicht gespeichert und geht dabei verloren. Trotzdem fortfahren?');
}
