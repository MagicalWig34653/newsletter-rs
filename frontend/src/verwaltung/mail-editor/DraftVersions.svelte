<script lang="ts">
  // Earlier versions of a draft (concept 6): what the draft looked like before a save changed it. Bringing one back
  // keeps the content until now as an earlier version too, so nothing is lost either way.
  import { anfrage, zeit } from '../api.svelte';
  import Vorschau from '../Vorschau.svelte';
  import VersionHistory, { type VersionContent, type VersionItem } from './VersionHistory.svelte';

  type Version = { id: number; subject: string; edited_at: string | null; edited_by: string | null; kind: 'blocks' | 'html' | 'text'; excerpt: string };

  let {
    open = $bindable(false),
    draft,
    current,
    editable,
    before,
    onrestored,
  }: {
    open: boolean;
    draft: number;
    current: VersionContent;
    editable: boolean;
    /** Saves what is not saved yet; false = not saved, nothing is restored. */
    before: () => Promise<boolean>;
    onrestored: () => Promise<void>;
  } = $props();

  let list = $state<VersionItem[] | null>(null);
  let failed = $state<string | null>(null);

  async function load() {
    failed = null;
    list = null;
    const r = await anfrage<{ versions: Version[] }>('GET', `campaigns/${draft}/versions`);
    if (r.status === 200)
      list = r.daten.versions.map((v) => ({ id: v.id, subject: v.subject, excerpt: v.excerpt, when: `${v.edited_at ? zeit(v.edited_at) : 'ohne Zeitangabe'}${v.edited_by ? ` · ${v.edited_by}` : ''}` }));
    else failed = r.fehler ?? 'Die früheren Fassungen lassen sich gerade nicht laden.';
  }
  $effect(() => {
    if (open) void load();
  });

  async function content(version: number): Promise<VersionContent | string> {
    const r = await anfrage<VersionContent>('GET', `campaigns/${draft}/versions/${version}`);
    return r.status === 200 ? r.daten : (r.fehler ?? 'Die Fassung lässt sich gerade nicht laden.');
  }

  async function restore(version: number): Promise<string | null> {
    if (!(await before())) return 'Ihre letzte Änderung ist noch nicht gespeichert. Bitte kurz warten und erneut versuchen.';
    const r = await anfrage('POST', `campaigns/${draft}/versions/restore`, { version });
    if (r.status !== 200) return r.fehler ?? 'Die Fassung ließ sich nicht wiederherstellen.';
    await onrestored();
    return null;
  }
</script>

{#snippet frame(c: VersionContent)}
  <Vorschau id={draft} betreff={c.subject} text={c.text} html={c.html ?? ''} fussnote="" bare />
{/snippet}

<VersionHistory
  versionName="Fassung ohne Gestaltung"
  bind:open
  versions={list}
  {failed}
  reload={() => void load()}
  {content}
  {current}
  {frame}
  intro="Der Entwurf speichert sich selbst. Mit „Fassung festhalten“ (⌘S oder Strg+S) halten Sie den jetzigen Stand fest. Sonst entsteht höchstens alle zwei Minuten eine Fassung und immer, bevor jemand anderes ändert. Es bleiben die letzten 30."
  empty="Noch keine frühere Fassung. Sobald der Entwurf geändert und gespeichert ist, steht der Stand davor hier."
  canRestore={editable}
  restoreNote="Der jetzige Stand bleibt als frühere Fassung erhalten."
  {restore}
/>
