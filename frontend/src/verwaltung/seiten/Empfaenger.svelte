<script lang="ts">
  import { onMount } from 'svelte';
  import { ChevronLeft, Download, Plus, Search } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { API, anfrage, app, BASIS, datum, geheZu, href, zahl } from '../api.svelte';
  import ContactFilters from '../ContactFilters.svelte';
  import SavedViews from '../SavedViews.svelte';
  import type { ViewFilter } from '../saved-views';
  import NoHits from '../NoHits.svelte';
  import Assign from '../Assign.svelte';
  import Kopf from '../Kopf.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Status from '../Status.svelte';
  import TagMarke from '../TagMarke.svelte';
  import TagAssignDialog, { type Confirmation, type Outcome } from '../TagAssignDialog.svelte';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import SelectableCard from '../SelectableCard.svelte';
  import ResubscribeDialog from '../ResubscribeDialog.svelte';
  import SelectionBar from '../SelectionBar.svelte';
  import { Selection } from '../selection.svelte';
  import DeleteContacts, { deletionMessage, deletionNotice, type ContactDeletion } from '../DeleteContacts.svelte';

  type Mark = { id: number | null; name: string; newsletter: boolean; state: 'active' | 'waiting' | 'unsubscribed' };
  type Zeile = { id: number; email: string; status: string; herkunft: string; herkunft_text: string; angemeldet_am: string | null; bestaetigt_am: string | null; abgemeldet_am: string | null; unzustellbar: boolean; tags?: Mark[] };
  type Daten = { sentence:string; empfaenger: Zeile[]; gesamt: number; seite: number; pro_seite: number };

  type Values = Record<string, string>;
  let suche = $state('');
  let values = $state<Values>({});
  let seite = $state(1);
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let deletedTag = $state(false);
  // Tags that exist, once the filter bar has read them.
  let knownTags: string[] | null = null;
  // Drops tags that are deleted by now and says so, for a link as for a saved view.
  function dropDeletedTags(next: Values) {
    for (const key of ['tags_all', 'tags_any', 'tags_none']) {
      if (!next[key] || !knownTags) continue;
      const valid = next[key].split(',').filter((id) => knownTags!.includes(id)).join(',');
      if (valid === next[key]) continue;
      if (valid) next[key] = valid;
      else delete next[key];
      deletedTag = true;
    }
  }
  function applyView(filter: ViewFilter) {
    const { search, ...rest } = filter;
    const next: Values = Object.fromEntries(Object.entries(rest).map(([key, value]) => [key, Array.isArray(value) ? value.join(',') : String(value)]));
    deletedTag = false;
    dropDeletedTags(next);
    values = next;
    suche = typeof search === 'string' ? search : '';
    seite = 1;
  }
  let previous = '';
  let revision = 0;
  let refreshing = $state(false);
  function restore() {
    const q = new URLSearchParams(location.search);
    suche = q.get('search') ?? q.get('suche') ?? '';
    seite = Math.max(1, Number(q.get('page') ?? q.get('seite')) || 1);
    const next: Values = {};
    for (const key of [
      'statuses',
      'tags_all',
      'tags_any',
      'tags_none',
      'groups',
      'sources',
      'signed_up_from',
      'signed_up_to',
      'joined_from',
      'deliverable',
      'campaign',
      'campaign_part',
    ]) {
      const value = q.get(key);
      if (value) next[key] = value;
    }
    const legacy: Values = {
      angemeldet: 'subscribed',
      abgemeldet: 'unsubscribed',
      unbestaetigt: 'pending',
      bereinigt: 'cleaned',
      ohne: 'none',
      unzustellbar: 'undeliverable',
    };
    const status = q.get('status');
    if (status && legacy[status]) next.statuses = legacy[status];
    if (q.has('tag')) next.tags_all = q.get('tag')!;
    values = next;
    previous = '';
  }
  restore();
  onMount(() => {
    window.addEventListener('popstate', restore);
    return () => window.removeEventListener('popstate', restore);
  });

  let neu = $state(false);
  let neuEmail = $state('');
  let neuFehler = $state<string | null>(null);
  let neuLaeuft = $state(false);
  let ok = $state<string | null>(null);
  let mailFailed = $state<string | null>(null);

  // Only for who manages all customers: the ticked recipients can also go to another customer.
  const assignable = $derived(app.darf('superadmin'));

  // Opened from a draft's send column: the list of who gets it (or not), and the way back.
  const draftId = $derived(values.campaign ?? '');
  function showPart(part: 'included' | 'excluded') {
    values = { ...values, campaign_part: part };
    seite = 1;
  }
  const filters = $derived({ ...values, ...(suche.trim() ? { search: suche.trim() } : {}) });
  const filterBody = $derived({ ...filters, ...(values.deliverable ? { deliverable: values.deliverable === 'true' } : {}) });
  const parameter = $derived(new URLSearchParams(filters).toString());
  const query = $derived(new URLSearchParams({ ...filters, ...(seite > 1 ? { page: String(seite) } : {}) }).toString());

  async function laden() {
    const request = ++revision;
    fehler = null;
    refreshing = true;
    const url = BASIS + '/recipients' + (query ? '?' + query : '');
    if (url !== location.pathname + location.search) {
      if (previous) history.pushState(null, '', url);
      else history.replaceState(null, '', url);
    }
    previous = url;
    const r = await anfrage<Daten>('GET', 'recipients?' + query);
    if (request !== revision) return;
    // The page is gone (its last entry was deleted or left the filter, or the link is old): show the last one there is.
    // The address is replaced, so "back" does not lead to the page that is gone. Until then the list stays busy.
    const last = r.status === 200 ? Math.max(1, Math.ceil(r.daten.gesamt / r.daten.pro_seite)) : seite;
    if (seite > last) {
      previous = '';
      seite = last;
      return;
    }
    refreshing = false;
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  }

  function zuruecksetzen() {
    suche = '';
    values = {};
    seite = 1;
  }

  $effect(() => {
    void query;
    revision++;
    refreshing = true;
    const timer = setTimeout(laden, previous ? 250 : 0);
    return () => clearTimeout(timer);
  });

  // A deleted and blocked address: the dialog says so and offers to lift the block (only who may delete).
  let blockedAddress = $state<{ email: string; mayLift: boolean } | null>(null);
  async function anlegen(e: SubmitEvent | null, unblock = false) {
    e?.preventDefault();
    neuLaeuft = true;
    neuFehler = null;
    const r = await anfrage<{ id: number; bestaetigung_gesendet: boolean; grund?: 'angemeldet' | 'sperrfrist' | 'versand_fehlgeschlagen' | 'unzustellbar' | null; reason?: string | null; gesperrt?: boolean; darf_aufheben?: boolean }>('POST', 'recipients', { email: neuEmail.trim(), ...(unblock ? { unblock: true } : {}) });
    neuLaeuft = false;
    if (r.abgebrochen) return;
    blockedAddress = null;
    if (r.status === 409 && r.daten.gesperrt) {
      blockedAddress = { email: neuEmail.trim(), mayLift: !!r.daten.darf_aufheben };
      return;
    }
    if (r.status === 200) {
      neu = false;
      mailFailed = null;
      if (r.daten.grund === 'versand_fehlgeschlagen') {
        ok = null;
        mailFailed = `${neuEmail.trim()} ist eingetragen, aber die Bestätigungs-Mail ließ sich nicht verschicken. Bitte den Mailserver prüfen und die Adresse in 15 Minuten noch einmal hinzufügen.`;
      } else if (r.daten.grund === 'unzustellbar') {
        ok = null;
        mailFailed = `${neuEmail.trim()} ist eingetragen, aber unzustellbar: ${r.daten.reason}. Bitte die Schreibweise prüfen und auf der Seite der Adresse „Adresse ändern“ wählen.`;
      } else ok = r.daten.bestaetigung_gesendet
        ? `${neuEmail.trim()} ist eingetragen und bekommt eine Bestätigungs-Mail. Erst nach der Bestätigung gehen Newsletter an die Adresse.`
        : r.daten.grund === 'sperrfrist'
          ? `${neuEmail.trim()} steht schon in der Liste. Jetzt geht keine Bestätigungs-Mail raus: Zwischen zwei Versuchen liegen mindestens 15 Minuten, und je Adresse sind höchstens 5 Versuche in 24 Stunden möglich.`
          : `${neuEmail.trim()} ist bereits eingetragen und angemeldet. Es geht keine Mail raus.`;
      neuEmail = '';
      await laden();
    } else neuFehler = r.fehler;
  }

  const seiten = $derived(d ? Math.max(1, Math.ceil(d.gesamt / d.pro_seite)) : 1);

  // The column only once there is something in it: empty, it takes space from the addresses at medium width.
  const mitTags = $derived(!!d?.empfaenger.some((e) => e.tags?.length));

  let ladeAbbruch = $state<string | null>(null);

  // Selection: single addresses or all hits of the filter. A different filter clears it.
  const mayTag = $derived(app.darf('kontakte.aendern'));
  const mayDelete = $derived(app.darf('kontakte.loeschen'));
  const mayAssign = $derived(mayTag || mayDelete);
  const selection = new Selection();
  const selected = $derived(selection.ids);
  let everyHit = $state(false);
  let assigning = $state(false);
  let resubscribing = $state(false);
  let resubscribed = $state<{ outcome: Outcome; confirmation: Confirmation } | null>(null);
  let result = $state<{ outcome: Outcome; confirmation: Confirmation } | null>(null);
  $effect(() => {
    void parameter;
    selection.clear();
    everyHit = false;
    result = null;
    resubscribed = null;
  });
  const pageIds = $derived(d?.empfaenger.map((e) => e.id) ?? []);
  const pageSelected = $derived(selection.all(pageIds));
  const selectedCount = $derived(everyHit ? (d?.gesamt ?? 0) : selected.length);
  function toggle(id: number, on: boolean) {
    everyHit = false;
    selection.toggle(id, on);
  }
  function togglePage(on: boolean) {
    everyHit = false;
    selection.toggleAll(pageIds, on);
  }
  function clearSelection() {
    selection.clear();
    everyHit = false;
  }
  // After deleting here or on the detail page: what happened, in words.
  let deletion = $state<{ art: 'ok' | 'warnung'; text: string } | null>(deletionNotice.value);
  deletionNotice.value = null;
  async function deleted(d: ContactDeletion) {
    deletion = deletionMessage(d);
    clearSelection();
    await laden();
  }
  async function resubscribeDone(outcome: Outcome, confirmation: Confirmation) {
    resubscribed = { outcome, confirmation };
    clearSelection();
    await Promise.all([laden(), loadFailed()]);
  }
  async function assigned(outcome: Outcome, confirmation: Confirmation) {
    result = { outcome, confirmation };
    clearSelection();
    await Promise.all([laden(), loadFailed()]);
  }

  // Mails the mail server has permanently not accepted stay until they are sent again.
  type Failed = { contact_id: number; email: string; name: string };
  let failed = $state<Failed[]>([]);
  let retrying = $state(false);
  let retryError = $state<string | null>(null);
  async function loadFailed() {
    if (!app.darf('kontakte.aendern')) return;
    const r = await anfrage<Failed[]>('GET', 'tag-assignments/failed');
    if (r.status === 200) failed = r.daten;
  }
  onMount(loadFailed);
  async function retry() {
    retrying = true;
    retryError = null;
    const r = await anfrage('POST', 'tag-assignments/retry', {}, false, true);
    retrying = false;
    if (r.abgebrochen) return;
    if (r.status !== 200) retryError = r.fehler;
    else result = null;
    await Promise.all([laden(), loadFailed()]);
  }

  /** The addresses are sensitive: have it confirmed first (if needed), then start the download. */
  async function herunterladen() {
    ladeAbbruch = null;
    const r = await anfrage('GET', 'confirmation');
    if (r.status !== 200) {
      ladeAbbruch = r.status === 403 ? 'Nicht heruntergeladen, weil Sie nicht bestätigt haben.' : r.fehler;
      return;
    }
    const a = document.createElement('a');
    a.href = `${API}/recipients.csv?kunde=${app.sitzung?.mandant.id}${parameter ? `&${parameter}` : ''}`;
    a.download = 'empfaenger.csv';
    a.click();
  }
