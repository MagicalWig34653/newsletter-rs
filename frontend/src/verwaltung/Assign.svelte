<script lang="ts">
  // "Assign to another customer": one button and one dialog for every kind of object. Only for who manages all
  // customers; for everyone else there is no button. The dialog shows beforehand what moves; the server assigns only
  // if that preview is still true.
  import { ArrowRightLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app } from './api.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  type ObjectType = 'person' | 'group' | 'recipient' | 'newsletter' | 'tag' | 'form' | 'campaign' | 'mail_server' | 'domain' | 'website_connection';
  type Choice = { id: number; name: string };
  type Target = { id: number; name: string; groups: Choice[]; newsletters: Choice[] };
  type Preview = {
    source: string;
    target: string;
    moves: string[];
    changes: string[];
    existing: string[];
    blocked: string[];
    warnings: string[];
    needs_consent: boolean;
    confirm_name: string | null;
    code: string;
  };

  let {
    type,
    ids = [],
    what,
    source = undefined,
    label = 'Anderem Newsletter zuweisen',
    ariaLabel = undefined,
    size = 'sm',
    ondone = () => {},
  }: {
    type: ObjectType;
    ids?: number[];
    /** What is assigned, in words: „Tag „Kurs““, „3 Empfänger“. */
    what: string;
    /** The customer that has it now; default is the chosen one. */
    source?: number;
    label?: string;
    ariaLabel?: string;
    size?: 'sm' | 'default';
    ondone?: () => unknown;
  } = $props();

  let open = $state(false);
  let targets = $state<Target[] | null>(null);
  let loadError = $state<string | null>(null);
  let target = $state(0);
  let groups = $state<number[]>([]);
  let includeMembers = $state(false);
  let newsletter = $state(0);
  let consent = $state(false);
  let typedName = $state('');
  let preview = $state<Preview | null>(null);
  let checking = $state(false);
  let error = $state<string | null>(null);
  let changed = $state(false);
  let saving = $state(false);
  let done = $state<Preview | null>(null);
  // Answers to an older choice are dropped.
  let asked = 0;

  const from = $derived(source ?? app.sitzung?.mandant.id ?? 0);
  const others = $derived((targets ?? []).filter((t) => t.id !== from));
  const chosen = $derived(others.find((t) => t.id === target));
  const nameOk = $derived(!preview?.confirm_name || typedName.trim().toLowerCase() === preview.confirm_name.toLowerCase());
  const ready = $derived(!!preview && !checking && !preview.blocked.length && (!preview.needs_consent || consent) && nameOk);

  const request = () => ({
    object_type: type,
    // Address and website connection belong to the customer itself.
    ids:
      type === 'domain' || type === 'website_connection' ? [from]
      // The customer's own newsletter.
      : type === 'newsletter' ? (targets ?? []).find((t) => t.id === from)?.newsletters.slice(0, 1).map((n) => n.id) ?? []
      : ids,
    target_customer: target,
    ...(type === 'person' ? { source_customer: from, group_ids: groups } : {}),
    ...(type === 'group' ? { include_members: includeMembers } : {}),
    ...((type === 'recipient' || type === 'newsletter') && newsletter ? { target_newsletter: newsletter } : {}),
    consent_confirmed: consent,
    confirm_name: typedName.trim(),
  });

  async function loadTargets() {
    loadError = null;
    const r = await anfrage<{ customers: Target[] }>('GET', 'assign/targets');
    if (r.status === 200) targets = r.daten.customers;
    else loadError = r.fehler;
  }

  function start() {
    open = true;
    targets = preview = done = null;
    target = newsletter = 0;
    groups = [];
    includeMembers = consent = changed = false;
    typedName = '';
    error = null;
    void loadTargets();
  }

  async function check() {
    const mine = ++asked;
    preview = null;
    error = null;
    changed = false;
    if (!target) return;
    checking = true;
    const r = await anfrage<Preview>('POST', 'assign/preview', request());
    if (mine !== asked) return;
    checking = false;
    if (r.status === 200) preview = r.daten;
    else error = r.fehler;
  }

  function chooseTarget(id: number) {
    target = id;
    // Every customer has its own groups and newsletters.
    groups = [];
    newsletter = 0;
    consent = false;
    void check();
  }

  async function assign(e: SubmitEvent) {
    e.preventDefault();
    if (!preview || !ready) return;
    saving = true;
    error = null;
    const r = await anfrage<Preview & { preview?: Preview }>('POST', 'assign', { ...request(), code: preview.code });
    saving = false;
    if (r.status === 200) done = r.daten;
    else {
      error = r.fehler;
      if (r.daten.preview) {
        changed = r.status === 409;
        preview = r.daten.preview;
      }
    }
  }

  function close(isOpen: boolean) {
    open = isOpen;
    if (!isOpen && done) void ondone();
  }
