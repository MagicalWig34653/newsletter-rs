<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { anfrage, app, datum, href } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import PickTemplate from '../PickTemplate.svelte';
  import SelectableCard from '../SelectableCard.svelte';
  import SelectionBar from '../SelectionBar.svelte';
  import { Selection } from '../selection.svelte';

  type V = { id: number; betreff: string; status: string; angelegt: string; editable?: boolean };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  // Also carries the result of deleting the draft that was open.
  let notice = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string } | null>(app.meldung);
  app.meldung = null;

  let noticeBox = $state<HTMLElement | null>(null);

  const selection = new Selection();
  // Only drafts this person may edit have a tick.
  const editable = $derived((liste ?? []).filter((v) => v.editable).map((v) => v.id));
  const chosen = $derived((liste ?? []).filter((v) => selection.has(v.id)));

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'campaigns');
    // Nur was noch nicht freigegeben ist; neueste zuerst (die Liste kommt so vom Server).
    if (r.status === 200) liste = r.daten.versaende.filter((v) => v.status === 'draft');
    else fehler = r.fehler;
  }
  onMount(laden);

  // A result belongs to the action that made it: a new tick or action ends it.
  const toggle = (id: number, on: boolean) => { notice = null; selection.toggle(id, on); };
  const toggleAll = (on: boolean) => { notice = null; selection.toggleAll(editable, on); };
  const clear = () => { notice = null; selection.clear(); };

  async function reload() {
    selection.clear();
    await laden();
  }
  // The button that was used is gone with the selection: keyboard focus goes to the result, or to the page.
  async function deleted(result: Deletion) {
    await reload();
    notice = deletionMessage(result);
    await tick();
    noticeBox?.focus({ preventScroll: true });
  }
  // The dialog of "assign" is part of the bar: it goes away with the selection and, on its way out, gives the focus
  // back to a button that is gone. So the page takes the focus again, unless it is somewhere sensible by then.
  function focusPage() {
    const take = () => {
      if (!document.activeElement || document.activeElement === document.body) document.getElementById('inhalt')?.focus({ preventScroll: true });
    };
    for (const ms of [0, 150, 400]) setTimeout(take, ms);
  }
  async function assigned() {
    notice = null;
    await reload();
    focusPage();
  }
</script>

<Kopf titel="Entwürfe" text="Newsletter schreiben, in der Vorschau ansehen, Test-Mail schicken und freigeben. Nach der Freigabe steht er unter „Versände“.">
  {#snippet aktionen()}
    {#if app.darf('versand.bearbeiten')}
      <PickTemplate />
      <Button class="button-go" href={href('/drafts/new')}><Plus size={16} aria-hidden="true" />Neuer Entwurf</Button>
    {/if}
  {/snippet}
</Kopf>

{#if notice}<div class="mb-4 outline-none" tabindex="-1" bind:this={noticeBox}><Meldung art={notice.art}>{notice.text}</Meldung></div>{/if}

<div class="page-fill">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !liste}
    <Laden />
  {:else if liste.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch keine Entwürfe. {#if app.darf('versand.bearbeiten')}Mit „Neuer Entwurf“ beginnt der nächste Newsletter.{' '}{/if}Schon verschickte Newsletter stehen unter <a class="font-medium underline underline-offset-4" href={href('/campaigns')}>Versände</a>.
    </div>
  {:else}
    {#if editable.length}
      <label class="mb-2 flex min-h-10 w-fit cursor-pointer items-center gap-2 pr-2 text-sm">
        <span class="flex w-11 shrink-0 justify-center">
          <Checkbox checked={selection.all(editable)} indeterminate={!selection.all(editable) && selection.some(editable)} onCheckedChange={(on) => toggleAll(on)} />
        </span>
        Alle auswählen
      </label>
    {/if}
    <div class="page-scroll">
      <ul class="m-0 flex list-none flex-col gap-2 p-0">
        {#each liste as v (v.id)}
          <SelectableCard column={editable.length > 0} selectable={!!v.editable} checked={selection.has(v.id)} label={`Entwurf „${v.betreff}“ auswählen`} onchange={(on) => toggle(v.id, on)}>
            <a class="flex min-w-0 flex-1 flex-col gap-2 rounded-xl p-4 sm:flex-row sm:items-center sm:justify-between" class:pl-0={editable.length > 0} href={href(`/drafts/${v.id}`)}>
              <span class="min-w-0">
                <span class="block font-medium wrap-break-word sm:truncate">{v.betreff}</span>
                <span class="block text-xs text-muted-foreground">Angelegt {datum(v.angelegt)}</span>
              </span>
              <span class="inline-flex h-6 w-fit items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap text-muted-foreground">Entwurf</span>
            </a>
          </SelectableCard>
        {/each}
      </ul>
    </div>
    <SelectionBar count={chosen.length} onclear={clear}>
      {#snippet actions()}
        {#if app.darf('superadmin')}
          <Assign type="campaign" size="default" label="Newsletter zuweisen" ids={selection.ids} what={chosen.length === 1 ? `Entwurf „${chosen[0].betreff}“` : `${chosen.length} Entwürfe`} ondone={assigned} />
        {/if}
        <DeleteDrafts choice={chosen.map((v) => ({ id: v.id, subject: v.betreff }))} ondone={deleted} />
      {/snippet}
    </SelectionBar>
  {/if}
</div>