</script>

<!-- The way back to the draft stands where the eye starts, above the title. -->
{#if draftId}<a class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm" href={href(`/drafts/${draftId}`)}><ChevronLeft size={16} aria-hidden="true" />Zurück zum Entwurf</a>{/if}
<Kopf titel="Empfänger" text="Wer den Newsletter bekommt und wer nicht.">
  {#snippet aktionen()}
    {#if app.darf('kontakte.export')}
      <Button variant="outline" onclick={herunterladen}>
        <Download size={16} aria-hidden="true" />Als Tabelle herunterladen
      </Button>
    {/if}
    {#if app.darf('kontakte.anlegen')}
      <Button onclick={() => { neu = true; neuFehler = null; blockedAddress = null; }}><Plus size={16} aria-hidden="true" />Empfänger hinzufügen</Button>
    {/if}
  {/snippet}
</Kopf>

{#if ok}<div class="mb-4"><Meldung art="ok">{ok}</Meldung></div>{/if}
{#if mailFailed}<div class="mb-4"><Meldung>{mailFailed}</Meldung></div>{/if}
{#if ladeAbbruch}<div class="mb-4"><Meldung>{ladeAbbruch}</Meldung></div>{/if}
{#if deletion}<div class="mb-4"><Meldung art={deletion.art}>{deletion.text}</Meldung></div>{/if}
{#if result}
  {@const o = result.outcome}
  <div class="mb-4">
    <Meldung art="ok">
      <p class="m-0 font-medium">
        {#if result.confirmation === 'email'}
          {o.queued === 1 ? '1 Bestätigungs-Mail' : `${zahl(o.queued)} Bestätigungs-Mails`} für „{o.name}“ {o.queued === 1 ? 'ist' : 'sind'} unterwegs. Die Anmeldung gilt erst nach dem Klick.
        {:else}
          „{o.name}“ gilt jetzt für {zahl(o.assigned)} {o.assigned === 1 ? 'Adresse' : 'Adressen'}. Es ging keine Mail raus.
        {/if}
      </p>
      {#if o.skipped_text}<p class="mt-1 mb-0">Übersprungen: {o.skipped_text}</p>{/if}
    </Meldung>
  </div>
{/if}
{#if resubscribed}
  {@const o = resubscribed.outcome}
  <div class="mb-4">
    <Meldung art="ok">
      <p class="m-0 font-medium">
        {#if resubscribed.confirmation === 'email'}
          {o.queued === 1 ? '1 Bestätigungs-Mail' : `${zahl(o.queued)} Bestätigungs-Mails`} {o.queued === 1 ? 'ist' : 'sind'} unterwegs. Angemeldet {o.queued === 1 ? 'ist die Person' : 'sind die Personen'} erst nach dem Klick auf den Link.
        {:else}
          {zahl(o.assigned)} {o.assigned === 1 ? 'Adresse ist' : 'Adressen sind'} wieder angemeldet, ohne Mail. Das steht im Protokoll.
        {/if}
      </p>
      {#if o.skipped_text}<p class="mt-1 mb-0">Übersprungen: {o.skipped_text}</p>{/if}
    </Meldung>
  </div>
{/if}
{#if failed.length}
  <div class="mb-4">
    <Meldung art="warnung">
      <p class="m-0 font-medium">{failed.length === 1 ? '1 Bestätigungs-Mail wurde' : `${zahl(failed.length)} Bestätigungs-Mails wurden`} nicht angenommen.</p>
      <p class="mt-1 mb-0 [overflow-wrap:anywhere]">{failed.slice(0, 3).map((f) => `${f.email} („${f.name}“)`).join(', ')}{failed.length > 3 ? ` und ${zahl(failed.length - 3)} weitere` : ''}</p>
      {#if retryError}<p class="mt-1 mb-0" role="alert">{retryError}</p>{/if}
      <Button variant="outline" class="mt-2" disabled={retrying} onclick={retry}>{failed.length === 1 ? 'Mail erneut senden' : `${zahl(failed.length)} Mails erneut senden`}</Button>
    </Meldung>
  </div>
{/if}

{#if draftId}
  <div class="mb-3 flex flex-wrap items-center gap-x-4 gap-y-2">
    <div class="inline-flex rounded-lg border p-0.5" role="group" aria-label="Wer wird angezeigt">
      <Button size="sm" variant={values.campaign_part === 'excluded' ? 'ghost' : 'secondary'} aria-pressed={values.campaign_part !== 'excluded'} onclick={() => showPart('included')}>Bekommt den Entwurf</Button>
      <Button size="sm" variant={values.campaign_part === 'excluded' ? 'secondary' : 'ghost'} aria-pressed={values.campaign_part === 'excluded'} onclick={() => showPart('excluded')}>Nicht dabei</Button>
    </div>
  </div>
{/if}
<div class="mb-4 flex flex-col flex-wrap gap-3 sm:flex-row sm:items-end">
  <div class="relative flex-1 sm:min-w-56">
    <label for="suche" class="mb-1.5 block text-sm font-medium">Suche</label>
    <Search size={16} class="pointer-events-none absolute bottom-3 left-3 text-muted-foreground" aria-hidden="true" />
    <Input id="suche" type="search" class="h-10 pl-9" placeholder="Teil der Adresse" autocomplete="off" bind:value={suche} oninput={() => (seite = 1)} />
  </div>
  <SavedViews current={filterBody} apply={applyView} />
  <ContactFilters {values} onTags={ids=>{
    knownTags = ids;
    const before = JSON.stringify(values);
    dropDeletedTags(values);
    if (JSON.stringify(values) !== before) previous = '';
  }} search={suche.trim()} apply={next=>{values=next;seite=1;}}/>
</div>

{#if deletedTag}
  <div class="mb-3"><Meldung art="warnung"><strong>Gelöschter Tag</strong> · Die Liste wird ohne diesen Tag angezeigt. <button class="underline" onclick={()=>deletedTag=false}>Hinweis schließen</button></Meldung></div>
{/if}
<div class="page-fill">
{#if fehler}
  <Ladefehler text={fehler.startsWith('Das hat nicht geklappt')?'Die Empfänger konnten nicht geladen werden.':fehler} erneut={laden} />
{:else if !d}
  <div class="page-scroll"><Laden form="tabelle" zeilen={8} /></div>
{:else}
  <div class="page-fill inhalt-ein" aria-busy={refreshing} inert={refreshing}>
  {#if d.sentence}<p class="mb-1 text-sm font-medium [overflow-wrap:anywhere]">{d.sentence}</p>{/if}
  <div class="mb-3 flex items-center justify-between gap-3">
    <p class="m-0 shrink-0 text-sm text-muted-foreground" role="status" aria-live="polite">{zahl(d.gesamt)} Empfänger</p>
    {#if mayAssign && d.empfaenger.length}
      <label class="-my-2.5 flex min-h-10 cursor-pointer items-center gap-2 text-sm md:hidden">
        Alle auf dieser Seite auswählen<Checkbox checked={everyHit || pageSelected} onCheckedChange={togglePage} />
      </label>
    {/if}
  </div>
  {#if d.empfaenger.length === 0}
    <div data-testid="no-hits" class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <!-- If it is only because of the tag, the sentence says so. -->
      <p class="m-0">{values.tags_all && !values.tags_all.includes(',') && Object.keys(values).length===1 && !suche.trim() ? 'Niemand hat diesen Tag.' : Object.keys(values).length || suche.trim() ? 'Keine Empfänger für diese Auswahl.' : 'Noch keine Empfänger.'}</p>
      {#if app.darf('kontakte.anlegen') && !Object.keys(values).length && !suche.trim()}<p class="mt-1 mb-0">Mit „Empfänger hinzufügen“ kommen die ersten dazu.</p>{/if}
      <NoHits {values} search={suche.trim()} apply={(next) => { values = next; seite = 1; }} clearSearch={() => { suche = ''; seite = 1; }} reset={zuruecksetzen} />
    </div>
  {:else}
    <!-- Wide: table -->
    <div class="page-scroll hidden overflow-hidden rounded-xl border md:block">
      <!-- Below 1280 px tighter padding and a shorter date heading: the other columns must not lack that space (else the
           line wraps or the table is cut off). -->
      <table class="w-full text-sm">
        <thead class="bg-muted/50 text-left text-muted-foreground">
          <tr>
            {#if mayAssign}
              <th scope="col" class="w-8 py-2.5 pl-3 xl:pl-4">
                <Checkbox aria-label="Alle auf dieser Seite auswählen" checked={everyHit || pageSelected} indeterminate={!everyHit && !pageSelected && pageIds.some((id) => selected.includes(id))} onCheckedChange={togglePage} />
              </th>
            {/if}
            <th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Adresse</th>
            <th scope="col" class="w-px px-2 py-2.5 xl:px-4 font-medium">Status</th>
            <th scope="col" class="hidden px-2 py-2.5 xl:table-cell xl:px-4 font-medium">Herkunft</th>
            {#if mitTags}<th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Tags</th>{/if}
            <th scope="col" class="hidden px-2 py-2.5 font-medium whitespace-nowrap lg:table-cell xl:px-4">Eingetragen<span class="hidden xl:inline">{' am'}</span></th>
          </tr>
        </thead>
        <tbody>
          {#each d.empfaenger as e (e.id)}
            <tr class="list-row border-t" class:bg-muted={everyHit || selected.includes(e.id)}>
              {#if mayAssign}
                <td class="w-8 py-2.5 pl-3 xl:pl-4"><Checkbox aria-label={`${e.email} auswählen`} checked={everyHit || selected.includes(e.id)} onCheckedChange={(on) => toggle(e.id, on)} /></td>
              {/if}
              <td class="px-2 py-2.5 xl:px-4"><a class="font-semibold hover:underline" href={href(`/recipients/${e.id}`)}>{e.email}</a></td>
              <td class="px-2 py-2.5 xl:px-4"><Status status={e.status} unzustellbar={e.unzustellbar} unsubscribed={e.status === 'unsubscribed'} /></td>
              <td class="hidden px-2 py-2.5 whitespace-nowrap text-muted-foreground xl:table-cell xl:px-4">{e.herkunft_text}</td>
              {#if mitTags}
                <td class="px-2 py-2.5 xl:px-4">
                  <span class="flex flex-wrap gap-1">{#each e.tags ?? [] as t (t.id)}<TagMarke name={t.name} newsletter={t.newsletter} state={t.state} />{/each}</span>
                </td>
              {/if}
              <td class="hidden px-2 py-2.5 text-muted-foreground lg:table-cell xl:px-4">{datum(e.angemeldet_am)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <!-- Narrow: cards -->
    <ul class="m-0 flex list-none flex-col gap-2 p-0 md:hidden">
      {#each d.empfaenger as e (e.id)}
        <SelectableCard column={mayAssign} checked={everyHit || selected.includes(e.id)} label={`${e.email} auswählen`} onchange={(on) => toggle(e.id, on)}>
          <!-- The link covers the whole card; the status symbol left of the address lies above it, so a tap shows its
               word. Its place is as wide for two symbols as for one. -->
          <div class="flex min-w-0 flex-1 items-start gap-2 p-3" class:pl-0={mayAssign}>
            <span class="flex h-6 w-11 shrink-0 items-center {mayAssign ? '-ml-2' : '-ml-3'}">
              <Status status={e.status} unzustellbar={e.unzustellbar} unsubscribed={e.status === 'unsubscribed'} offset="" />
            </span>
            <div class="min-w-0 flex-1">
              <a class="block font-semibold leading-6 [overflow-wrap:anywhere] after:absolute after:inset-y-0 after:right-0 after:rounded-r-xl {mayAssign ? 'after:left-11' : 'after:left-0 after:rounded-l-xl'}" href={href(`/recipients/${e.id}`)}>{e.email}</a>
              <!-- Room for two tight lines: a wrap does not make the card taller. -->
              <span class="mt-1 flex min-h-6 items-center text-xs leading-3 text-muted-foreground">{e.herkunft_text} · {datum(e.angemeldet_am)}</span>
              {#if e.tags?.length}
                <span class="mt-2 flex flex-wrap gap-1.5">{#each e.tags as t (t.id)}<TagMarke name={t.name} newsletter={t.newsletter} state={t.state} />{/each}</span>
              {/if}
            </div>
          </div>
        </SelectableCard>
      {/each}
    </ul>
    {#if seiten > 1}
      <nav class="mt-4 flex items-center justify-between gap-2" aria-label="Seiten">
        <Button variant="outline" disabled={seite <= 1} onclick={() => (seite -= 1)}>Zurück</Button>
        <span class="text-sm text-muted-foreground">Seite {seite} von {seiten}</span>
        <Button variant="outline" disabled={seite >= seiten} onclick={() => (seite += 1)}>Weiter</Button>
      </nav>
    {/if}
  {/if}
  {#if mayAssign}
    <SelectionBar count={selectedCount} onclear={clearSelection}>
      {#snippet note()}
        {#if everyHit}
          <p class="m-0 text-sm text-muted-foreground">Alle {zahl(d!.gesamt)} Treffer dieses Filters{mayTag ? '. Wieder anmelden geht nur mit einzeln angekreuzten Personen.' : ''}</p>
        {:else if d!.gesamt > selected.length}
          <Button variant="link" class="h-auto p-0 whitespace-normal" onclick={() => (everyHit = true)}>Alle {zahl(d!.gesamt)} Treffer dieses Filters auswählen</Button>
        {/if}
      {/snippet}
      {#snippet actions()}
        {#if assignable && !everyHit}
          <Assign type="recipient" ids={selected} what={`${selected.length} Empfänger`} ondone={() => { clearSelection(); void laden(); }} />
        {/if}
        {#if mayTag}<Button onclick={() => (assigning = true)}>Tag setzen</Button>{/if}
        {#if mayTag && !everyHit}<Button variant="outline" onclick={() => (resubscribing = true)}>Wieder anmelden</Button>{/if}
        {#if mayDelete}
          <DeleteContacts ids={everyHit ? [] : selected} filter={everyHit ? filterBody : undefined} count={selectedCount} emails={everyHit ? [] : (d?.empfaenger.filter((e) => selected.includes(e.id)).map((e) => e.email) ?? [])} ondone={deleted} />
        {/if}
      {/snippet}
    </SelectionBar>
  {/if}
  </div>
{/if}
</div>

{#if mayTag}
  <ResubscribeDialog bind:open={resubscribing} contacts={selected} count={selected.length} email={selected.length === 1 ? d?.empfaenger.find((e) => e.id === selected[0])?.email : undefined} done={resubscribeDone} />
  <TagAssignDialog bind:open={assigning} contacts={everyHit ? [] : selected} filter={everyHit ? filterBody : undefined} count={selectedCount} email={!everyHit && selected.length === 1 ? d?.empfaenger.find((e) => e.id === selected[0])?.email : undefined} done={assigned} />
{/if}

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form onsubmit={anlegen} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>Empfänger hinzufügen</Dialog.Title>
        <Dialog.Description>Die Adresse bekommt eine Bestätigungs-Mail. Newsletter gehen erst nach der Bestätigung hinaus.</Dialog.Description>
      </Dialog.Header>
      <Feld id="neu-email" titel="E-Mail-Adresse" fehler={neuFehler}>
        <Input id="neu-email" type="email" autocomplete="off" required bind:value={neuEmail} oninput={() => (blockedAddress = null)} aria-invalid={neuFehler ? 'true' : undefined} aria-describedby={neuFehler ? 'neu-email-fehler' : undefined} />
      </Feld>
      {#if blockedAddress}
        <Meldung art="warnung">
          <p class="m-0 font-medium">{blockedAddress.email} wurde gelöscht und gesperrt, damit die Adresse nicht wieder eingetragen wird.</p>
          <p class="mt-1 mb-0">{blockedAddress.mayLift ? 'Hat die Person selbst darum gebeten, wieder dabei zu sein? Dann die Sperre aufheben. Sie bekommt wie immer eine Bestätigungs-Mail.' : 'Die Sperre aufheben darf nur, wer Empfänger löschen darf.'}</p>
        </Meldung>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        {#if blockedAddress?.mayLift}
          <Button type="button" disabled={neuLaeuft} onclick={() => anlegen(null, true)}>{neuLaeuft ? 'Wird eingetragen …' : 'Sperre aufheben und hinzufügen'}</Button>
        {:else}
          <Button type="submit" disabled={neuLaeuft || !neuEmail.trim() || !!blockedAddress}>{neuLaeuft ? 'Wird eingetragen …' : 'Hinzufügen'}</Button>
        {/if}
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
