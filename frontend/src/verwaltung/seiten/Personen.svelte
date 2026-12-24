<script lang="ts">
  import { app, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Benutzerliste from './Benutzerliste.svelte';
  import Roles from './Roles.svelte';
  import Hinweisseite from './Hinweisseite.svelte';

  let { reiter }: { reiter: string } = $props();

  const alle = [
    { id: '', titel: 'Personen', recht: 'benutzer.verwalten' },
    { id: 'roles', titel: 'Rollen', recht: 'gruppen.verwalten' },
  ];
  const liste = $derived(alle.filter((r) => app.darf(r.recht)));
  // Without the right to manage people, „Personen & Rechte“ opens the roles.
  const aktiv = $derived(liste.find((r) => r.id === reiter) ? reiter : reiter === '' ? (liste[0]?.id ?? '') : null);
</script>

<Kopf titel="Personen & Rechte" text="Wer die Verwaltung nutzen darf und was. Ohne Rolle darf eine Person nichts." />

<nav class="mb-6 inline-flex flex-wrap rounded-lg bg-muted p-[3px] text-sm" aria-label="Bereiche von Personen & Rechte">
  {#each liste as r (r.id)}
    <a
      class="rounded-md px-3 py-1.5 font-medium pointer-coarse:inline-flex pointer-coarse:min-h-11 pointer-coarse:items-center {aktiv === r.id ? 'bg-background text-foreground shadow-sm dark:bg-input/30' : 'text-muted-foreground hover:text-foreground'}"
      href={href(r.id ? `/people/${r.id}` : '/people')}
      aria-current={aktiv === r.id ? 'page' : undefined}>{r.titel}</a
    >
  {/each}
</nav>

{#if aktiv === ''}
  <Benutzerliste />
{:else if aktiv === 'roles'}
  <Roles />
{:else}
  <Hinweisseite titel="Nicht freigegeben" text="Für diesen Bereich fehlt Ihnen die Berechtigung." />
{/if}
