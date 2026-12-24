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
  onMount(() => {
    leave.ask = question;
  });
  onDestroy(() => {
    if (leave.ask === question) leave.ask = null;
  });

  async function send(body: Record<string, string | boolean>, done = 'Gespeichert.', keep = false) {
    running = true;
    message = null;
    const r = await anfrage('POST', 'settings', body);
    running = false;
    if (r.status !== 200) {
      message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    await Promise.all([reload(), sitzungLaden()]);
    // `keep`: something beside the fields was saved; what is typed and not yet saved stays.
    if (!keep) {
      Object.assign(values, read());
      base = JSON.stringify(values);
    }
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
