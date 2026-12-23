<script lang="ts">
  import { onMount } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { ChevronDown, Pencil, Plus, Trash2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, nachBereich, type RechtName } from '../api.svelte';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Role = {
    id: number;
    name: string;
    description: string;
    rights: string[];
    members: number;
    changeable: boolean;
    locked_reason: string | null;
  };
  let roles = $state<Role[] | null>(null);
  let rights = $state<RechtName[]>([]);
  let own = $state<string[]>([]);
  let draft = $state<Record<number, string[]>>({});
  let fehler = $state<string | null>(null);
  // With `role` the message belongs to that card (next to its button), otherwise to the top of the page.
  let message = $state<{ art: 'ok' | 'fehler'; text: string; role?: number } | null>(null);
  let busy = $state(false);
  // On the phone (below `sm`) the roles are closed; these were opened.
  const phone = new MediaQuery('max-width: 639px');
  let opened = $state<number[]>([]);
  const shown = (r: Role) => !phone.current || opened.includes(r.id);
  const toggle = (r: Role) => (opened = opened.includes(r.id) ? opened.filter((x) => x !== r.id) : [...opened, r.id]);

  // One dialog for a new role (`edit` empty) and for the name and description of an existing one.
  let dialog = $state(false);
  let edit = $state<Role | null>(null);
  let name = $state('');
  let description = $state('');
  let dialogError = $state<string | null>(null);
  let removing = $state<Role | null>(null);

  function openDialog(r: Role | null) {
    edit = r;
    name = r?.name ?? '';
    description = r?.description ?? '';
    dialogError = null;
    dialog = true;
  }

  async function load() {
    fehler = null;
    const r = await anfrage<{ roles: Role[]; rights: RechtName[]; own_rights: string[] }>('GET', 'roles');
    if (r.status === 200) {
      roles = r.daten.roles;
      rights = r.daten.rights;
      own = r.daten.own_rights;
      draft = Object.fromEntries(roles.map((x) => [x.id, [...x.rights]]));
    } else fehler = r.fehler;
  }
  onMount(load);

  const changed = (r: Role) => [...(draft[r.id] ?? [])].sort().join() !== [...r.rights].sort().join();
  // Nobody hands out more than they hold; the server decides, this only greys out what it would refuse.
  const disabled = (r: Role, right: string) => !r.changeable || (!draft[r.id]?.includes(right) && !own.includes(right));

  async function save(role: Role) {
    busy = true;
    const r = await anfrage('POST', `roles/${role.id}/rights`, { rights: draft[role.id] });
    busy = false;
    message =
      r.status === 200
        ? { art: 'ok', text: `Rechte der Rolle „${role.name}“ gespeichert.`, role: role.id }
        : { art: 'fehler', text: r.fehler ?? 'Das Speichern ist fehlgeschlagen.', role: role.id };
    // Nothing was saved (e.g. confirmation cancelled): keep the selection so the person can try again.
    if (r.status === 200) await load();
  }

  async function saveDialog(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    dialogError = null;
    const role = edit;
    const text = { name: name.trim(), description: description.trim() };
    const r = await anfrage<{ id?: number }>('POST', role ? `roles/${role.id}` : 'roles', role ? text : { ...text, rights: [] });
    busy = false;
    if (r.status !== 200) {
      dialogError = r.fehler;
      return;
    }
    dialog = false;
    message = role
      ? { art: 'ok', text: `Rolle „${text.name}“ gespeichert.`, role: role.id }
      : { art: 'ok', text: `Rolle „${text.name}“ angelegt. Jetzt die Rechte wählen.` };
    // A new role opens right away: its rights are the next step.
    if (!role && r.daten.id) opened = [...opened, r.daten.id];
    // Only the texts changed: an unsaved choice of rights on this page stays.
    if (role && roles) roles = roles.map((x) => (x.id === role.id ? { ...x, ...text } : x));
    else await load();
  }

  async function remove() {
    const role = removing;
    if (!role) return;
    busy = true;
    const r = await anfrage('POST', `roles/${role.id}/delete`, {});
    busy = false;
    removing = null;
    message =
      r.status === 200
        ? { art: 'ok', text: `Rolle „${role.name}“ gelöscht.` }
        : { art: 'fehler', text: r.fehler ?? 'Das Löschen ist fehlgeschlagen.', role: role.id };
    if (r.status === 200) await load();
  }
</script>

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <div>
    <h2 class="m-0 text-base">Rollen</h2>
    <p class="m-0 text-sm text-muted-foreground">Eine Rolle legt fest, was jemand darf. Sie gilt bei jedem Newsletter gleich.</p>
  </div>
  <Button onclick={() => openDialog(null)}><Plus size={16} aria-hidden="true" />Rolle anlegen</Button>
</div>

