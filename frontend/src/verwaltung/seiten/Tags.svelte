<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Feld from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import ListFilter from '../ListFilter.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Tag = { id: number; kennung: string; name: string; anzahl: number };

  // The program's neutral suggestion when the fields are left empty.

  let tags = $state<Tag[] | null>(null);
  let fehler = $state<string | null>(null);
  const darf = $derived(app.darf('newsletter.verwalten'));

  async function laden() {
    fehler = null;
    const r = await anfrage<Tag[]>('GET', 'tags');
    if (r.status === 200) tags = r.daten;
    else fehler = r.fehler;
  }
  onMount(laden);

  const personen = (n: number) => `${zahl(n)} ${n === 1 ? 'Person' : 'Personen'}`;

  // One dialog for „Neuer Tag“, „Tag bearbeiten“ and the question before deleting.
  let offen = $state(false);
  let schritt = $state<'neu' | 'bearbeiten' | 'loeschen'>('neu');
  let gewaehlt = $state<Tag | null>(null);
  let name = $state('');
  let nameFehler = $state<string | null>(null);
  let dialogFehler = $state<string | null>(null);
  let laeuft = $state(false);
  function oeffnen(t: Tag | null) {
    gewaehlt = t;
    schritt = t ? 'bearbeiten' : 'neu';
    name = t?.name ?? '';
    nameFehler = dialogFehler = null;
    offen = true;
  }

  async function senden(pfad: string, inhalt?: unknown) {
    laeuft = true;
    nameFehler = dialogFehler = null;
    const r = await anfrage<{ feld?: string }>('POST', pfad, inhalt);
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      offen = false;
      await laden();
    } else if (schritt === 'neu' || r.daten.feld === 'name') nameFehler = r.fehler;
    else dialogFehler = r.fehler;
  }

  function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (schritt === 'neu') void senden('tags', { name: name.trim() });
    else void senden(`tags/${gewaehlt!.id}`, { name: name.trim() });
  }

</script>

