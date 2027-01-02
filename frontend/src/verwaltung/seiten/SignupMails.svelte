<script lang="ts">
  // Page "Mails an Leser" (cards DD603CB1, 336C5489): per newsletter the signup mails, the system mail "Neuer
  // Abmelde-Link" and the confirmation pages, each with its state.
  import { onMount } from 'svelte';
  import { ChevronRight } from '@lucide/svelte';
  import { adminRequest as request, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import StatusLabel from '../StatusLabel.svelte';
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

  /** Mails grouped by newsletter, in the order of the list. */
  const groups = $derived.by(() => {
    const out: { id: number; name: string; mails: MailSummary[] }[] = [];
    for (const m of mails ?? []) {
      // The texts of the whole installation belong to no newsletter: a group of their own.
      const id = m.key.startsWith('installation-') ? 0 : m.newsletter_id;
      let g = out.find((x) => x.id === id);
      if (!g) out.push((g = { id, name: id ? m.name : 'Für die ganze Installation', mails: [] }));
      g.mails.push(m);
    }
    return out;
  });
</script>

<PageHeader title="Mails an Leser" description="Alle Mails und Seiten zum Ändern: was Leser bekommen und sehen, und die Mails an Ihr Team." />

{#if loadError}
  <LoadError text="Die Mails und Seiten konnten nicht geladen werden." erneut={load} />
{:else if mails === null}
  <Loading text="Mails und Seiten werden geladen …" zeilen={3} />
{:else if groups.length === 0}
  <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
    <p class="m-0 font-medium text-foreground">Noch kein Newsletter.</p>
    <p class="mt-1 mb-0">Mails und Seiten gehören zu einem Newsletter. Sobald es einen gibt, stehen sie hier.</p>
  </div>
{:else}
  <div class="inhalt-ein flex max-w-[880px] flex-col gap-8">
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
                          <!-- Solid red on purpose (card E0F04C3A): these two need action; grey was too easy to miss. -->
                          <span class="rounded-sm border px-2 py-0.5 text-xs {m.state === 'draft' ? 'border-transparent bg-(--alert) font-semibold text-white' : 'text-muted-foreground'}">{stateLabel(m.state)}</span>
                          {#if !m.sent}<span class="rounded-sm bg-(--alert) px-2 py-0.5 text-xs font-semibold text-white">geht gerade nicht raus</span>
                          {:else if !m.enabled}<StatusLabel status="neutral" word="ausgeschaltet" class="text-[13px]" />{/if}
                        </span>
                        <span class="text-sm break-words text-muted-foreground">{m.is_page ? 'Titel' : 'Betreff'}: {m.subject}</span>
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
    <section class="flex flex-col gap-2" aria-labelledby="messages-title">
      <h2 id="messages-title" class="m-0 text-base">Meldungen im Formular</h2>
      <a class="list-row flex items-center gap-4 rounded-xl border px-4 py-3 no-underline" href={href('/reader-mails/messages')}>
        <span class="min-w-0 flex-1 text-sm text-muted-foreground">Was Leser beim Eintragen lesen, etwa bei einer falschen Adresse oder wenn die Bot-Prüfung nicht klappt.</span>
        <span class="flex shrink-0 items-center gap-1 text-sm text-foreground">Bearbeiten<ChevronRight size={16} aria-hidden="true" /></span>
      </a>
    </section>
  </div>
{/if}
