<script lang="ts">
  // Page "Anmelde-Mails" (card DD603CB1): confirmation and welcome mail of each newsletter with their state.
  import { onMount } from 'svelte';
  import { ChevronRight } from '@lucide/svelte';
  import { adminRequest as request, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import { stateLabel, type MailSummary } from '../signupMails';

  let mails = $state<MailSummary[] | null>(null);
  let loadError = $state(false);

  async function load() {
    loadError = false;
    const r = await request<{ mails: MailSummary[] }>('GET', 'signup-mails');
    if (r.status === 200) mails = r.data.mails;
    else loadError = true;
  }
  onMount(load);

  /** Mails grouped by newsletter, in the order of the list. */
  const groups = $derived.by(() => {
    const out: { id: number; name: string; mails: MailSummary[] }[] = [];
    for (const m of mails ?? []) {
      let g = out.find((x) => x.id === m.newsletter_id);
      if (!g) out.push((g = { id: m.newsletter_id, name: m.name, mails: [] }));
      g.mails.push(m);
    }
    return out;
  });
</script>

<PageHeader title="Anmelde-Mails" description="Was neue Leser bekommen: die Bestätigungs-Mail nach dem Eintragen und die Willkommens-Mail nach dem Klick." />

{#if loadError}
  <LoadError text="Die Anmelde-Mails konnten nicht geladen werden." erneut={load} />
{:else if mails === null}
  <Loading text="Anmelde-Mails werden geladen …" zeilen={2} />
{:else if groups.length === 0}
  <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
    <p class="m-0 font-medium text-foreground">Noch kein Newsletter.</p>
    <p class="mt-1 mb-0">Anmelde-Mails gehören zu einem Newsletter. Sobald es einen gibt, stehen seine Mails hier.</p>
  </div>
{:else}
  <div class="inhalt-ein flex flex-col gap-6">
    {#each groups as g (g.id)}
      <section class="flex flex-col gap-2" aria-label={groups.length > 1 ? g.name : 'Anmelde-Mails'}>
        {#if groups.length > 1}<h2 class="m-0 text-base">{g.name}</h2>{/if}
        <ul class="m-0 flex list-none flex-col gap-3 p-0">
          {#each g.mails as m (m.key)}
            <li class="rounded-xl border">
              <a class="flex items-center gap-4 rounded-xl p-4 no-underline hover:bg-muted/50" href={href(`/anmelde-mails/${m.key}`)}>
                <div class="flex min-w-0 flex-1 flex-col gap-1">
                  <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <span class="font-medium text-foreground">{m.label}</span>
                    <span class="rounded-full border px-2 py-0.5 text-xs {m.state === 'draft' ? 'border-warn/40 bg-warn-soft text-warn' : 'text-muted-foreground'}">{stateLabel(m.state)}</span>
                    {#if !m.sent}<span class="rounded-full border border-warn/40 bg-warn-soft px-2 py-0.5 text-xs text-warn">geht gerade nicht raus</span>
                    {:else if !m.enabled}<span class="rounded-full border px-2 py-0.5 text-xs text-muted-foreground">ausgeschaltet</span>{/if}
                  </span>
                  <span class="text-sm break-words text-muted-foreground">Betreff: {m.subject}</span>
                </div>
                <span class="flex shrink-0 items-center gap-1 text-sm text-foreground">Bearbeiten<ChevronRight size={16} aria-hidden="true" /></span>
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
{/if}
