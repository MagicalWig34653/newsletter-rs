<script lang="ts">
  import { app, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Benutzerliste from './Benutzerliste.svelte';
  import Gruppen from './Gruppen.svelte';
  import Protokoll from './Protokoll.svelte';
  import Hinweisseite from './Hinweisseite.svelte';

  let { reiter }: { reiter: string } = $props();

  const alle = [
    { id: '', titel: 'Benutzer', recht: 'benutzer.verwalten' },
    { id: 'gruppen', titel: 'Gruppen und Rechte', recht: 'gruppen.verwalten' },
    { id: 'protokoll', titel: 'Protokoll', recht: 'benutzer.verwalten' },
  ];
  const liste = $derived(alle.filter((r) => app.darf(r.recht)));
  // Ohne Benutzerrecht landet „Personen & Rechte“ direkt bei den Gruppen.
  const aktiv = $derived(liste.find((r) => r.id === reiter) ? reiter : reiter === '' ? (liste[0]?.id ?? '') : null);
</script>

<Kopf titel="Personen & Rechte" text="Wer die Verwaltung nutzen darf und was. Ohne Gruppe darf ein Benutzer nichts." />

<nav class="mb-6 inline-flex flex-wrap rounded-lg bg-muted p-[3px] text-sm" aria-label="Bereiche von Personen & Rechte">
  {#each liste as r (r.id)}
    <a
      class="rounded-md px-3 py-1.5 font-medium {aktiv === r.id ? 'bg-background text-foreground shadow-sm dark:bg-input/30' : 'text-muted-foreground hover:text-foreground'}"
      href={href(r.id ? `/personen/${r.id}` : '/personen')}
      aria-current={aktiv === r.id ? 'page' : undefined}>{r.titel}</a
    >
  {/each}
</nav>

{#if aktiv === ''}
  <Benutzerliste />
{:else if aktiv === 'gruppen'}
  <Gruppen />
{:else if aktiv === 'protokoll'}
  <Protokoll />
{:else}
  <Hinweisseite titel="Nicht freigegeben" text="Für diesen Bereich fehlt Ihnen die Berechtigung." />
{/if}
