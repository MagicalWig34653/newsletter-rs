<script lang="ts">
  import Assign from '../Assign.svelte';
  import type { Data } from './model';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
</script>

<section class="grid gap-3 rounded-xl border p-5" aria-labelledby="zuweisen">
  <div>
    <h2 id="zuweisen" class="text-base">Anderem Newsletter zuweisen</h2>
    <p class="m-0 text-sm text-muted-foreground">Nur für die Verwaltung aller Newsletter. Sie sehen zuerst, was mitgeht.</p>
  </div>
  <div class="flex flex-wrap items-start gap-2">
    <Assign type="newsletter" label="Newsletter zuweisen" what={`Der Newsletter von „${d.kunde.name}“`} ondone={reload} />
    {#if d.link_address.mode === 'subdomain'}
      <Assign type="domain" label="Adresse in E-Mails zuweisen" what={`Die Adresse in E-Mails von „${d.kunde.name}“`} ondone={reload} />
    {/if}
    {#if d.kunde.website}
      <Assign type="website_connection" label="Website-Anbindung zuweisen" what={`Website-Anbindung von „${d.kunde.name}“`} ariaLabel="Website-Anbindung einem anderen Newsletter zuweisen" ondone={reload} />
    {/if}
  </div>
</section>
