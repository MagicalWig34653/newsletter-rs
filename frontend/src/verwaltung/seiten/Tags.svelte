<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, geheZu as navigate, href, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Feld from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';

  type Tag = { id: number; kennung: string; name: string; mail_betreff: string | null; mail_text: string | null; bestaetigungsmail: boolean; anzahl: number };

  // Der neutrale Vorschlag des Programms, wenn die Felder leer bleiben.
  const BETREFF = 'Bitte bestätigen: {{tag}}';
  const TEXT = 'Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren, müssen Sie nichts tun.';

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

  // Ein Dialog für „Neuer Tag“, „Tag bearbeiten“ und die Rückfrage vor dem Löschen.
  let offen = $state(false);
  let schritt = $state<'neu' | 'bearbeiten' | 'loeschen'>('neu');
  let gewaehlt = $state<Tag | null>(null);
  let name = $state('');
  let betreff = $state('');
  let text = $state('');
  let mailAn = $state(true);
  let nameFehler = $state<string | null>(null);
  let dialogFehler = $state<string | null>(null);
  let laeuft = $state(false);
  let kopiert = $state(false);
  let mailMode = $state(false);
  const requestedMail = $derived(new URLSearchParams(app.suche).get('mail'));

  $effect(() => {
    const tag = tags?.find((item) => String(item.id) === requestedMail);
    if (tag && darf) oeffnen(tag, true);
  });

  function oeffnen(t: Tag | null, editMail = false) {
    mailMode = editMail;
    gewaehlt = t;
    schritt = t ? 'bearbeiten' : 'neu';
    name = t?.name ?? '';
    betreff = t?.mail_betreff ?? '';
    text = t?.mail_text ?? '';
    mailAn = t?.bestaetigungsmail ?? true;
    nameFehler = dialogFehler = null;
    kopiert = false;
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
      if (mailMode) navigate('/formulare');
      else await laden();
    } else if (schritt === 'neu' || r.daten.feld === 'name') nameFehler = r.fehler;
    else dialogFehler = r.fehler;
  }

  function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (schritt === 'neu') void senden('tags', { name: name.trim() });
    else void senden(`tags/${gewaehlt!.id}`, { name: name.trim(), mail_betreff: betreff.trim() || null, mail_text: text.trim() || null, bestaetigungsmail: mailAn });
  }

  async function kopieren() {
    try {
      await navigator.clipboard.writeText(gewaehlt!.kennung);
      kopiert = true;
    } catch {
      // Ohne Zwischenablage: markieren, dann kopiert die Person selbst.
      (document.getElementById('tag-website') as HTMLInputElement | null)?.select();
    }
  }
</script>

