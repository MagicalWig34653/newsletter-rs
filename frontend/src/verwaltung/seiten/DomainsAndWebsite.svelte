<script lang="ts">
  // "Domains & Website": one card per domain with its DNS entries (card 3E4351D2), then the address the links in
  // mails use and the connection of the own website (card 5F17216F). Each part only with its right.
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app } from '../api.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import DomainCards from '../DomainCards.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import LinkAddressCard, { type LinkAddress } from '../LinkAddressCard.svelte';
  import Meldung from '../Meldung.svelte';

  /** Placeholder values while loading: only their length counts, they are never shown as text. */
  const EXAMPLE: LinkAddress = {
    mode: 'system',
    host: null,
    url: 'https://newsletter.beispielpraxis.example.test',
    system_url: 'https://newsletter.beispielpraxis.example.test',
    system_host: '',
    earlier_hosts: [],
    website_url: null,
    website_key: false,
  };

  let value = $state<LinkAddress | null>(null);
  let failure = $state<string | null>(null);
  let asking = $state(false);
  let adding = $state(false);
  const domainRight = $derived(app.darf('mailserver.verwalten'));
  const addressRight = $derived(app.darf('kunde.verwalten'));
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);

  async function load() {
    failure = null;
    const r = await anfrage<LinkAddress>('GET', 'link-address/manage');
    if (r.status !== 200) failure = r.fehler;
    else value = r.daten;
  }
  onMount(() => {
    if (addressRight) void load();
  });

  async function removeConnection() {
    running = true;
    message = null;
    const r = await anfrage('POST', 'settings', { website_schluessel: '' });
    running = false;
    if (r.status !== 200) {
      message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    message = { art: 'ok', text: 'Die Anbindung der Website ist entfernt.' };
    await load();
  }
</script>

{#snippet cards(address: LinkAddress)}
  <div class="grid gap-4">
    <LinkAddressCard value={address} editable saved={load} secondary={domainRight} />
    <section class="grid gap-3 rounded-xl border p-4" aria-labelledby="website">
      <div>
        <h2 id="website" class="text-base">Anmeldung über die eigene Website</h2>
        <p class="m-0 text-sm text-muted-foreground">Nur nötig, wenn Ihre Website die PHP-Bibliothek benutzt. Die Schlüsseldatei erzeugen Sie oben unter „Adresse in E-Mails“, Weg „Über Ihre Website“.</p>
      </div>
      <div class="flex flex-wrap items-center justify-between gap-2 text-sm">
        <span class="laden-wert">{address.website_key ? 'Ein Schlüssel ist eingerichtet.' : 'Noch kein Schlüssel eingerichtet.'}</span>
        {#if address.website_key}
          <Button type="button" variant="outline" class="min-h-10" disabled={running} onclick={() => (asking = true)}>Anbindung entfernen</Button>
        {/if}
      </div>
      {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
    </section>
  </div>
{/snippet}

<Kopf titel="Domains & Website">
  {#snippet details()}
    <span class="block truncate" title={app.sitzung?.mandant.name}>Für den Newsletter „{app.sitzung?.mandant.name}“</span>
  {/snippet}
  {#snippet actions()}
    {#if domainRight}
      <Button class="max-lg:h-11 max-sm:flex-1" onclick={() => (adding = true)}><Plus size={16} aria-hidden="true" />Domain hinzufügen</Button>
    {/if}
  {/snippet}
</Kopf>

<!-- The cards scroll, the head with "Domain hinzufügen" stays (card CF59EC27). -->
<div class="page-scroll grid max-w-4xl content-start gap-4">
  {#if domainRight}<DomainCards bind:adding />{/if}
  {#if addressRight}
    {#if failure}
      <Ladefehler text={failure} erneut={load} />
    {:else if !value}
      <Laden form="formular">{@render cards(EXAMPLE)}</Laden>
    {:else}
      <div class="inhalt-ein">{@render cards(value)}</div>
    {/if}
  {/if}
</div>

<ConfirmDialog bind:open={asking} title="Anbindung der Website entfernen?" action="Anbindung entfernen" text="Der Schlüssel der Website gilt dann nicht mehr. Anmeldungen über die Website werden abgewiesen, bis eine neue Schlüsseldatei eingerichtet ist."
  onconfirm={() => void removeConnection()} />
