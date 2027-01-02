<script lang="ts">
  // The messages of the forms and the bot check in the newsletter's own words (card 7B2A7130): one line each, saved on
  // its own. Empty means the program's words.
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { adminRequest as request, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import Alert from '../Meldung.svelte';

  type Message = { key: string; label: string; usual: string; text: string | null; in_form: boolean };

  let messages = $state<Message[] | null>(null);
  let loadError = $state(false);
  let typed = $state<Record<string, string>>({});
  let busy = $state('');
  let result = $state<{ key: string; kind: 'ok' | 'fehler'; text: string } | null>(null);

  async function load() {
    loadError = false;
    const r = await request<{ messages: Message[] }>('GET', 'reader-messages');
    if (r.status !== 200) {
      loadError = true;
      return;
    }
    messages = r.data.messages;
    typed = Object.fromEntries(messages.map((m) => [m.key, m.text ?? m.usual]));
  }
  onMount(load);

  async function save(m: Message, text: string) {
    busy = m.key;
    result = null;
    const r = await request('POST', `reader-messages/${m.key}`, { text });
    busy = '';
    if (r.cancelled) return;
    if (r.status !== 200) {
      result = { key: m.key, kind: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte noch einmal versuchen.' };
      return;
    }
    const own = text.trim();
    m.text = own && own !== m.usual ? own : null;
    typed[m.key] = m.text ?? m.usual;
    result = { key: m.key, kind: 'ok', text: 'Gespeichert. Leser sehen ab sofort diese Meldung.' };
  }

  const groups = $derived([
    { title: 'Das Formular selbst', hint: 'Steht mit im Code der Formulare auf Websites. Nach einer Änderung den Code dort neu kopieren.', list: messages?.filter((m) => m.in_form) ?? [] },
    { title: 'Antworten nach dem Absenden', hint: 'Gilt sofort, ohne neuen Code.', list: messages?.filter((m) => !m.in_form) ?? [] },
  ]);
</script>

<a class="mb-3 inline-flex items-center gap-1 text-sm max-lg:min-h-11" href={href('/reader-mails')}><ArrowLeft size={16} aria-hidden="true" />Alle Mails und Seiten</a>
<PageHeader title="Meldungen im Formular" description="Was Leser beim Eintragen lesen. Jede Zeile lässt sich ändern." />

{#if loadError}
  <LoadError text="Die Meldungen konnten nicht geladen werden." erneut={load} />
{:else if messages === null}
  <Loading text="Meldungen werden geladen …" zeilen={4} />
{:else}
  <div class="inhalt-ein flex max-w-[880px] flex-col gap-8">
    {#each groups as g (g.title)}
      <section class="flex flex-col gap-3" aria-label={g.title}>
        <div>
          <h2 class="m-0 text-base">{g.title}</h2>
          <p class="m-0 text-sm text-muted-foreground">{g.hint}</p>
        </div>
        {#each g.list as m (m.key)}
          <form class="flex flex-col gap-2 rounded-xl border p-4" onsubmit={(e) => { e.preventDefault(); save(m, typed[m.key]); }}>
            <label class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm font-medium" for="message-{m.key}">
              {m.label}
              {#if m.text}<span class="rounded-sm border px-2 py-0.5 text-xs font-normal text-muted-foreground">Eigener Text</span>{/if}
            </label>
            <Input id="message-{m.key}" bind:value={typed[m.key]} maxlength={500} />
            {#if m.key.startsWith('domain_')}<p class="m-0 text-xs text-muted-foreground">{'{{domain}}'} steht für die eingegebene Domain.</p>{/if}
            <div class="flex flex-wrap items-center gap-2">
              <Button type="submit" variant="outline" disabled={busy === m.key || typed[m.key] === (m.text ?? m.usual)}>Speichern</Button>
              {#if m.text}<Button type="button" variant="ghost" disabled={busy === m.key} onclick={() => save(m, '')}>Standardtext verwenden</Button>{/if}
            </div>
            {#if result?.key === m.key}<Alert art={result.kind}>{result.text}</Alert>{/if}
          </form>
        {/each}
      </section>
    {/each}
  </div>
{/if}
