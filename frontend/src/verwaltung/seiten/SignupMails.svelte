<script lang="ts">
  // Page "Mails an Leser" (cards DD603CB1, 336C5489): per newsletter the signup mails, the system mail "Neuer
  // Abmelde-Link" and the confirmation pages, each with its state.
  import { onMount } from 'svelte';
  import { ChevronRight } from '@lucide/svelte';
  import { adminRequest as request, app, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import { sections, stateLabel, type MailSummary } from '../signupMails';

  let mails = $state<MailSummary[] | null>(null);
  let loadError = $state(false);

  async function load() {
    loadError = false;
    const r = await request<{ mails: MailSummary[] }>('GET', 'signup-mails');
    if (r.status === 200) mails = r.data.mails;
    else loadError = true;
  }
  onMount(load);

  /** Placeholder: the built-in entries per section, so headings and cards stand where they will. */
  const EXPECTED = {
    signup: ['Bestätigungs-Mail', 'Willkommens-Mail'],
    system: ['Neuer Abmelde-Link', 'Schon angemeldet'],
    pages: ['Anmeldeseite', 'Bitte bestätigen', 'Anmeldung bestätigt', 'Abgemeldet', 'Link abgelaufen'],
  } as const;
  // Subjects carry the names of the newsletter and the sender: always the same number of lines, so nothing moves.
  const SUBJECT = 'line-clamp-2 min-h-[2lh] text-sm break-words text-muted-foreground sm:line-clamp-1 sm:min-h-0';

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

<PageHeader title="Mails an Leser" description="Was Leser bekommen und sehen: Mails rund um die Anmeldung, die Mail mit einem neuen Abmelde-Link und die Seiten nach Anmelden, Bestätigen und Abmelden." />

{#if loadError}
  <LoadError text="Die Mails und Seiten konnten nicht geladen werden." erneut={load} />
{:else if mails === null}
  <Loading text="Mails und Seiten werden geladen …">
    <div class="flex max-w-[880px] flex-col gap-8">
      <div class="flex flex-col gap-5">
        {#if (app.sitzung?.mandanten.length ?? 0) > 1}<h2 class="m-0 text-lg"><span class="laden-wert">{app.sitzung?.mandant.name}</span></h2>{/if}
        {#each sections as s (s.id)}
          <div class="flex flex-col gap-2">
            <div>
              <h3 class="m-0 text-base">{s.title}</h3>
              <p class="m-0 text-sm text-muted-foreground">{s.hint}</p>
            </div>
            <ul class="m-0 flex list-none flex-col gap-2 p-0">
              {#each EXPECTED[s.id] as label (label)}
                <li class="rounded-xl border">
                  <div class="flex items-center gap-4 px-4 py-3">
                    <div class="flex min-w-0 flex-1 flex-col gap-1">
                      <span class="flex flex-wrap items-center gap-x-3 gap-y-1"><span class="laden-wert font-medium">{label}</span><span class="laden-wert rounded-sm border px-2 py-0.5 text-xs">Standardtext</span></span>
                      <span class={SUBJECT}><span class="laden-wert">Betreff: Bitte bestätigen Sie Ihre Anmeldung</span></span>
                    </div>
                    <span class="shrink-0 text-sm"><span class="laden-wert">Bearbeiten</span></span>
                  </div>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    </div>
  </Loading>
{:else if groups.length === 0}
  <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
    <p class="m-0 font-medium text-foreground">Noch kein Newsletter.</p>
    <p class="mt-1 mb-0">Mails und Seiten gehören zu einem Newsletter. Sobald es einen gibt, stehen sie hier.</p>
  </div>
{:else}
  <div class="flex max-w-[880px] flex-col gap-8">
    {#each groups as g (g.id)}
      <section class="flex flex-col gap-5" aria-label={groups.length > 1 ? g.name : 'Mails an Leser'}>
        {#if groups.length > 1}<h2 class="m-0 text-lg">{g.name}</h2>{/if}
        {#each sections as s (s.id)}
          {@const list = g.mails.filter((m) => m.section === s.id)}
          {#if list.length}
            <section class="flex flex-col gap-2" aria-labelledby="section-{g.id}-{s.id}">
              <div>
                <h3 id="section-{g.id}-{s.id}" class="m-0 text-base">{s.title}</h3>
                <p class="m-0 text-sm text-muted-foreground">{s.hint}</p>
              </div>
              <ul class="m-0 flex list-none flex-col gap-2 p-0">
                {#each list as m (m.key)}
                  <li class="list-row rounded-xl border">
                    <a class="flex items-center gap-4 rounded-xl px-4 py-3 no-underline" href={href(`/reader-mails/${m.key}`)}>
                      <div class="flex min-w-0 flex-1 flex-col gap-1">
                        <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
                          <span class="font-medium text-foreground">{m.label}</span>
                          <span class="rounded-sm border px-2 py-0.5 text-xs {m.state === 'draft' ? 'border-warn/40 bg-warn-soft text-warn' : 'text-muted-foreground'}">{stateLabel(m.state)}</span>
                          {#if !m.sent}<span class="rounded-sm border border-warn/40 bg-warn-soft px-2 py-0.5 text-xs text-warn">geht gerade nicht raus</span>
                          {:else if !m.enabled}<span class="rounded-sm border px-2 py-0.5 text-xs text-muted-foreground">ausgeschaltet</span>{/if}
                        </span>
                        <span class={SUBJECT}>{m.is_page ? 'Titel' : 'Betreff'}: {m.subject}</span>
                      </div>
                      <span class="flex shrink-0 items-center gap-1 text-sm text-foreground">Bearbeiten<ChevronRight size={16} aria-hidden="true" /></span>
                    </a>
                  </li>
                {/each}
              </ul>
            </section>
          {/if}
        {/each}
      </section>
    {/each}
  </div>
{/if}