</script>

{#snippet list(title: string, lines: string[], strong = false)}
  {#if lines.length}
    <div>
      <h3 class="m-0 text-sm font-semibold">{title}</h3>
      <ul class="m-0 mt-1 grid gap-1 pl-4 text-sm [overflow-wrap:anywhere] {strong ? 'font-semibold' : ''}">
        {#each lines as line, i (i)}<li>{line}</li>{/each}
      </ul>
    </div>
  {/if}
{/snippet}

{#if app.sitzung?.superadmin}
  <Button type="button" variant="outline" {size} class="h-auto min-h-9 py-1.5 whitespace-normal" aria-label={ariaLabel} onclick={start}>
    <ArrowRightLeft size={16} aria-hidden="true" />{label}
  </Button>

  <Dialog.Root {open} onOpenChange={close}>
    <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg" data-testid="assign-dialog">
      {#if done}
        <Dialog.Header>
          <Dialog.Title>Zugewiesen</Dialog.Title>
          <Dialog.Description class="[overflow-wrap:anywhere]">{what} {ids.length > 1 ? 'gehören' : 'gehört'} jetzt zu „{done.target}“.</Dialog.Description>
        </Dialog.Header>
        {@render list('Mitgenommen', done.moves.map((line) => line.replaceAll('gehört dann', 'gehört jetzt').replaceAll('gehören dann', 'gehören jetzt')))}
        {@render list('Das hat sich geändert', [...done.changes, ...done.existing])}
        <Dialog.Footer>
          <Button onclick={() => close(false)}>Schließen</Button>
        </Dialog.Footer>
      {:else}
        <form class="grid min-w-0 gap-4" onsubmit={assign} novalidate>
          <Dialog.Header>
            <Dialog.Title>Anderem Newsletter zuweisen</Dialog.Title>
            <Dialog.Description class="[overflow-wrap:anywhere]">{what}. Sie sehen zuerst, was mitgeht; geändert wird erst mit „Zuweisen“.</Dialog.Description>
          </Dialog.Header>

          {#if loadError}
            <Ladefehler text={loadError} erneut={loadTargets} />
          {:else if !targets}
            <Laden text="Newsletter werden geladen …">
              <div class="grid gap-1.5 text-sm font-medium">Ziel-Newsletter<Skeleton class="h-10 w-full" /></div>
            </Laden>
          {:else if !others.length}
            <Meldung art="info">Es gibt noch keinen anderen Newsletter. Legen Sie ihn zuerst unter „Newsletter“ an.</Meldung>
          {:else}
            <label class="grid gap-1.5 text-sm font-medium">
              Ziel-Newsletter
              <select class="feld-auswahl h-10 min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm font-normal dark:bg-input/30" value={target} onchange={(e) => chooseTarget(Number(e.currentTarget.value))}>
                <option value={0}>Bitte wählen</option>
                {#each others as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
              </select>
            </label>
            {#if chosen && type === 'person'}
              <fieldset class="m-0 border-0 p-0">
                <legend class="mb-1 text-sm font-medium">Gruppen bei {chosen.name}</legend>
                <div class="flex flex-wrap gap-x-5">
                  {#each chosen.groups as g (g.id)}
                    <label class="flex min-h-9 items-center gap-2.5 text-sm">
                      <input type="checkbox" class="size-4 accent-[var(--color-brand)]" checked={groups.includes(g.id)} onchange={(e) => { groups = e.currentTarget.checked ? [...groups, g.id] : groups.filter((x) => x !== g.id); void check(); }} />{g.name}
                    </label>
                  {/each}
                </div>
              </fieldset>
            {/if}
            {#if chosen && type === 'group'}
              <label class="flex items-start gap-2.5 text-sm">
                <input type="checkbox" class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]" bind:checked={includeMembers} onchange={check} />
                <span>Die Mitglieder gehören dann auch zu {chosen.name}</span>
              </label>
            {/if}
            {#if chosen && (type === 'recipient' || type === 'newsletter') && chosen.newsletters.length > 1}
              <label class="grid gap-1.5 text-sm font-medium">
                In welchen Newsletter
                <select class="feld-auswahl h-10 min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm font-normal dark:bg-input/30" value={newsletter || chosen.newsletters[0].id} onchange={(e) => { newsletter = Number(e.currentTarget.value); void check(); }}>
                  {#each chosen.newsletters as n (n.id)}<option value={n.id}>{n.name}</option>{/each}
                </select>
              </label>
            {/if}
          {/if}

          {#if checking}
            <Laden text="Vorschau wird erstellt …">
              <div class="grid gap-3 rounded-xl border p-3">
                {#each ['Das geht mit', 'Das ändert sich'] as title (title)}
                  <div>
                    <h3 class="m-0 text-sm font-semibold">{title}</h3>
                    <Skeleton class="mt-2 h-4 w-5/6" />
                    <Skeleton class="mt-2 h-4 w-2/3" />
                  </div>
                {/each}
              </div>
            </Laden>
          {/if}
          {#if error}<Meldung art={changed ? 'warnung' : 'fehler'}>{error}</Meldung>{/if}
          {#if preview}
            <div class="grid gap-3 rounded-xl border p-3" data-testid="assign-preview">
              {#if preview.blocked.length}
                <Meldung>
                  <p class="m-0 font-semibold">Geht gerade nicht</p>
                  {#each preview.blocked as line, i (i)}<p class="m-0 mt-1 [overflow-wrap:anywhere]">{line}</p>{/each}
                </Meldung>
              {:else}
                {@render list('Das geht mit', preview.moves)}
                {@render list('Das ändert sich', preview.changes)}
                {@render list('Schon vorhanden', preview.existing)}
                {@render list('Nicht rückgängig zu machen', preview.warnings, true)}
              {/if}
            </div>
            {#if preview.needs_consent && !preview.blocked.length}
              <label class="flex items-start gap-2.5 text-sm">
                <input type="checkbox" class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]" bind:checked={consent} />
                <span>Die Einwilligung dieser Empfänger gilt auch für „{preview.target}“. Das habe ich geprüft.</span>
              </label>
            {/if}
            {#if preview.confirm_name && !preview.blocked.length}
              <label class="grid gap-1.5 text-sm">
                <span>Zur Sicherheit den Namen des bisherigen Newsletters eintippen: <strong>{preview.confirm_name}</strong></span>
                <Input class="h-10" autocomplete="off" bind:value={typedName} />
              </label>
            {/if}
          {/if}

          <Dialog.Footer class="sticky -bottom-4 bg-popover">
            <Button type="button" variant="outline" onclick={() => close(false)}>Abbrechen</Button>
            <Button type="submit" disabled={!ready || saving}>{saving ? 'Wird zugewiesen …' : 'Zuweisen'}</Button>
          </Dialog.Footer>
        </form>
      {/if}
    </Dialog.Content>
  </Dialog.Root>
{/if}
