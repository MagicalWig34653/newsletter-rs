// One form per category: its own values, its own save, and a question before unsaved changes are left.
import { onDestroy, onMount } from 'svelte';
import { anfrage, leave, sitzungLaden } from '../api.svelte';

export function categoryForm<T extends Record<string, string | boolean>>(read: () => T, reload: () => Promise<void>) {
  const values = $state(read());
  let base = $state(JSON.stringify(values));
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  const dirty = $derived(JSON.stringify(values) !== base);
  const question = () => !dirty || confirm('Ihre Änderungen sind noch nicht gespeichert. Trotzdem verlassen?');
  // Reload or closing the tab: the browser asks too.
  const unload = (e: BeforeUnloadEvent) => {
    if (dirty) e.preventDefault();
  };
  onMount(() => {
    leave.ask = question;
    window.addEventListener('beforeunload', unload);
  });
  onDestroy(() => {
    if (leave.ask === question) leave.ask = null;
    window.removeEventListener('beforeunload', unload);
  });

  async function send(body: Record<string, string | boolean>, done = 'Gespeichert.') {
    running = true;
    message = null;
    const r = await anfrage('POST', 'settings', body);
    running = false;
    if (r.status !== 200) {
      message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    await Promise.all([reload(), sitzungLaden()]);
    // What was sent or left as it was follows the server; what is typed beside it and not yet saved stays.
    const before = JSON.parse(base) as T;
    const fresh = read();
    for (const key of Object.keys(fresh) as (keyof T)[]) {
      if (key in body || (values as T)[key] === before[key]) (values as T)[key] = fresh[key];
    }
    base = JSON.stringify(fresh);
    message = { art: 'ok', text: done };
  }

  return {
    values,
    send,
    save(e: SubmitEvent) {
      e.preventDefault();
      void send(values);
    },
    get dirty() {
      return dirty;
    },
    get running() {
      return running;
    },
    get message() {
      return message;
    },
    /** The server names the field at the start of its message; the message is shown there as well. */
    error: (field: string) => (message?.art === 'fehler' && message.text.startsWith(field) ? message.text : null),
  };
}
export type CategoryForm = Omit<ReturnType<typeof categoryForm>, 'values'>;