<Kopf titel="Tags" text="Merkmale an Adressen, zum Beispiel wer sich für den Kartenverkauf eingetragen hat.">
  {#snippet aktionen()}
    <!-- Without tags the button stands below at the explanation. -->
    {#if darf && tags?.length}
      <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Tag</Button>
    {/if}
  {/snippet}
</Kopf>

{#if tags && !darf}<p class="text-sm text-muted-foreground">Sie dürfen Tags ansehen, aber nicht ändern.</p>{/if}

{#snippet people(tag: Tag, classes: string)}
  {#if tag.anzahl === 0}
    <span class="{classes} text-muted-foreground">Noch niemand</span>
  {:else}
    <a class="{classes} underline underline-offset-2" href={href(`/recipients?tag=${tag.id}`)}>{personen(tag.anzahl)}</a>
  {/if}
{/snippet}

{#snippet assign(tag: Tag, ondone: () => unknown)}
  <Assign type="tag" ids={[tag.id]} what={`Tag „${tag.name}“`} ariaLabel={`Tag „${tag.name}“ einem anderen Newsletter zuweisen`} {ondone} />
{/snippet}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text="Die Tags konnten nicht geladen werden." erneut={laden} />
  {:else if tags?.length === 0}
    <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Tags.</p>
      {#if darf}
        <p class="mt-1 mb-0">Legen Sie einen an, zum Beispiel „Kartenverkauf“.</p>
        <Button class="mt-3" onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Tag</Button>
      {/if}
    </div>
  {:else}
    <ListFilter list="tags" data={tags}>
      {#snippet children(keep)}
    {#if !tags}
    <Laden form="liste" zeilen={3} />
    {:else}
    {@const visible = tags.filter((t) => keep(t.id))}
    <div class="inhalt-ein max-w-[55rem]">
      <div class="hidden overflow-hidden rounded-xl border lg:block">
        <table class="w-full text-sm">
          <thead class="bg-muted/50 text-left text-muted-foreground">
            <tr>
              <th scope="col" class="px-4 py-2.5 font-medium xl:w-80">Name</th>
              <th scope="col" class="px-4 py-2.5 font-medium {darf ? 'xl:w-40' : ''}">Personen</th>
              {#if darf}<th scope="col" class="w-px px-4 py-2.5"><span class="sr-only">Aktionen</span></th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each visible as t (t.id)}
              <tr class="list-row border-t">
                <td class="px-4 py-2.5 font-medium [overflow-wrap:anywhere]">{t.name}</td>
                <td class="px-4 py-2.5">{@render people(t, '')}</td>
                {#if darf}
                  <td class="px-4 py-2 whitespace-nowrap">
                    <div class="flex justify-end gap-2 [&_button]:whitespace-nowrap">
                      {@render assign(t, laden)}
                      <Button variant="outline" size="sm" class="min-h-9" aria-label={`„${t.name}“ bearbeiten`} onclick={() => oeffnen(t)}>Bearbeiten</Button>
                    </div>
                  </td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <ul class="m-0 flex list-none flex-col gap-2 p-0 lg:hidden">
        {#each visible as t (t.id)}
          <li class="list-row flex flex-wrap items-center justify-between gap-3 rounded-xl border p-3">
            <div class="min-w-0">
              <span class="block font-medium [overflow-wrap:anywhere]">{t.name}</span>
              {@render people(t, 'inline-block py-1.5 text-sm')}
            </div>
            {#if darf}
              <Button variant="outline" class="min-h-11 shrink-0" aria-label={`„${t.name}“ bearbeiten`} onclick={() => oeffnen(t)}>Bearbeiten</Button>
              <div class="basis-full max-sm:hidden">{@render assign(t, laden)}</div>
            {/if}
          </li>
        {/each}
      </ul>
    </div>
    {/if}
      {/snippet}
    </ListFilter>
  {/if}
</div>

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    {#if schritt === 'loeschen' && gewaehlt}
      <Dialog.Header>
        <Dialog.Title>Tag „{gewaehlt.name}“ löschen?</Dialog.Title>
        <Dialog.Description>
          {gewaehlt.anzahl === 0 ? 'Er ist bei niemandem gesetzt.' : `Er wird bei ${personen(gewaehlt.anzahl)} entfernt.`} Die Adressen selbst bleiben. Die Website kann danach niemanden mehr dafür eintragen.
        </Dialog.Description>
      </Dialog.Header>
      {#if dialogFehler}<Meldung>{dialogFehler}</Meldung>{/if}
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (schritt = 'bearbeiten')}>Abbrechen</Button>
        <Button variant="destructive" disabled={laeuft} onclick={() => senden(`tags/${gewaehlt!.id}/delete`)}>{laeuft ? 'Wird gelöscht …' : 'Löschen'}</Button>
      </Dialog.Footer>
    {:else}
      <form onsubmit={speichern} novalidate class="grid gap-4">
        <Dialog.Header>
          <Dialog.Title>{schritt === 'neu' ? 'Neuer Tag' : 'Tag bearbeiten'}</Dialog.Title>
        </Dialog.Header>
        {#if schritt === 'bearbeiten' && gewaehlt}<p class="m-0 text-sm"><ObjectHistory type="tag" id={gewaehlt.id} back="/tags" backLabel="zu den Tags" /></p>{/if}
        <Feld id="tag-name" titel="Name" fehler={nameFehler}>
          <Input id="tag-name" class="h-10" maxlength={100} autocomplete="off" required bind:value={name} aria-invalid={nameFehler ? 'true' : undefined} aria-describedby={nameFehler ? 'tag-name-fehler' : undefined} />
        </Feld>
        {#if dialogFehler}<Meldung>{dialogFehler}</Meldung>{/if}
        {#if schritt === 'bearbeiten' && gewaehlt}
          <!-- On the phone the rows have no room for it: the tag has left this newsletter afterwards. Hidden by CSS,
               not removed, so turning the phone does not close an open assign window. -->
          <div class="sm:hidden">{@render assign(gewaehlt, () => { offen = false; return laden(); })}</div>
        {/if}
        <Dialog.Footer class={schritt === 'bearbeiten' ? 'sm:justify-between' : ''}>
          {#if schritt === 'bearbeiten'}
            <Button type="button" variant="destructive" onclick={() => { dialogFehler = null; schritt = 'loeschen'; }}>Löschen</Button>
          {/if}
          <div class="flex flex-col-reverse gap-2 sm:flex-row">
            <Button type="button" variant="outline" onclick={() => (offen = false)}>Abbrechen</Button>
            <Button type="submit" disabled={laeuft || !name.trim()}>{laeuft ? 'Wird gespeichert …' : schritt === 'neu' ? 'Anlegen' : 'Speichern'}</Button>
          </div>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>
