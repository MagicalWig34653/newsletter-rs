<script lang="ts">
  // One bar per send: delivered and failed side by side in one stripe, scaled to the biggest send. The numbers stand
  // next to each bar, so no pointing is needed to read them.
  import { zahl } from './api.svelte';
  import { sendDate, type Send } from './overview-chart';

  let { sends }: { sends: Send[] } = $props();
  const biggest = $derived(Math.max(1, ...sends.map((s) => s.delivered + s.failed)));
  const share = (n: number) => `${(n / biggest) * 100}%`;
</script>

<ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-sm">
  {#each sends as s (s.id)}
      <li
        class="grid items-center gap-x-2 grid-cols-[minmax(0,9rem)_minmax(0,1fr)] sm:grid-cols-[minmax(0,12rem)_minmax(0,1fr)_auto]"
        data-testid="send-bar"
      >
        <span class="flex min-w-0 items-baseline gap-1.5">
          <span class="shrink-0 text-xs text-muted-foreground">{sendDate(s)}</span>
          <span class="truncate" title={s.subject}>{s.subject}</span>
        </span>
        <span class="flex h-3 min-w-0 gap-0.5" aria-hidden="true">
          {#if s.delivered > 0}<span class="rounded-l-sm rounded-r-sm bg-chart-1" style="width:{share(s.delivered)}"></span>{/if}
          {#if s.failed > 0}<span class="min-w-[3px] rounded-sm bg-destructive" style="width:{share(s.failed)}"></span>{/if}
        </span>
        <span class="col-span-2 whitespace-nowrap text-left text-xs text-muted-foreground sm:col-span-1 sm:text-right">
          {zahl(s.delivered)} zugestellt · <span class={s.failed ? 'font-medium text-foreground' : ''}>{zahl(s.failed)} gescheitert</span>
        </span>
      </li>
  {/each}
</ul>
