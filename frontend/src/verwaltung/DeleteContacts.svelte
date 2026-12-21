<script module lang="ts">
  export type ContactRef = { id: number; email: string };
  /** What the server did: see `removal::delete_contacts`. */
  export type ContactDeletion = {
    deleted: number;
    blocked: number;
    other_newsletters: ContactRef[];
    in_flight: ContactRef[];
    missing: number;
  };

  const recipients = (n: number) => `${n} Empfänger`;
  const addresses = (n: number) => (n === 1 ? '1 Adresse' : `${n} Adressen`);
  const list = (refs: ContactRef[]) => refs.map((r) => r.email).join(', ');

  /** The result in words; a warning if not everything that was ticked is gone. */
  export function deletionMessage(d: ContactDeletion): { art: 'ok' | 'warnung'; text: string } {
    const parts = [d.deleted ? `${recipients(d.deleted)} gelöscht.` : 'Nichts gelöscht.'];
    if (d.blocked) parts.push(`${addresses(d.blocked)} gesperrt: Sie lassen sich nicht wieder importieren oder eintragen.`);
    if (d.other_newsletters.length)
      parts.push(`Nicht gelöscht, weil auch bei einem Newsletter angemeldet, für den Ihnen das Recht fehlt: ${list(d.other_newsletters)}.`);
    if (d.in_flight.length)
      parts.push(`Nicht gelöscht, weil gerade eine Mail an sie unterwegs ist: ${list(d.in_flight)}. Bitte in ein paar Minuten noch einmal versuchen.`);
    if (d.missing) parts.push(`${recipients(d.missing)} gab es nicht mehr.`);
    const warn = d.other_newsletters.length || d.in_flight.length || d.missing;
    return { art: warn ? 'warnung' : 'ok', text: parts.join(' ') };
  }

  /** The message survives the way from the detail page back to the list. */
  export const deletionNotice = $state<{ value: { art: 'ok' | 'warnung'; text: string } | null }>({ value: null });
</script>

<script lang="ts">
  // "Delete" for one recipient or several: asks with the number first, and deleting is for good.
  import { Trash2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, zahl } from './api.svelte';
  import Meldung from './Meldung.svelte';

  let { ids, filter, count, emails = [], variant = 'destructive', ondone }: {
    /** Ticked recipients; empty when `filter` stands for all hits of the list. */
    ids: number[];
    filter?: Record<string, unknown>;
    count: number;
    /** The ticked addresses, as far as the page knows them. */
    emails?: string[];
    variant?: 'destructive' | 'outline';
    ondone: (result: ContactDeletion) => unknown;
  } = $props();

  let open = $state(false);
  let block = $state(false);
  let running = $state(false);
  let error = $state<string | null>(null);
  const shown = $derived(emails.slice(0, 5));
  const one = $derived(count === 1);

  async function remove() {
    running = true;
    error = null;
    const r = await anfrage<ContactDeletion>('POST', 'contacts/delete', filter ? { filter, block, confirm: true } : { contacts: ids, block, confirm: true });
    running = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    open = false;
    await ondone(r.daten);
  }
</script>

<Button type="button" {variant} class={variant === 'outline' ? 'text-destructive hover:text-destructive' : ''} onclick={() => { error = null; block = false; open = true; }}>
  <Trash2 size={16} aria-hidden="true" />Löschen
</Button>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    <Dialog.Header>
      <Dialog.Title>{one ? 'Empfänger löschen?' : `${zahl(count)} Empfänger löschen?`}</Dialog.Title>
      <Dialog.Description>Das lässt sich nicht rückgängig machen.</Dialog.Description>
    </Dialog.Header>
    {#if shown.length}
      <ul class="m-0 grid max-h-[30dvh] min-w-0 list-none gap-1 overflow-y-auto rounded-xl border p-3 text-sm [overflow-wrap:anywhere]" aria-label="Diese Adressen werden gelöscht">
        {#each shown as email (email)}<li class="font-medium">{email}</li>{/each}
        {#if count > shown.length}<li class="text-muted-foreground">und {zahl(count - shown.length)} weitere</li>{/if}
      </ul>
    {/if}
    <div class="grid gap-2 text-sm">
      <p class="m-0">{one ? 'Die Adresse verschwindet' : 'Die Adressen verschwinden'} ganz aus der Liste, mit Verlauf, Tags und Einwilligungsnachweis. In Berichten bleiben nur Zahlen.</p>
      <p class="m-0 text-muted-foreground">{one ? 'Soll die Person' : 'Sollen sie'} nur keine Mails mehr bekommen? Dann besser abmelden: {one ? 'Sie bleibt' : 'Sie bleiben'} als „abgemeldet“ in der Liste, und der Nachweis bleibt erhalten.</p>
    </div>
    <label class="flex items-start gap-2 rounded-xl border p-3 text-sm">
      <Checkbox bind:checked={block} class="mt-0.5" />
      <span>
        <span class="font-medium">{one ? 'Adresse sperren' : 'Adressen sperren'}, damit sie nicht erneut importiert oder eingetragen {one ? 'wird' : 'werden'}</span>
        <span class="mt-1 block text-muted-foreground">Gespeichert wird nur ein Prüfwert, nicht die Adresse. Aufheben lässt sich die Sperre beim Hinzufügen der Adresse.</span>
      </span>
    </label>
    {#if error}<Meldung>Nichts wurde gelöscht. {error}</Meldung>{/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      <Button type="button" variant="destructive" disabled={running} onclick={remove}>{running ? 'Wird gelöscht …' : one ? 'Endgültig löschen' : `${zahl(count)} Empfänger endgültig löschen`}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