{#if message && message.role === undefined}<div class="mb-4"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={load} />
  {:else if !roles}
    <Laden form="liste">
      <!-- Zwei Spalten wie die Karten; die Höhe hängt von den Rechten ab und ist nur geschätzt. -->
      <div class="grid gap-4 lg:grid-cols-2">
        {#each { length: 2 }, i (i)}
          <div class="flex flex-col gap-3 rounded-xl border p-4">
            <div>
              <Skeleton class="h-5 w-1/3" />
              <Skeleton class="mt-2 h-4 w-2/3" />
            </div>
            {#if !phone.current}
              {#each { length: 8 }, j (j)}
                <div class="flex items-start gap-2.5"><Skeleton class="mt-1 size-4 shrink-0" /><Skeleton class="h-4 w-4/5" /></div>
              {/each}
              <Skeleton class="h-9 w-32" />
            {/if}
          </div>
        {/each}
      </div>
    </Laden>
  {:else if roles.length === 0}
    <p class="m-0 text-sm text-muted-foreground">Noch keine Rolle. Legen Sie eine an und wählen Sie, was sie darf.</p>
  {:else}
    <div class="grid gap-4 lg:grid-cols-2">
      {#each roles as role (role.id)}
        <section class="flex flex-col gap-3 rounded-xl border p-4" aria-labelledby="role-{role.id}">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0 flex-1">
              <h3 id="role-{role.id}" class="break-words">
                {#if phone.current}
                  <button type="button" class="flex min-h-11 w-full items-center gap-2 text-left" aria-expanded={shown(role)} aria-controls="role-{role.id}-body" onclick={() => toggle(role)}>
                    <ChevronDown size={18} aria-hidden="true" class="shrink-0 transition-transform motion-reduce:transition-none {shown(role) ? '' : '-rotate-90'}" />
                    <span class="min-w-0 [overflow-wrap:anywhere]">{role.name}</span>
                  </button>
                {:else}
                  {role.name}
                {/if}
              </h3>
              <p class="m-0 break-words text-sm text-muted-foreground">{role.description || 'Ohne Beschreibung'} · {role.members === 0 ? 'niemand hat sie' : role.members === 1 ? '1 Person' : `${role.members} Personen`}</p>
              {#if !shown(role) && changed(role)}<p class="m-0 mt-1 text-sm font-medium">Änderungen noch nicht gespeichert.</p>{/if}
            </div>
            {#if role.changeable}
              <Button variant="outline" size="sm" class="min-h-9 shrink-0" aria-label="Name und Beschreibung der Rolle {role.name} ändern" onclick={() => openDialog(role)}><Pencil size={16} aria-hidden="true" />Ändern</Button>
            {/if}
          </div>
          <div id="role-{role.id}-body" class="flex flex-col gap-3 empty:hidden">
            {#if shown(role)}
              {#if !role.changeable}
                <p class="m-0 rounded-md bg-muted px-3 py-2 text-sm">{role.locked_reason} Ändern kann die Rolle nur, wer mindestens so viel darf.</p>
              {:else if rights.some((r) => disabled(role, r.recht))}
                <p class="m-0 text-xs text-muted-foreground">Ausgegraute Rechte können Sie nicht vergeben, weil Sie sie selbst nicht haben.</p>
              {/if}
              {#each nachBereich(rights) as [bereich, liste] (bereich)}
                <fieldset class="m-0 border-0 p-0">
                  <legend class="mb-1 text-xs font-medium text-muted-foreground">{bereich}</legend>
                  <ul class="m-0 flex list-none flex-col gap-0.5 p-0">
                    {#each liste as r (r.recht)}
                      <li>
                        <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                          <input
                            type="checkbox"
                            class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                            checked={draft[role.id]?.includes(r.recht)}
                            disabled={disabled(role, r.recht)}
                            onchange={(e) => {
                              const on = e.currentTarget.checked;
                              const l = draft[role.id] ?? [];
                              draft[role.id] = on ? [...l, r.recht] : l.filter((x) => x !== r.recht);
                            }}
                          />
                          <span class={disabled(role, r.recht) ? 'text-muted-foreground' : ''}>{r.beschreibung}</span>
                        </label>
                      </li>
                    {/each}
                  </ul>
                </fieldset>
              {/each}
            {/if}
          </div>
          {#if message?.role === role.id && (message.art === 'fehler' || !changed(role))}<Meldung art={message.art}>{message.text}</Meldung>{/if}
          {#if role.changeable && shown(role)}
            <div class="flex flex-wrap items-center gap-2">
              <Button size="sm" class="min-h-9" disabled={busy || !changed(role)} onclick={() => save(role)}>Rechte speichern</Button>
              {#if role.members === 0}
                <Button variant="outline" size="sm" class="min-h-9" onclick={() => (removing = role)}><Trash2 size={16} aria-hidden="true" />Löschen</Button>
              {/if}
            </div>
          {/if}
        </section>
      {/each}
    </div>
  {/if}
</div>

<Dialog.Root bind:open={dialog}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={saveDialog} novalidate>
      <Dialog.Header>
        <Dialog.Title>{edit ? 'Rolle ändern' : 'Rolle anlegen'}</Dialog.Title>
        <Dialog.Description>{edit ? 'Wer die Rolle hat und ihre Rechte bleiben wie sie sind.' : 'Eine neue Rolle hat zunächst keine Rechte.'}</Dialog.Description>
      </Dialog.Header>
      <Feld id="role-name" titel="Name" fehler={dialogError}>
        <Input id="role-name" autocomplete="off" bind:value={name} oninput={() => (dialogError = null)} />
      </Feld>
      <Feld id="role-description" titel="Beschreibung">
        <Input id="role-description" autocomplete="off" bind:value={description} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (dialog = false)}>Abbrechen</Button>
        <Button type="submit" disabled={busy || !name.trim()}>{edit ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={() => removing !== null, (o) => { if (!o) removing = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Rolle „{removing?.name}“ löschen?</Dialog.Title>
      <Dialog.Description>Niemand hat diese Rolle. Sie ist danach weg.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (removing = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={busy} onclick={remove}>Rolle löschen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