<Kopf titel="Tags" text="Merkmale an Adressen, zum Beispiel wer sich für den Kartenverkauf vorgemerkt hat.">
  {#snippet aktionen()}
    <!-- Ohne Tags steht der Knopf unten bei der Erklärung. -->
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
    <a class="{classes} underline underline-offset-2" href={href(`/empfaenger?tag=${tag.id}`)}>{personen(tag.anzahl)}</a>
  {/if}
{/snippet}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text="Die Tags konnten nicht geladen werden." erneut={laden} />
  {:else if !tags}
    <Laden form="liste" zeilen={3} />
  {:else if tags.length === 0}
    <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Tags.</p>
      {#if darf}
        <p class="mt-1 mb-0">Legen Sie einen an, zum Beispiel „Kartenverkauf“.</p>
        <Button class="mt-3" onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Tag</Button>
      {/if}
    </div>
  {:else}
    <div class="inhalt-ein max-w-[55rem]">
      <div class="hidden overflow-hidden rounded-xl border md:block">
        <table class="w-full text-sm">
          <thead class="bg-muted/50 text-left text-muted-foreground">
            <tr>
              <th scope="col" class="w-80 px-4 py-2.5 font-medium">Name</th>
              <th scope="col" class="px-4 py-2.5 font-medium {darf ? 'w-40' : ''}">Personen</th>
              {#if darf}<th scope="col" class="w-40 px-4 py-2.5 lg:w-96"><span class="sr-only">Aktionen</span></th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each tags as t (t.id)}
              <tr class="border-t hover:bg-muted/40">
                <td class="px-4 py-2.5 font-medium [overflow-wrap:anywhere]">{t.name}{#if !t.bestaetigungsmail}<span class="block text-xs font-normal text-muted-foreground">ohne Bestätigungs-Mail</span>{/if}</td>
                <td class="px-4 py-2.5">{@render people(t, '')}</td>
                {#if darf}
                  <td class="px-4 py-2">
                    <div class="flex flex-wrap justify-end gap-2">
                      <Assign type="tag" ids={[t.id]} what={`Tag „${t.name}“`} ariaLabel={`Tag „${t.name}“ einem anderen Kunden zuweisen`} ondone={laden} />
                      <Button variant="outline" size="sm" class="min-h-9" aria-label={`„${t.name}“ bearbeiten`} onclick={() => oeffnen(t)}>Bearbeiten</Button>
                    </div>
                  </td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <ul class="m-0 flex list-none flex-col gap-2 p-0 md:hidden">
        {#each tags as t (t.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-3">
            <div class="min-w-0">
              <span class="block font-medium [overflow-wrap:anywhere]">{t.name}</span>
              {#if !t.bestaetigungsmail}<span class="block text-xs text-muted-foreground">ohne Bestätigungs-Mail</span>{/if}
              {@render people(t, 'inline-block py-1.5 text-sm')}
            </div>
            {#if darf}
              <Button variant="outline" class="min-h-11 shrink-0" aria-label={`„${t.name}“ bearbeiten`} onclick={() => oeffnen(t)}>Bearbeiten</Button>
              <div class="basis-full"><Assign type="tag" ids={[t.id]} what={`Tag „${t.name}“`} ariaLabel={`Tag „${t.name}“ einem anderen Kunden zuweisen`} ondone={laden} /></div>
            {/if}
          </li>
        {/each}
      </ul>
    </div>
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
        <Button variant="destructive" disabled={laeuft} onclick={() => senden(`tags/${gewaehlt!.id}/loeschen`)}>{laeuft ? 'Wird gelöscht …' : 'Löschen'}</Button>
      </Dialog.Footer>
    {:else}
      <form onsubmit={speichern} novalidate class="grid gap-4">
        <Dialog.Header>
          <Dialog.Title>{mailMode ? 'Bestätigungs-Mail bearbeiten' : schritt === 'neu' ? 'Neuer Tag' : 'Tag bearbeiten'}</Dialog.Title>
          {#if mailMode}<Dialog.Description>Dieser Text gilt für die Formulare dieses Kunden, die den Tag „{gewaehlt?.name}“ setzen und eine Bestätigungs-Mail senden.</Dialog.Description>{/if}
        </Dialog.Header>
        {#if schritt === 'bearbeiten' && gewaehlt && !mailMode}<p class="m-0 text-sm"><ObjectHistory type="tag" id={gewaehlt.id} back="/tags" backLabel="zu den Tags" /></p>{/if}
        {#if !mailMode}
        <Feld id="tag-name" titel="Name" fehler={nameFehler}>
          <Input id="tag-name" class="h-10" maxlength={100} autocomplete="off" required bind:value={name} aria-invalid={nameFehler ? 'true' : undefined} aria-describedby={nameFehler ? 'tag-name-fehler' : undefined} />
        </Feld>
        {/if}
        {#if schritt === 'bearbeiten' && gewaehlt}
          {#if !mailMode}
          <Feld id="tag-website" titel="Für die Website" hinweis="Damit trägt Ihre Website Personen ein. Bleibt beim Umbenennen gleich.">
            <div class="flex gap-2">
              <Input id="tag-website" class="h-10 min-w-0 flex-1" readonly value={gewaehlt.kennung} aria-describedby="tag-website-hinweis" />
              <Button type="button" variant="outline" class="h-10" onclick={kopieren}>{kopiert ? 'Kopiert' : 'Kopieren'}</Button>
            </div>
          </Feld>
          <MailSchalter
            id="tag-mail"
            bind:an={mailAn}
            wenn_an="Wer sich über die Website vormerkt, bekommt eine E-Mail; der Tag gilt erst nach dem Klick darin."
            wenn_aus="Wer sich über die Website vormerkt, hat den Tag sofort. Es geht keine Mail raus, also auch kein Link zum Austragen. Zeitpunkt, IP-Adresse und Einwilligung werden weiter gespeichert; dass die Adresse der Person gehört, ist aber nicht nachgewiesen. Wer sich früher ausgetragen hat, bekommt weiterhin die Bestätigungs-Mail."
          />
          {/if}
          {#if mailAn || mailMode}
          <Feld id="tag-betreff" titel="Betreff der Bestätigungs-Mail">
            <Input id="tag-betreff" class="h-10" maxlength={200} autocomplete="off" placeholder={BETREFF} bind:value={betreff} />
          </Feld>
          <Feld id="tag-text" titel="Text der Bestätigungs-Mail" hinweis={'Leer lassen für diesen Vorschlag. {{tag}} wird durch den Namen ersetzt. Die Links „Bestätigen“ und „Austragen“ kommen automatisch dazu.'}>
            <Textarea id="tag-text" class="min-h-24" maxlength={2000} placeholder={TEXT} bind:value={text} aria-describedby="tag-text-hinweis" />
          </Feld>
          {/if}
        {/if}
        {#if dialogFehler}<Meldung>{dialogFehler}</Meldung>{/if}
        <Dialog.Footer class={schritt === 'bearbeiten' && !mailMode ? 'sm:justify-between' : ''}>
          {#if schritt === 'bearbeiten' && !mailMode}
            <Button type="button" variant="destructive" onclick={() => { dialogFehler = null; schritt = 'loeschen'; }}>Löschen</Button>
          {/if}
          <div class="flex flex-col-reverse gap-2 sm:flex-row">
            <Button type="button" variant="outline" onclick={() => {
              if (mailMode) navigate('/formulare');
              else offen = false;
            }}>Abbrechen</Button>
            <Button type="submit" disabled={laeuft || !name.trim()}>{laeuft ? 'Wird gespeichert …' : schritt === 'neu' ? 'Anlegen' : 'Speichern'}</Button>
          </div>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>
