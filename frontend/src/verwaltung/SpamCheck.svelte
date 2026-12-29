<script lang="ts">
  // Spam assessment of the saved draft. It only warns: test mail and approval work in every state of this box.
  import { onMount } from 'svelte';
  import { anfrage } from './api.svelte';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import StatusIcon from './StatusIcon.svelte';
  import StatusLabel from './StatusLabel.svelte';

  type Report = {
    verdict: 'clean' | 'hints' | 'review';
    label: string;
    hints: { level: 'review' | 'hint'; title: string; detail: string }[];
  };

  // `verdict`: the short result, for the column to name while this box is scrolled out of it.
  let { id, unsaved, verdict = $bindable('') }: { id: string; unsaved: boolean; verdict?: string } = $props();
  let report = $state<Report | null>(null);
  let failed = $state(false);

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
</script>

<div class="flex flex-col gap-2" data-testid="spam-check">
  <div class="flex min-h-5 flex-wrap items-center justify-between gap-x-2 gap-y-1" data-testid="spam-verdict">
    <h3 class="m-0 text-sm font-semibold">Spam-Einschätzung</h3>
    {#if report && !unsaved && !failed}
      <StatusLabel status={report.verdict === 'clean' ? 'ok' : 'warning'} word={report.label} class="text-[13px] font-medium" />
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
  {:else}
    {#if report.hints.length}
      <ul class="m-0 flex list-none flex-col divide-y border-y p-0">
        {#each report.hints as hint (hint.title)}
          <li class="flex gap-2.5 py-2 text-sm">
            <StatusIcon status="warning" size={16} class="mt-0.5" />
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
