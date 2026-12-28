<script lang="ts">
  // Spam assessment of the saved draft. It only warns: test mail and approval work in every state of this box.
  import { onMount } from 'svelte';
  import { ChevronDown, CircleAlert, CircleX } from '@lucide/svelte';
  import { anfrage } from './api.svelte';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';

  type Report = {
    verdict: 'clean' | 'hints' | 'review';
    label: string;
    hints: { level: 'review' | 'hint'; title: string; detail: string }[];
  };

  // `verdict`: the short result, for the column to name while this box is scrolled out of it.
  let { id, unsaved, verdict = $bindable('') }: { id: string; unsaved: boolean; verdict?: string } = $props();
  let report = $state<Report | null>(null);
  let failed = $state(false);
  // The explanation stands behind the result; warnings are shown without a click.
  let chosen = $state<boolean | null>(null);
  const open = $derived(chosen ?? !!report?.hints.length);

  async function load() {
    failed = false;
    const r = await anfrage<Report>('GET', `campaigns/${encodeURIComponent(id)}/spam-check`);
    if (r.status === 200) report = r.daten;
    else failed = true;
  }
  onMount(load);
  $effect(() => {
    verdict = unsaved || failed ? '' : (report?.label ?? '');
  });

  const badge = { clean: 'border-ok/40 text-ok', hints: 'border-warn/40 bg-warn-soft text-warn', review: 'border-destructive/40 text-destructive' };
</script>

<div class="flex flex-col gap-2" data-testid="spam-check">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h3 class="m-0 text-sm font-semibold">Spam-Einschätzung</h3>
    {#if report && !unsaved && !failed}
      <button type="button" class="inline-flex min-h-8 cursor-pointer items-center gap-1.5 border-0 bg-transparent p-0 pointer-coarse:min-h-11" aria-expanded={open} onclick={() => (chosen = !open)}>
        <span class="inline-flex min-h-6 items-center rounded-sm border px-2 text-xs font-medium {badge[report.verdict]}">{report.label}</span>
        <ChevronDown size={16} class={open ? 'rotate-180' : ''} aria-hidden="true" />
      </button>
    {/if}
  </div>
  {#if unsaved}
    <p class="m-0 text-sm text-muted-foreground">Gilt erst wieder, wenn die letzte Änderung gespeichert ist.</p>
  {:else if failed}
    <Ladefehler message="Die Einschätzung hat nicht geklappt. Test-Mail und Freigabe gehen trotzdem." retry={load} />
  {:else if !report}
    <Laden karten={0} text="Wird geprüft …">
      <p class="m-0 text-sm"><span class="laden-wert">Betreff, Absender, Links und Bilder werden geprüft.</span></p>
    </Laden>
  {:else if open}
    {#if report.hints.length}
      <ul class="m-0 flex list-none flex-col divide-y border-y p-0">
        {#each report.hints as hint (hint.title)}
          <li class="flex gap-2.5 py-2 text-sm">
            {#if hint.level === 'review'}<CircleX size={16} class="mt-0.5 shrink-0 text-destructive" aria-hidden="true" />
            {:else}<CircleAlert size={16} class="mt-0.5 shrink-0 text-warn" aria-hidden="true" />{/if}
            <div class="min-w-0 [overflow-wrap:anywhere]">
              <!-- The icon's colour is not the only sign of a serious hint. -->
              <p class="m-0 font-medium">{#if hint.level === 'review'}<span class="sr-only">Bitte ansehen: </span>{/if}{hint.title}</p>
              <p class="m-0 text-xs text-muted-foreground">{hint.detail}</p>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="m-0 text-xs text-muted-foreground">
      {report.hints.length ? 'Freigeben geht trotzdem. Die Einschätzung ist keine Garantie, dass eine Mail ankommt.' : 'Betreff, Absender, Links und Bilder geprüft. Keine Garantie, dass eine Mail ankommt.'}
    </p>
  {/if}
</div>
