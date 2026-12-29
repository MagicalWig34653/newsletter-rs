// Saves a draft by itself: a moment after the last change, one request at a time, and again after a failure.

export type SaveState = 'saved' | 'pending' | 'saving' | 'failed' | 'invalid' | 'conflict';
export type SaveResult = 'saved' | 'failed' | 'invalid' | 'conflict';

const PAUSE = 1000;
const RETRY = 10000;

export class Autosave {
  state = $state<SaveState>('saved');
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Promise<unknown> | null = null;
  #stopped = false;
  /** Told once everything is stored; also works after the page is gone, where no effect can be set up. */
  onsaved: (() => void) | null = null;
  #dirty: () => boolean;
  #save: () => Promise<SaveResult>;

  constructor(dirty: () => boolean, save: () => Promise<SaveResult>) {
    this.#dirty = dirty;
    this.#save = save;
  }

  /** Call after every change of the content. */
  changed() {
    if (this.#stopped) return;
    // A conflict waits for the person; a failed save keeps its message and its own retry.
    if (this.state === 'conflict' || (this.state === 'failed' && this.#dirty())) return;
    clearTimeout(this.#timer);
    if (!this.#dirty()) {
      if (!this.#running) this.#stored();
      return;
    }
    this.state = 'pending';
    this.#timer = setTimeout(() => void this.run(), PAUSE);
  }

  /** Saves now. False if the content is not stored. `force`: also when nothing changed (the person pressed save). */
  async run(force = false): Promise<boolean> {
    clearTimeout(this.#timer);
    while (this.#running) await this.#running;
    if (this.#stopped || this.state === 'conflict') return false;
    if (!force && !this.#dirty()) {
      this.#stored();
      return true;
    }
    if (this.state !== 'failed') this.state = 'saving';
    const request = this.#save();
    this.#running = request;
    const result = await request;
    this.#running = null;
    if (this.#stopped) return false;
    if (result === 'saved') {
      this.state = 'saved';
      // Typed on while the request was under way.
      if (this.#dirty()) this.changed();
      else this.#stored();
    } else {
      this.state = result;
      clearTimeout(this.#timer);
      if (result === 'failed') this.#timer = setTimeout(() => void this.run(), RETRY);
    }
    return result === 'saved';
  }

  #stored() {
    this.state = 'saved';
    this.onsaved?.();
  }

  /** Everything typed so far is stored before an action that depends on it. */
  async flush(): Promise<boolean> {
    while (this.#dirty()) if (!(await this.run())) return false;
    return true;
  }

  get stopped() {
    return this.#stopped;
  }

  /** Another instance has taken over: no further attempts. */
  stop() {
    clearTimeout(this.#timer);
    this.#stopped = true;
  }

  /** The content on screen is the stored one again (loaded anew). */
  reset() {
    clearTimeout(this.#timer);
    this.state = 'saved';
  }
}
