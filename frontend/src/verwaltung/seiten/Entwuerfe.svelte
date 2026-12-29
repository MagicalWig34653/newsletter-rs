<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { anfrage, app, datum, href } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import Envelope from '../Envelope.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import SelectableCard from '../SelectableCard.svelte';
  import SelectionBar from '../SelectionBar.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import { Selection } from '../selection.svelte';
  import { leftDrafts } from '../left-drafts.svelte';

  type V = { id: number; betreff: string; status: string; angelegt: string; editable?: boolean };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  // Also carries the result of deleting the draft that was open.
  let notice = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string } | null>(app.meldung);
  app.meldung = null;

  let noticeBox = $state<HTMLElement | null>(null);

  // An installation nobody has named yet is called "Standard"; that is no sender.
  const sender = $derived(app.sitzung?.mandant.name === 'Standard' ? '' : app.sitzung?.mandant.name);

  const selection = new Selection();
  // Only drafts this person may edit have a tick.
  const editable = $derived((liste ?? []).filter((v) => v.editable).map((v) => v.id));
  const chosen = $derived((liste ?? []).filter((v) => selection.has(v.id)));
  // Ticks only after "Auswählen": most visits open one draft.
  let selecting = $state(false);
  function stop() {
    selecting = false;
    clear();
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'campaigns');
    // Only what is not released yet; newest first (the list comes like that from the server).
    if (r.status === 200) liste = r.daten.versaende.filter((v) => v.status === 'draft');
    else fehler = r.fehler;
  }
  onMount(laden);
  // A draft that was left and got stored only now: the list still shows the state from before.
  const storedAtStart = leftDrafts.storedCount;
  $effect(() => {
    if (leftDrafts.storedCount > storedAtStart) untrack(() => void laden());
  });

  // A result belongs to the action that made it: a new tick or action ends it.
  const toggle = (id: number, on: boolean) => { notice = null; selection.toggle(id, on); };
  const toggleAll = (on: boolean) => { notice = null; selection.toggleAll(editable, on); };
  const clear = () => { notice = null; selection.clear(); };

  async function reload() {
    selecting = false;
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

<Kopf titel="Entwürfe" text="Gesendete Newsletter stehen unter „Versände“.">
  {#snippet aktionen()}
    {#if app.darf('versand.bearbeiten')}
      <Button class="max-lg:h-11 max-sm:flex-1" href={href('/drafts/new')}>Neuen Newsletter schreiben</Button>
    {/if}
    {#if editable.length}
      <Button variant="ghost" class="max-lg:h-11" aria-pressed={selecting} onclick={() => (selecting ? stop() : (selecting = true))}>{selecting ? 'Fertig' : 'Auswählen'}</Button>
    {/if}
  {/snippet}
</Kopf>

{#if liste && !app.darf('versand.bearbeiten')}
  <div class="mb-4"><Meldung art="warnung">Sie können die Entwürfe ansehen. Schreiben und ändern darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung></div>
{/if}

{#if notice}<div class="mb-4 outline-none" tabindex="-1" bind:this={noticeBox}><Meldung art={notice.art}>{notice.text}</Meldung></div>{/if}

<div class="page-fill">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !liste}
    <Laden form="envelopes" />
  {:else if liste.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch kein Entwurf.{#if app.darf('versand.bearbeiten')}{' '}Legen Sie oben Ihren ersten an.{/if} Schon gesendete Newsletter stehen unter <a class="font-medium underline underline-offset-4" href={href('/campaigns')}>Versände</a>.
    </div>
  {:else}
    {#if selecting}
      <label class="mb-2 flex min-h-10 w-fit cursor-pointer items-center gap-2 pr-2 text-sm">
        <span class="flex w-11 shrink-0 justify-center">
          <Checkbox checked={selection.all(editable)} indeterminate={!selection.all(editable) && selection.some(editable)} onCheckedChange={(on) => toggleAll(on)} />
        </span>
        Alle auswählen
      </label>
    {/if}
    <div class="page-scroll">
      <ul class="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 xl:grid-cols-3">
        {#each liste as v (v.id)}
          <SelectableCard tile column={selecting} selectable={selecting && !!v.editable} checked={selection.has(v.id)} label={`Entwurf „${v.betreff}“ auswählen`} onchange={(on) => toggle(v.id, on)}>
            <a class="flex min-w-0 flex-1 flex-col gap-2 rounded-xl" href={href(`/drafts/${v.id}`)}>
              <Envelope live unposted indent={selecting && !!v.editable} subject={v.betreff} {sender} preview={`/admin/api/campaigns/${v.id}/preview`} />
              <span class="flex items-center justify-between gap-2 px-2 pb-1 text-sm text-muted-foreground">
                <span>Angelegt {datum(v.angelegt)}</span>
                <StatusLabel status="neutral" word="Entwurf" class="min-h-6 text-[13px] font-medium" />
              </span>
            </a>
          </SelectableCard>
        {/each}
      </ul>
    </div>
    <SelectionBar count={chosen.length} onclear={stop}>
      {#snippet actions()}
        {#if app.darf('superadmin')}
          <Assign type="campaign" size="default" label="Newsletter zuweisen" ids={selection.ids} what={chosen.length === 1 ? `Entwurf „${chosen[0].betreff}“` : `${chosen.length} Entwürfe`} ondone={assigned} />
        {/if}
        <DeleteDrafts choice={chosen.map((v) => ({ id: v.id, subject: v.betreff }))} ondone={deleted} />
      {/snippet}
    </SelectionBar>
  {/if}
</div>
