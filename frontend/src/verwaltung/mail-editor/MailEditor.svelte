<script lang="ts" module>
  /** Width the editor opens in. A phone starts at phone width: the computer width would cut the mail off on the right. */
  export const startWidth = (): 'phone' | 'desktop' => (window.matchMedia('(max-width: 639px)').matches ? 'phone' : 'desktop');

  export type EditorSave = {
    label: string;
    /** The press was just carried out: the button stands out and says so. */
    answered?: boolean;
    status: string;
    /** Nothing to save (or not possible now). */
    disabled: boolean;
    /** Everything is stored. */
    done: boolean;
    /** Saved already: pressing keeps this state as an earlier version. */
    keeps?: boolean;
    /** Saving failed or somebody else changed it: the page explains. */
    problem: boolean;
    onsave: () => void;
  };
</script>

<script lang="ts">
  import { onMount, setContext, tick, untrack, type Snippet } from 'svelte';
  import { ArrowDown, ArrowLeft, ArrowUp, BookmarkPlus, Check, Copy, History, Lock, Maximize2, Minimize2, Monitor, Plus, Redo2, Save, Smartphone, Sparkles, Trash2, Undo2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from '../api.svelte';
  import Meldung from '../Meldung.svelte';
  import AiAssist, { type AiStatus, type Applied, type Source } from './AiAssist.svelte';
  import BlockSettings from './BlockSettings.svelte';
  import ConvertBlocks from './ConvertBlocks.svelte';
  import TextEdit from './TextEdit.svelte';
  import { markedMailPart } from './mail-part';
  import ReaderFrame from './ReaderFrame.svelte';
  import type { CanvasFrame } from '../signupMails';
  import type { ReportTyped, Typed } from './typed';
  import { blockKinds, blockName, footerMarks, footerStart, frameKinds, hasUnsubscribe, isFooterLine, isWhole, newBlock, starter, withFooter, type Block, type BlockType, type DraftFooter, type Kind, type Part } from './blocks';

  // `compact` is the draft view (card BB05585F): the mail first. The toolbar keeps undo and redo, the other views and
  // tools are offered by the page's menu (`menuItems`), the blocks open at "+ Baustein" and the settings of a block
  // where the page wants them (`settingsTarget`, otherwise a sheet at the bottom).

  // One mail editor for every mail and page of the program (drafts, signup mails, system mails, pages): three ways to
  // work on the same content, "Gestalten" (blocks), "Text ändern" (typing in the mail: for blocks here, for pasted
  // HTML given by the page as `textEdit`) and "HTML". The server builds the HTML of blocks (`/mail-blocks/render`, same function as saving),
  // so the canvas shows the blocks as they go out. `blocks` is null for pasted HTML.
  let {
    blocks = $bindable(),
    html = $bindable(),
    text = $bindable(),
    textManual = $bindable(),
    width = $bindable(startWidth()),
    editable = true,
    allowHtml = true,
    target = 'mail',
    mailKey,
    textMail,
    partDefaults: givenDefaults = {},
    preview,
    textEdit,
    head,
    headChange = null,
    footerNote = 'Die Fußzeile mit dem Abmeldelink kommt beim Versand automatisch dazu.',
    frame = null,
    frameLook = null,
    htmlError = null,
    emptyNote = null,
    marks: givenMarks = [],
    footerOf,
    extraKinds = [],
    save = null,
    onhistory,
    full = $bindable(false),
    incomplete = $bindable(false),
    unstored = $bindable(null),
    compact = false,
    intro = null,
    startPrimary = false,
    emptyExtra,
    settingsTarget = null,
    blockOpen = $bindable(false),
    toolbarSave = true,
  }: {
    compact?: boolean;
    /** Asked on the empty canvas of the compact editor. */
    intro?: string | null;
    /** "Überschrift und Text" is the next step of the page. */
    startPrimary?: boolean;
    /** More ways to begin, beside the own ones of the empty canvas. */
    emptyExtra?: Snippet;
    /** Where the settings of a block stand instead of the column of the page. */
    settingsTarget?: HTMLElement | null;
    /** A block is chosen and its settings are shown. */
    blockOpen?: boolean;
    /** False where the page saves by itself and offers "keep this version" in its menu. */
    toolbarSave?: boolean;
    blocks: Block[] | null;
    html: string;
    text: string;
    textManual: boolean;
    /** Phone or desktop: for the canvas and, bound by the page, for its own preview (one switch for both). */
    width?: 'phone' | 'desktop';
    editable?: boolean;
    /** False for pages readers see in the browser: free HTML could run scripts on the newsletter's address. */
    allowHtml?: boolean;
    /** What is built: a mail, or a page readers see in the browser (wording; pages always load images by link). */
    target?: 'mail' | 'page';
    /** The mail to readers being edited: its canvas shows the lines from the settings. */
    mailKey?: string;
    /** Key of the reader mail or page, for "Text ändern" (pages have no `mailKey`). */
    textMail?: string;
    /** What those lines say, to start from when one is changed. */
    partDefaults?: Partial<Record<Part, string>>;
    /** The mail as it goes out, with sender and footer (the page's preview). */
    preview: Snippet<[boolean]>;
    /** "Text ändern" for pasted HTML: edit texts right in the mail; gets the chosen width. */
    textEdit?: Snippet<['phone' | 'desktop']>;
    /** Shown on the canvas above the blocks, e.g. a page's title where readers see it. */
    head?: Snippet;
    /** What was typed into `head` but not saved yet, for the list of changes under "Text ändern". */
    headChange?: { label: string; from: string; to: string; revert: () => void } | null;
    footerNote?: string;
    /** Logo and footer of a mail or page to readers, shown around the blocks on the canvas instead of `footerNote`. */
    frame?: CanvasFrame | null;
    /** Font and sender of a page whose logo and footer are blocks. */
    frameLook?: CanvasFrame | null;
    htmlError?: string | null;
    /** True while a block is incomplete: the mail program's text then still shows the last complete state. */
    incomplete?: boolean;
    /** Something typed under "Text ändern" is not in the mail yet: on its way ('typing') or refused ('failed'). */
    unstored?: Typed['state'] | null;
    /** Said on the empty canvas, e.g. that the mail is text only so far. */
    /** Placeholders the canvas shows by name. */
    marks?: { code: string; label: string }[];
    /** A newsletter: its footer lines are blocks below the mail. The draft's number, or null for a new one. */
    footerOf?: number | null;
    /** Blocks only this mail or page has. */
    extraKinds?: Kind[];
    emptyNote?: string | null;
    /** The save button of this editor; Ctrl/Cmd+S does the same. */
    save?: EditorSave | null;
    /** Opens the version history. */
    onhistory?: () => void;
    /** Fullscreen; a page that rebuilds the editor after saving binds it to keep it. */
    full?: boolean;
  } = $props();

  // Fullscreen: only the editor, over the whole window. Everything else is inert, so the keyboard stays inside.
  let root: HTMLElement;
  $effect(() => {
    if (!full) return;
    const inerted: HTMLElement[] = [];
    for (let el: HTMLElement | null = root; el && el !== document.body; el = el.parentElement)
      for (const other of el.parentElement?.children ?? [])
        if (other !== el && other instanceof HTMLElement && !other.inert) {
          other.inert = true;
          inerted.push(other);
        }
    return () => {
      for (const el of inerted) el.inert = false;
    };
  });
  // A failed save or a change by somebody else is explained outside the editor.
  $effect(() => {
    if (save?.problem) untrack(() => (full = false));
  });

  // The footer of a newsletter (card 7B2A7130): what its lines say now, to start from when one is changed.
  const newsletter = $derived(footerOf !== undefined);
  let usual = $state<DraftFooter | null>(null);
  $effect(() => {
    if (footerOf === undefined || !editable) return;
    void anfrage<DraftFooter>('GET', footerOf === null ? 'mail-blocks/footer' : `mail-blocks/footer?campaign=${footerOf}`).then((r) => {
      if (r.status === 200) usual = r.daten;
    });
  });
  const partDefaults = $derived<Partial<Record<Part, string>>>(newsletter ? (usual?.lines ?? {}) : givenDefaults);
  const marks = $derived(newsletter ? footerMarks : givenMarks);
  /** The first of the lines below the mail; for everything else the end of the blocks. */
  const contentEnd = $derived(!blocks ? 0 : newsletter ? footerStart(blocks) : blocks.length);
  const footerLines = $derived(newsletter && !!blocks?.some(isFooterLine));
  const ownFooter = $derived(newsletter && (blocks ? footerLines || hasUnsubscribe(blocks) : footerMarks.some((m) => html.includes(m.code))));
  const linkMissing = $derived(ownFooter && (blocks ? !hasUnsubscribe(blocks) : !html.includes(footerMarks[0].code) && !html.includes(footerMarks[1].code)));
  const legalGone = $derived(ownFooter && !linkMissing && !!usual?.lines.legal && !!blocks && !blocks.some((b) => b.type === 'small' && b.part === 'legal'));
  /** Own HTML gets the usual footer written out, so that every word of it can be changed there. */
  async function writeOutFooter() {
    if (!usual || blocks || !(await keepTyped())) return;
    remember('');
    const end = html.toLowerCase().lastIndexOf('</body>');
    html = end < 0 ? html + usual.html : html.slice(0, end) + usual.html + html.slice(end);
    text = `${text.trimEnd()}\n\n${usual.text}`.trimStart();
    textRevision++;
  }
  let textRevision = $state(0);

  type Mode = 'design' | 'text' | 'html' | 'preview';
  // A mail with blocks opens in "Gestalten", pasted HTML in "Text ändern" (or HTML), an empty mail in "Gestalten".
  let mode = $state<Mode>(untrack(() => (blocks ? 'design' : html.trim() ? (textEdit ? 'text' : 'html') : 'design')));
  let selected = $state<number | null>(null);
  let settingsBox = $state<HTMLElement | null>(null);
  /** Height of the toolbar that stays on top: on a computer the column of tools sticks below it. */
  let barHeight = $state(0);
  let stage = $state<HTMLElement | null>(null);
  /** The settings stand first in the tools; on a computer that column scrolls on its own and goes back to its top. */
  function showSettings() {
    settingsBox?.parentElement?.scrollTo({ top: 0 });
    settingsBox?.scrollIntoView({ block: 'nearest' });
  }
  /** On a phone the settings are a sheet over the lower edge, so the chosen part stays in view above it. */
  let phone = $state(false);
  onMount(() => {
    const mq = window.matchMedia('(max-width: 639px)');
    phone = mq.matches;
    const on = (e: MediaQueryListEvent) => (phone = e.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });
  const blockElement = (i: number) => stage?.querySelectorAll('.mail-block')[i];
  /** Chooses a block and brings its settings into view: beside the mail on a computer, under it on a phone. */
  async function pick(i: number) {
    selected = i;
    await tick();
    if (phone) blockElement(i)?.scrollIntoView({ block: 'start' });
    else showSettings();
  }
  let keys = $state<number[]>([]);
  let nextKey = 0;
  const key = () => ++nextKey;
  $effect.pre(() => {
    const n = blocks?.length ?? 0;
    if (keys.length !== n) keys = Array.from({ length: n }, (_, i) => keys[i] ?? key());
    // Blocks replaced from outside (an earlier version came back): a chosen block that is gone is no longer chosen.
    if (selected !== null && selected >= n) selected = null;
  });

  // The blocks give way to pasted HTML again ("Rückgängig", an earlier version): "Gestalten" would show an empty mail,
  // so the old mail opens the way a pasted mail does.
  let hadBlocks = untrack(() => !!blocks);
  $effect.pre(() => {
    const has = !!blocks;
    if (hadBlocks && !has && html.trim() && untrack(() => mode) === 'design') mode = textEdit ? 'text' : 'html';
    // And back again ("Wiederholen"): the blocks show where they were made.
    if (!hadBlocks && has && untrack(() => mode) === 'text') mode = 'design';
    hadBlocks = has;
  });

  let typed: Typed | null = null;
  setContext<ReportTyped>('mail-typed', (next) => {
    typed = next;
    unstored = next?.state ?? null;
  });
  /** Stores what was typed under "Text ändern" before the tab is left; false when it was refused. */
  export async function storeTyped(): Promise<boolean> {
    return !typed || typed.flush();
  }
  /** Before "Text ändern" gives way (another tab, undo): stores what was typed, or asks before it is dropped. */
  async function keepTyped(): Promise<boolean> {
    if (!typed || (await typed.flush())) return true;
    return confirm('Unter „Text ändern“ ist etwas noch nicht gespeichert. Diese Eingaben gehen verloren. Trotzdem fortfahren?');
  }
  async function switchTo(next: Mode) {
    if (next !== mode && (await keepTyped())) mode = next;
  }

  // Nothing is saved (and the button says so) while something typed was refused.
  const shownSave = $derived<EditorSave | null>(
    save && unstored === 'failed' ? { ...save, label: 'Nicht gespeichert', status: 'Nicht gespeichert', disabled: true, done: false, keeps: false, answered: false, problem: false } : save,
  );

  // Undo and redo over blocks and HTML. Typing in one field merges into one step.
  type Snap = { blocks: Block[] | null; html: string };
  let undoStack = $state<Snap[]>([]);
  let redoStack = $state<Snap[]>([]);
  let lastPush = { at: 0, tag: '' };
  const snap = (): Snap => ({ blocks: blocks ? structuredClone($state.snapshot(blocks)) as Block[] : null, html });
  function remember(tag: string) {
    const now = Date.now();
    if (tag && tag === lastPush.tag && now - lastPush.at < 1500) {
      lastPush.at = now;
      return;
    }
    undoStack = [...undoStack.slice(-99), snap()];
    redoStack = [];
    lastPush = { at: now, tag };
  }
  function restore(s: Snap) {
    blocks = s.blocks;
    html = s.html;
    keys = (s.blocks ?? []).map(() => key());
    if (selected !== null && selected >= (s.blocks?.length ?? 0)) selected = null;
  }
  async function undo() {
    if (!(await keepTyped())) return;
    const s = undoStack.at(-1);
    if (!s) return;
    redoStack = [...redoStack, snap()];
    undoStack = undoStack.slice(0, -1);
    lastPush = { at: 0, tag: '' };
    restore(s);
  }
  async function redo() {
    if (!(await keepTyped())) return;
    const s = redoStack.at(-1);
    if (!s) return;
    undoStack = [...undoStack, snap()];
    redoStack = redoStack.slice(0, -1);
    lastPush = { at: 0, tag: '' };
    restore(s);
  }
  function onkeydown(e: KeyboardEvent) {
    // A dialog over the editor has its own Escape.
    if (e.key === 'Escape' && full && !document.querySelector('[role="dialog"]')) return void (full = false);
    if (shownSave && (e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
      e.preventDefault(); // the browser would save the page
      if (!shownSave.disabled) shownSave.onsave();
      return;
    }
    if (!editable || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'z') return;
    const t = e.target as HTMLElement;
    if (t.closest('input, textarea, [contenteditable="true"]')) return; // the field's own undo
    e.preventDefault();
    if (e.shiftKey) redo();
    else undo();
  }

  // Block operations.
  function setBlocks(next: Block[], nextKeys: number[], tag = '') {
    remember(tag);
    // The first blocks of a mail without text: the text version follows the mail.
    if (!blocks && !text.trim()) textManual = false;
    if (newsletter) next = withFooter(next, blocks ?? null);
    blocks = next;
    keys = next.map((_, i) => nextKeys[i] ?? key());
  }
  function insert(type: BlockType, at: number, part?: Part) {
    const list = blocks ?? [];
    if (hasPage) at = Math.max(at, 1);
    setBlocks([...list.slice(0, at), newBlock(type, part), ...list.slice(at)], [...keys.slice(0, at), key(), ...keys.slice(at)]);
    selected = at;
    adding = null;
    // The new block comes into view in the mail; its settings stand at the top of the tools.
    void tick().then(() => {
      blockElement(at)?.scrollIntoView({ block: phone ? 'start' : 'center' });
      if (!phone) showSettings();
    });
  }
  function add(type: BlockType, part?: Part) {
    insert(type, selected === null || (selected >= contentEnd && !part) ? contentEnd : selected + 1, part);
  }
  function startWith() {
    const list = newsletter ? withFooter(starter(), blocks) : starter();
    setBlocks(list, list.map(() => key()));
    selected = 0;
  }
  function move(from: number, to: number) {
    if (!blocks || to < (hasPage ? 1 : 0) || to >= blocks.length || from === to) return;
    const list = [...blocks];
    const k = [...keys];
    const [b] = list.splice(from, 1);
    const [kk] = k.splice(from, 1);
    list.splice(to, 0, b);
    k.splice(to, 0, kk);
    setBlocks(list, k);
    selected = to;
  }
  function copy(i: number) {
    if (!blocks) return;
    setBlocks([...blocks.slice(0, i + 1), structuredClone($state.snapshot(blocks[i])) as Block, ...blocks.slice(i + 1)], [...keys.slice(0, i + 1), key(), ...keys.slice(i + 1)]);
    selected = i + 1;
  }
  function remove(i: number) {
    if (!blocks) return;
    setBlocks(blocks.filter((_, j) => j !== i), keys.filter((_, j) => j !== i));
    selected = blocks.length ? Math.min(i, blocks.length - 1) : null;
  }
  function change(i: number, b: Block) {
    if (!blocks) return;
    const list = [...blocks];
    // A box shared with the neighbours changes (or goes) for all of them.
    const [before, after] = [list[i].look?.frames ?? [], b.look?.frames ?? []];
    const same = (f: unknown, g: unknown) => JSON.stringify(f) === JSON.stringify(g);
    for (let depth = 0; depth < before.length; depth++) {
      if (same(before[depth], after[depth])) continue;
      for (const step of [-1, 1]) {
        for (let j = i + step; list[j]?.look?.frames?.[depth]; j += step) {
          const frames = list[j].look!.frames!;
          if (!same({ ...frames[depth], split: false }, { ...before[depth], split: false })) break;
          const next = after[depth] ? frames.map((f, d) => (d === depth ? { ...after[depth], split: f.split } : f)) : frames.filter((_, d) => d !== depth);
          list[j] = { ...list[j], look: { ...list[j].look, frames: next } };
        }
      }
    }
    list[i] = b;
    remember(`edit-${keys[i]}`);
    blocks = list;
  }

  // Drag and drop: from the palette (new block) or within the mail (move).
  let dropAt = $state<number | null>(null);
  function dragNew(e: DragEvent, type: BlockType, part?: Part) {
    e.dataTransfer?.setData('application/x-mail-block', part ? `${type}:${part}` : type);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copy';
  }
  function dragMove(e: DragEvent, i: number) {
    e.dataTransfer?.setData('application/x-mail-block-move', String(i));
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }
  function over(e: DragEvent, at: number) {
    const types = e.dataTransfer?.types ?? [];
    if (!types.includes('application/x-mail-block') && !types.includes('application/x-mail-block-move')) return;
    e.preventDefault();
    dropAt = at;
  }
  function drop(e: DragEvent, at: number) {
    e.preventDefault();
    dropAt = null;
    const [type, part] = (e.dataTransfer?.getData('application/x-mail-block') ?? '').split(':') as [BlockType | '', Part?];
    if (type) return insert(type, at, part);
    const from = Number(e.dataTransfer?.getData('application/x-mail-block-move'));
    if (Number.isInteger(from)) move(from, at > from ? at - 1 : at);
  }

  // The server's HTML for the blocks: whole mail (for saving and the preview) and one piece per block (canvas).
  let parts = $state<string[]>([]);
  /** The look of the whole mail, for the canvas. */
  type CanvasPage = { background: string; card: string; width: number };
  let canvasPage = $state<CanvasPage | null>(null);
  // The boxes around a row of columns, by the number of its first block.
  let rowBoxes = $state<string[][]>([]);
  const styled = (node: HTMLElement, css: string) => {
    const before = node.style.cssText;
    const put = (c: string) => (node.style.cssText = `${before};${c}`);
    put(css);
    return { update: put };
  };
  const hasPage = $derived(blocks?.[0]?.type === 'page');
  // A mail made of blocks only is inset like the finished one: up to a card of 456 px (a 480 px window) 24 px.
  const readerMail = $derived(!newsletter && !!blocks && isWhole(blocks));
  /** A logo at the very top starts at the upper edge of the card, however it is aligned. */
  const flushLogo = $derived.by(() => {
    const at = hasPage ? 1 : 0;
    const first = blocks?.[at];
    // Without a picture there is only the editor's note, which keeps its inset.
    return readerMail && first?.type === 'logo' && !!parts[at]?.includes('<img');
  });
  let cardWidth = $state(0);
  const kinds = $derived(newsletter ? [...blockKinds, ...frameKinds(blocks ?? []).filter((k) => k.type === 'small' && (!k.part || !!blocks))] : blocks && isWhole(blocks) ? [...blockKinds, ...frameKinds(blocks, target === 'page').filter((k) => !k.part || partDefaults[k.part] !== ''), ...extraKinds.filter((k) => !blocks!.some((b) => b.type === k.type))] : blockKinds);
  /** A page of blocks only: its title stands below a logo at the top. */
  const pageLogoAt = $derived(target === 'page' && readerMail && blocks?.[hasPage ? 1 : 0]?.type === 'logo' ? (hasPage ? 1 : 0) : -1);
  /** The logo and footer of such a page around „Text ändern“, as they stand on the canvas. */
  const ownFrame = $derived.by<CanvasFrame | null>(() => {
    if (target !== 'page' || !readerMail || !blocks || !frameLook) return null;
    const image = pageLogoAt < 0 ? null : new DOMParser().parseFromString(parts[pageLogoAt] ?? '', 'text/html').querySelector('img');
    const width = Number(image?.dataset.width ?? image?.getAttribute('width') ?? 0);
    const from = footerStart(blocks);
    return {
      ...frameLook,
      logo: image ? { src: image.getAttribute('src') ?? '', alt: image.alt, width, height: Math.round(width / ((frameLook.logo?.width ?? 1) / (frameLook.logo?.height ?? 1))) } : null,
      sender: pageLogoAt < 0 ? '' : frameLook.sender,
      footer: parts.slice(from).join(''),
    };
  });
  /** The mail as it stands on the canvas: rows of columns, each column a list of block numbers. */
  const layout = $derived.by(() => {
    const rows: number[][][] = [];
    let last: Block | null = null;
    (blocks ?? []).forEach((b, i) => {
      if (b.type === 'page') return;
      const column = b.look?.column;
      const goesOn = column && last?.look?.column && column >= last.look.column && !b.look?.split;
      if (!goesOn) rows.push([[i]]);
      else if (column === last!.look!.column) rows.at(-1)!.at(-1)!.push(i);
      else rows.at(-1)!.push([i]);
      last = b;
    });
    return rows;
  });
  /** Whether a block stands in the same box as the one above: no gap between them then. */
  function joined(i: number) {
    const [a, b] = [blocks?.[i - 1]?.look, blocks?.[i]?.look];
    const box = (f: object) => JSON.stringify({ ...f, split: false });
    return !!a?.frames?.length && !!b?.frames?.length && !b.frames[0].split && box(a.frames[0]) === box(b.frames[0]) && a.column === b.column;
  }
  function editPageLook() {
    if (!hasPage) setBlocks([newBlock('page'), ...(blocks ?? [])], [key(), ...keys]);
    void pick(0);
  }
  let blockError = $state<{ index: number | null; text: string } | null>(null);
  $effect(() => {
    incomplete = blockError !== null;
  });
  let renderFailed = $state<string | null>(null);
  let counter = 0;
  const blocksJson = $derived(blocks ? JSON.stringify(blocks) : null);
  // A changed image description changes the mail without changing the blocks.
  let refreshed = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void refreshed;
    const json = blocksJson;
    clearTimeout(timer);
    if (json === null) return;
    // Not a reason to run: `render` fills `parts`, and every answer would ask for the next one.
    timer = setTimeout(() => void render(json), untrack(() => parts.length) ? 250 : 0);
    return () => clearTimeout(timer);
  });
  async function render(json: string) {
    const mine = ++counter;
    const r = await anfrage<{ html: string | null; text: string | null; parts: string[]; page: CanvasPage | null; rows: string[][]; error: { index: number | null; text: string } | null }>('POST', 'mail-blocks/render', { blocks: JSON.parse(json), mail: textMail, ...(newsletter ? { draft: true, campaign: footerOf ?? undefined } : {}) });
    if (mine !== counter) return;
    if (r.status !== 200) {
      renderFailed = r.fehler ?? 'Die Mail lässt sich gerade nicht aufbauen.';
      return;
    }
    renderFailed = null;
    parts = r.daten.parts;
    canvasPage = r.daten.page;
    rowBoxes = r.daten.rows;
    blockError = r.daten.error;
    if (r.daten.html !== null && blocks) {
      html = r.daten.html;
      if (!textManual && r.daten.text !== null) text = r.daten.text;
    }
  }


  // KI-Hilfe: only for mails (pages for readers have no free HTML), only for people who may edit drafts. Without a
  // key on the server the button stays visible but locked and says where to set it up.
  let ai = $state<AiStatus | null>(null);
  let aiOpen = $state(false);
  let aiSource = $state<Source | null>(null);
  onMount(async () => {
    if (!editable || !allowHtml || target !== 'mail') return;
    const r = await anfrage<AiStatus>('GET', 'ai-assist/status');
    if (r.status === 200) ai = r.daten;
  });
  /** Takes what the person has chosen as the piece to rework: a text block, or the marked part of the HTML. */
  function openAi() {
    aiSource = null;
    if (mode === 'design' && blocks && selected !== null) {
      const b = blocks[selected];
      if (b && (b.type === 'heading' || b.type === 'text' || b.type === 'note') && b.text.trim()) {
        aiSource = { kind: 'block', index: selected, type: b.type, text: b.text };
      }
    } else if (mode === 'html' && !blocks) {
      const area = document.getElementById('mail-html') as HTMLTextAreaElement | null;
      if (area && area.selectionEnd > area.selectionStart) {
        aiSource = { kind: 'html', start: area.selectionStart, end: area.selectionEnd, text: area.value.slice(area.selectionStart, area.selectionEnd) };
      }
    }
    aiOpen = true;
  }
  /** The proposal was accepted: one undo step brings the old state back. */
  function applyAi({ action, proposal, source }: Applied) {
    if (proposal.kind === 'blocks' && proposal.blocks) {
      const next = newsletter ? withFooter(proposal.blocks, blocks) : proposal.blocks;
      setBlocks(next, next.map(() => key()));
      selected = null;
      mode = 'design';
    } else if (proposal.kind === 'text' && source?.kind === 'block' && typeof proposal.text === 'string' && blocks) {
      const b = blocks[source.index];
      if (b && 'text' in b) change(source.index, { ...b, text: proposal.text } as Block);
    } else if (proposal.kind === 'html' && typeof proposal.html === 'string') {
      remember('');
      html = action === 'rewrite' && source?.kind === 'html' ? html.slice(0, source.start) + proposal.html + html.slice(source.end) : proposal.html;
    }
  }

  // HTML: a mail with blocks is shown as code; changing it turns the mail into pasted HTML after asking.
  let askConvert = $state(false);
  function toHtml() {
    remember('');
    blocks = null;
    keys = [];
    selected = null;
    askConvert = false;
    textManual = true;
  }
  function onHtmlInput(v: string) {
    remember('html');
    html = v;
  }

  // Pasted HTML into blocks: the comparison decides, "Übernehmen" puts the blocks in (one step for "Rückgängig").
  let converting = $state(false);
  const convertible = $derived(editable && !blocks && !!html.trim());
  function takeConverted(list: Block[]) {
    setBlocks(list, list.map(() => key()));
    selected = null;
    mode = 'design';
  }

  // "+ Baustein" between two blocks opens the list of kinds at that place.
  let adding = $state<number | null>(null);
  const typeable = $derived(!!textEdit || !!blocks?.length);
  const modes = $derived<{ id: Mode; label: string }[]>([
    ...(editable ? [{ id: 'design' as Mode, label: 'Gestalten' }] : []),
    ...(editable && typeable ? [{ id: 'text' as Mode, label: 'Text ändern' }] : []),
    ...(editable && allowHtml ? [{ id: 'html' as Mode, label: 'HTML' }] : []),
    { id: 'preview', label: 'Vorschau' },
  ]);
  $effect(() => {
    if (!modes.some((m) => m.id === mode)) mode = modes[0].id;
  });
  // A refused HTML shows its field with the message, wherever the person was.
  $effect(() => {
    if (htmlError && modes.some((m) => m.id === 'html')) mode = 'html';
  });
  const tab = 'inline-flex h-8 cursor-pointer items-center whitespace-nowrap rounded-md border-0 bg-transparent px-3 text-sm font-medium aria-pressed:bg-background aria-pressed:shadow-sm max-sm:flex-auto max-sm:justify-center max-sm:px-1.5 max-sm:text-[13px]';
  const iconButton = 'inline-flex size-8 cursor-pointer items-center justify-center rounded-md border bg-background hover:bg-muted disabled:cursor-default disabled:opacity-40 aria-pressed:border-foreground aria-pressed:bg-muted';
  // Compact gives way to the full tools in fullscreen: the page's menu cannot be reached there.
  const small = $derived(compact && !full);
  const sheet = $derived((small || phone) && mode === 'design' && editable && selected !== null && !!blocks?.[selected]);
  // Where this mail is worked on; every other view offers the way back.
  const home = $derived<Mode>(!editable ? 'preview' : blocks || !html.trim() ? 'design' : textEdit ? 'text' : 'html');
  $effect(() => {
    blockOpen = small && mode === 'design' && editable && selected !== null && !!blocks?.[selected];
  });
  // Fertige Mail as the only content: the HTML field, then its text view once there is something.
  function pasteMail() {
    mode = 'html';
  }
  /** Stays in the place the page gives, or in the editor (then it is a sheet). Moved, never built anew: what is open
   *  inside (the choice of an image) stays when the window crosses the width where the place changes. */
  function portal(node: HTMLElement, target: HTMLElement | null) {
    const home = document.createComment('block settings');
    node.before(home);
    const place = (to: HTMLElement | null) => (to ? to.appendChild(node) : home.after(node));
    place(target);
    return { update: place, destroy: () => (node.remove(), home.remove()) };
  }
  /** A view chosen in the menu of the page: on a phone the editor may stand below "Versand", out of sight. */
  async function show(change: () => unknown) {
    await change();
    await tick();
    if (!root || root.getBoundingClientRect().top < innerHeight / 2) return;
    // The preview is still loading and short: without the height the page could not scroll far enough.
    root.style.minHeight = '100dvh';
    root.scrollIntoView({ block: 'start' });
    setTimeout(() => root && (root.style.minHeight = ''), 2000);
  }
  export function menuItems(): { label: string; hint?: string; run: () => void; testid?: string; locked?: boolean }[] {
    const offered = new Set(modes.map((m) => m.id));
    return [
      ...(offered.has('preview') ? [{ label: 'Vorschau', run: () => void show(() => switchTo('preview')) }] : []),
      ...(offered.has('text') ? [{ label: 'Text ändern', run: () => void show(() => switchTo('text')) }] : []),
      ...(offered.has('html') ? [{ label: 'HTML', run: () => void show(() => switchTo('html')) }] : []),
      ...(convertible ? [{ label: 'In Bausteine umwandeln …', run: () => void (converting = true) }] : []),
      ...(mode === 'design' && editable && target === 'mail' && !frame && blocks?.length ? [{ label: 'Aussehen der ganzen Mail', run: editPageLook, testid: 'page-look' }] : []),
      { label: width === 'phone' ? 'Ansicht am Rechner' : 'Ansicht am Handy', run: () => void show(() => (width = width === 'phone' ? 'desktop' : 'phone')) },
      { label: 'Vollbild', run: () => (full = true) },
      ...(ai && editable ? [{ label: 'KI-Hilfe', hint: ai.available ? undefined : 'In den Einstellungen einrichten', locked: !ai.available, run: openAi, testid: 'ai-open' }] : []),
    ];
  }
  // Buttons on the white of the mail, also in the dark look.
  const paperButton = 'border-[#d4d4d8] bg-white text-[#1f2937] hover:bg-[#f4f4f5] hover:text-[#1f2937]';
  const belowCard = $derived(newsletter && !frame);
  const footerChosen = $derived(selected !== null && !!blocks?.[selected] && selected >= contentEnd);
  const canvasWidth = $derived(width === 'phone' ? 'max-w-[375px]' : 'max-w-[640px]');
</script>

<svelte:window {onkeydown} />

<div bind:this={root} class:compact={small} class="mail-editor flex min-w-0 flex-col gap-3 {full ? 'editor-fullscreen' : ''}" data-testid="mail-editor" style:--mail-bar="{barHeight}px">
  <div bind:clientHeight={barHeight} class="mail-toolbar flex flex-wrap items-center gap-2" role="toolbar" aria-label="Mail bearbeiten">
    {#if !small}
      <div class="flex max-w-full flex-wrap gap-1 rounded-lg bg-muted p-1" role="group" aria-label="Art">
        {#each modes as m (m.id)}
          <button type="button" class="{tab} {m.id === 'preview' ? (editable && !compact ? 'xl:hidden' : '') : ''}" aria-pressed={mode === m.id} onclick={() => void switchTo(m.id)}>{m.label}</button>
        {/each}
      </div>
    {:else if mode !== home}
      <Button type="button" variant="outline" class="max-lg:h-11" onclick={() => void switchTo(home)}><ArrowLeft size={16} aria-hidden="true" />Zurück zur Mail</Button>
    {/if}
    {#if editable}
      <div class="flex gap-1" role="group" aria-label="Rückgängig">
        <button type="button" class={iconButton} aria-label="Rückgängig" title="Rückgängig (⌘Z)" disabled={!undoStack.length} onclick={undo}><Undo2 size={16} aria-hidden="true" /></button>
        <button type="button" class={iconButton} aria-label="Wiederholen" title="Wiederholen (⇧⌘Z)" disabled={!redoStack.length} onclick={redo}><Redo2 size={16} aria-hidden="true" /></button>
      </div>
    {/if}
    {#if !small && ai && editable && mode !== 'preview'}
      <button type="button" class="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border bg-background px-3 text-sm font-medium hover:bg-muted {ai.available ? '' : 'text-muted-foreground'}" aria-haspopup="dialog" aria-describedby={ai.available ? undefined : 'ai-locked-hint'} onclick={openAi} data-testid="ai-open" data-locked={ai.available ? undefined : 'true'}>
        {#if ai.available}<Sparkles size={15} aria-hidden="true" />{:else}<Lock size={15} aria-hidden="true" />{/if}
        <span>KI-Hilfe</span>
      </button>
      <!-- Read out with the button; the dialog it opens says the same, so no loose words stand in the bar. -->
      {#if !ai.available}<span id="ai-locked-hint" class="sr-only" data-testid="ai-locked-hint">In den Einstellungen einrichten</span>{/if}
    {/if}
    {#if !small && (mode === 'design' || mode === 'text' || (mode === 'preview' && (!editable || target === 'page')))}
      <!-- On a phone both widths draw the same canvas; the room goes to "KI-Hilfe". -->
      <div class="flex gap-1 {mode === 'design' ? 'max-sm:hidden' : ''}" role="group" aria-label="Breite">
        <button type="button" class={iconButton} aria-pressed={width === 'phone'} aria-label="Handy" title="Handy" onclick={() => (width = 'phone')}><Smartphone size={16} aria-hidden="true" /></button>
        <button type="button" class={iconButton} aria-pressed={width === 'desktop'} aria-label="Rechner" title="Rechner" onclick={() => (width = 'desktop')}><Monitor size={16} aria-hidden="true" /></button>
      </div>
    {/if}
    <div class="ml-auto flex flex-wrap items-center justify-end gap-2">
      {#if shownSave && !small}<span class="text-sm {shownSave.problem ? 'font-medium text-destructive' : 'text-muted-foreground max-2xl:sr-only'}" role="status" data-testid="save-state">{shownSave.status}</span>{/if}
      {#if onhistory && !small}
        <Button type="button" variant="outline" size="sm" title="Frühere Fassungen" onclick={onhistory}><History size={16} aria-hidden="true" /><span class="max-sm:sr-only">Frühere Fassungen</span></Button>
      {/if}
      {#if !small}
        <Button type="button" variant="outline" size="sm" title={full ? 'Vollbild beenden' : 'Vollbild'} onclick={() => (full = !full)}>
          {#if full}<Minimize2 size={16} aria-hidden="true" /><span class="max-sm:sr-only">Vollbild beenden</span>{:else}<Maximize2 size={16} aria-hidden="true" /><span class="max-sm:sr-only">Vollbild</span>{/if}
        </Button>
      {/if}
      {#if shownSave && (toolbarSave || !small)}
        <Button type="button" variant={(shownSave.disabled || shownSave.done) && !shownSave.answered ? 'outline' : 'default'} class="mail-save min-w-32 {(shownSave.disabled || shownSave.done) && !shownSave.answered ? 'mail-save-quiet' : ''} {shownSave.done && !shownSave.answered ? 'disabled:text-foreground disabled:opacity-100' : ''}" disabled={shownSave.disabled} title={shownSave.keeps ? 'Diesen Stand als frühere Fassung festhalten (⌘S oder Strg+S)' : `${shownSave.label} (⌘S oder Strg+S)`} onclick={shownSave.onsave}>
          {#if shownSave.keeps}<BookmarkPlus size={16} aria-hidden="true" />{:else if shownSave.done}<Check size={16} aria-hidden="true" />{:else}<Save size={16} aria-hidden="true" />{/if}{shownSave.label}
        </Button>
      {/if}
    </div>
  </div>

  {#if mode === 'design' && editable}
    <div class="grid min-w-0 gap-4 {small ? '' : 'lg:grid-cols-[15rem_minmax(0,1fr)]'}">
      <!-- The settings of the chosen block come first, so they are in view right after a click; the list of blocks follows.
           On a computer the column stays beside the mail, sticks below the toolbar and scrolls on its own. Below that, with no block chosen, the
           column follows the mail, so that writing comes first. -->
      {#if !small}
      <aside class="mail-tools flex min-w-0 flex-col gap-4 rounded-xl border p-4 {!sheet && blocks && selected !== null && blocks[selected] ? '' : 'max-lg:order-last'} lg:sticky lg:top-(--mail-bar) lg:max-h-[calc(100dvh-12rem-var(--mail-bar))] lg:self-start lg:overflow-y-auto" aria-label="Bausteine">
        {#if sheet}
          <!-- The settings are in the sheet at the bottom. -->
        {:else if blocks && selected !== null && blocks[selected]}
          <div class="scroll-mt-20 border-b pb-4" bind:this={settingsBox}>
            {#key keys[selected]}
              <BlockSettings {target} defaults={partDefaults} block={blocks[selected]} error={blockError && blockError.index === selected ? blockError.text : null} onchange={(b) => selected !== null && change(selected, b)} onrefresh={() => refreshed++} onremove={() => selected !== null && remove(selected)} />
            {/key}
            {#if footerChosen}<div class="mt-3">{@render footerWarning()}</div>{/if}
          </div>
        {:else if blocks?.length}
          <p class="m-0 border-b pb-4 text-sm text-muted-foreground">Einen Baustein in der {target === 'page' ? 'Seite' : 'Mail'} anklicken, um ihn einzustellen.</p>
        {/if}
        {#if target === 'mail' && !frame}
          <Button type="button" variant="outline" size="sm" class="h-auto min-h-9 shrink-0 py-1 whitespace-normal" aria-pressed={hasPage && selected === 0} onclick={editPageLook} data-testid="page-look">Aussehen der ganzen Mail</Button>
        {/if}
        <section class="flex flex-col gap-2" aria-labelledby="palette-title">
          <h3 id="palette-title" class="m-0 text-sm font-semibold">Bausteine</h3>
          <p class="m-0 text-xs text-muted-foreground">In die {target === 'page' ? 'Seite' : 'Mail'} ziehen oder antippen.</p>
          <ul class="m-0 grid list-none grid-cols-2 gap-2 p-0 lg:grid-cols-1" data-testid="block-palette">
            {#each kinds as k (k.label)}
              <li>
                <button type="button" draggable="true" ondragstart={(e) => dragNew(e, k.type, k.part)} onclick={() => add(k.type, k.part)} class="flex w-full cursor-grab flex-col items-start rounded-md border bg-background px-3 py-2 text-left hover:bg-muted" title={k.hint}>
                  <span class="text-sm font-medium">{k.label}</span>
                  <span class="hidden text-xs text-muted-foreground lg:block">{target === 'page' && k.type === 'image' ? 'Bild aus „Medien“' : k.hint}</span>
                </button>
              </li>
            {/each}
          </ul>
        </section>
      </aside>
      {/if}

      <div class="mail-stage min-w-0 rounded-xl border bg-[#f4f4f5] p-3 sm:p-6" data-testid="mail-canvas" bind:this={stage} use:styled={frame ? '' : (canvasPage?.background ?? '')}>
        {#if renderFailed}<div class="mb-3"><Meldung>{renderFailed} Ihre Bausteine sind nicht verloren.</Meldung></div>{/if}
        {#if blockError}<div class="mb-3"><Meldung art="warnung">{blockError.text}</Meldung></div>{/if}
        <!-- With a frame the card is as wide as the finished mail and has no inset of its own: the frame brings them. -->
        <div class:reader-phone={width === 'phone'} class="mail-card mx-auto w-full {canvasWidth} rounded-lg bg-white text-[#1f2937] {frame ? 'overflow-hidden' : readerMail ? `${cardWidth > 456 ? '' : 'reader-narrow'} ${flushLogo ? 'reader-flush' : ''}` : 'px-4 pt-6 pb-2 sm:px-8 sm:pt-8'}" bind:clientWidth={cardWidth} role="list" aria-label={target === 'page' ? 'Seite' : 'Mail'} use:styled={frame ? (width === 'desktop' ? 'max-width:600px' : '') : canvasPage ? `${canvasPage.card};${width === 'desktop' ? `max-width:${canvasPage.width}px` : ''}` : ''}>
          {#if frame}
            <ReaderFrame {frame} page={target === 'page'}>{@render canvasBody()}</ReaderFrame>
          {:else}
            {@render canvasBody()}
            {#if footerNote && !ownFooter && !belowCard}<p class="mail-footer-note m-0 mt-4 border-t border-[#e5e7eb] bg-white px-2 pt-3 pb-2 text-xs text-[#6b7280]" data-testid="footer-note">{footerNote}</p>{/if}
          {/if}
        </div>
        <!-- As it goes out (`mailer::FOOTER_OPEN`): a strip of its own below the mail, with the page colour between. -->
        {#if belowCard}
          <div class="mx-auto mt-8 w-full border-t border-[#cccccc] {width === 'phone' ? 'max-w-[375px]' : 'max-w-[600px]'}" data-testid="footer-strip">
            {@render footerLinesArea('px-3 pt-4 pb-6')}
            {#if footerNote && !ownFooter}<p class="mail-footer-note m-0 bg-white px-3 pt-4 pb-6 text-xs text-[#6b7280]" data-testid="footer-note">{footerNote}</p>{/if}
          </div>
        {/if}
        <!-- Where the footer is, or beside the field it is typed into: never out of sight above a long mail. -->
        {#if !footerChosen}<div class="mt-3">{@render footerWarning()}</div>{/if}
      </div>
    </div>
    {#if sheet && selected !== null && blocks?.[selected]}
        <div class="block-panel {small && settingsTarget ? 'rounded-xl border p-4' : 'block-sheet'}" data-testid="block-panel" bind:this={settingsBox} use:portal={small ? settingsTarget : null}>
          <div class="mb-2 flex flex-wrap items-center gap-2">
            <Button type="button" variant="outline" size="sm" class="pointer-coarse:h-11" onclick={() => (adding = (selected ?? 0) + 1)}><Plus size={14} aria-hidden="true" />Darunter einfügen</Button>
            <Button type="button" variant="outline" size="sm" class="ml-auto pointer-coarse:h-11" onclick={() => (selected = null)}>Fertig</Button>
          </div>
          {#key keys[selected]}
            <BlockSettings {target} defaults={partDefaults} block={blocks[selected]} error={blockError && blockError.index === selected ? blockError.text : null} onchange={(b) => selected !== null && change(selected, b)} onrefresh={() => refreshed++} onremove={() => selected !== null && remove(selected)} />
          {/key}
          {#if footerChosen}<div class="mt-3">{@render footerWarning()}</div>{/if}
        </div>
    {/if}
  {:else if mode === 'text' && typeable}
    {#if convertible && !small}{@render convertHint()}{/if}
    {@render footerOffer()}
    {#if blocks}
      <TextEdit {blocks} {text} mail={textMail} frame={target === 'page' ? (ownFrame ?? frame) : null} own={readerMail} syncText={target !== 'page' && textManual} page={target === 'page'} {head} {headChange} {width} {marks} onblocks={(next, t) => { remember('text-edit'); blocks = next; if (target !== 'page' && textManual) text = t; }} />
    {:else if textEdit}
      {#key textRevision}{@render textEdit(width)}{/key}
    {/if}
  {:else if mode === 'html' && editable}
    {#if convertible && !textEdit && !small}{@render convertHint()}{/if}
    {@render footerOffer()}
    <!-- The code takes the whole width; in fullscreen the preview has room beside it. -->
    <div class="grid min-w-0 gap-4 {full ? 'xl:grid-cols-2 xl:items-start' : ''}">
      <div class="flex min-w-0 flex-col gap-2 rounded-xl border p-4">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <label for="mail-html" class="text-sm font-semibold">HTML der Mail</label>
          <span class="text-xs text-muted-foreground">Für Fachleute. Die Vorschau zeigt jede Änderung sofort.</span>
        </div>
        {#if blocks}
          <Meldung art="warnung">
            Diese Mail ist mit Bausteinen gestaltet. Wer das HTML ändert, macht daraus eingefügtes HTML; Bausteine gibt es dann
            nicht mehr (Rückgängig holt sie zurück).
            <span class="mt-2 flex"><Button type="button" variant="outline" size="sm" onclick={() => (askConvert = true)}>HTML bearbeiten …</Button></span>
          </Meldung>
        {/if}
        <textarea id="mail-html" class="{full ? 'min-h-[calc(100dvh-12rem)]' : 'min-h-[60vh]'} w-full min-w-0 flex-1 rounded-md border bg-background px-3 py-2 font-mono text-xs" spellcheck="false" readonly={!!blocks} value={html} oninput={(e) => onHtmlInput(e.currentTarget.value)} placeholder="<!DOCTYPE html> …" aria-invalid={htmlError ? 'true' : undefined} aria-describedby={htmlError ? 'mail-html-fehler' : undefined}></textarea>
        {#if htmlError}<p id="mail-html-fehler" class="m-0 text-sm text-destructive" role="alert">{htmlError}</p>{/if}
      </div>
      <div class="min-w-0">{@render preview(full)}</div>
    </div>
  {:else}
    <div class="min-w-0">{@render preview(full)}</div>
  {/if}
</div>

{#if ai}
  <AiAssist bind:open={aiOpen} status={ai} blocks={newsletter && blocks ? blocks.slice(0, contentEnd) : blocks} {html} {parts} source={aiSource} onapply={applyAi} onused={(used, limit) => ai && (ai = { ...ai, used_today: used, daily_limit: limit })} />
{/if}

{#snippet canvasBody()}
          {#if head && pageLogoAt < 0}<div role="listitem">{@render head()}</div>{/if}
          {#if !(newsletter ? contentEnd : blocks?.length) && small}
            <div role="listitem" class="flex flex-col items-center gap-3 rounded-lg px-2 py-8 text-center {dropAt === 0 ? 'bg-[#eef4fb]' : ''}" ondragover={(e) => over(e, 0)} ondragleave={() => (dropAt = null)} ondrop={(e) => drop(e, 0)} data-testid="mail-empty">
              {#if emptyNote}<p class="m-0 text-sm text-[#4b5563]">{emptyNote}</p>{/if}
              <p class="m-0 text-base text-[#374151]">{intro ?? 'Noch kein Inhalt. Fügen Sie den ersten Baustein hinzu.'}</p>
              <Button type="button" variant={startPrimary ? 'default' : 'outline'} class="max-lg:h-11 {startPrimary ? '' : paperButton}" onclick={startWith}>Überschrift und Text</Button>
              <div class="flex flex-wrap justify-center gap-2">
                {@render emptyExtra?.()}
                {#if allowHtml}<Button type="button" variant="outline" class="max-lg:h-11 {paperButton}" onclick={pasteMail}>Fertige Mail einfügen</Button>{/if}
              </div>
              {#if allowHtml}<p class="m-0 text-xs text-[#6b7280]">Fertige Mail: aus einem anderen Programm, als HTML.</p>{/if}
              <!-- A new newsletter shows the three beginnings only; the other blocks come with the draft. -->
              {#if adding === 0}
                {@render chooser(0)}
              {:else if !intro}
                <button type="button" class="add-between visible-always" aria-label="Baustein hinzufügen" onclick={() => (adding = 0)}><Plus size={14} aria-hidden="true" /> Baustein</button>
              {/if}
            </div>
          {:else if !blocks?.length || (newsletter && !contentEnd) || (hasPage && contentEnd === 1)}
            <div role="listitem" class="flex flex-col items-center gap-3 rounded-lg border-2 border-dashed px-4 py-10 text-center {dropAt === 0 ? 'border-[#0054a3] bg-[#eef4fb]' : 'border-[#d1d5db]'}" ondragover={(e) => over(e, 0)} ondragleave={() => (dropAt = null)} ondrop={(e) => drop(e, 0)} data-testid="mail-empty">
              {#if emptyNote}<p class="m-0 text-sm text-[#4b5563]">{emptyNote}</p>{/if}
              <p class="m-0 text-base text-[#374151]">{allowHtml ? 'Ziehen Sie einen Baustein hierher oder fügen Sie HTML ein.' : 'Ziehen Sie einen Baustein hierher.'}</p>
              <div class="flex flex-wrap justify-center gap-2">
                <Button type="button" variant="outline" class="border-[#d4d4d8] bg-white text-[#1f2937] hover:bg-[#f4f4f5] hover:text-[#1f2937]" onclick={startWith}>Überschrift und Text</Button>
                {#if allowHtml}<Button type="button" variant="outline" class="border-[#d4d4d8] bg-white text-[#1f2937] hover:bg-[#f4f4f5] hover:text-[#1f2937]" onclick={() => (mode = 'html')}>HTML einfügen</Button>{/if}
              </div>
            </div>
          {:else}
            {#each layout.filter((row) => row[0][0] < contentEnd) as row (keys[row[0][0]])}
              {@render boxed(rowBoxes[row[0][0]] ?? [], row)}
              {#if head && row[0][0] === pageLogoAt}<div role="listitem">{@render head()}</div>{/if}
            {/each}
            <div class="drop-line end {dropAt === contentEnd ? 'active' : ''}" ondragover={(e) => over(e, contentEnd)} ondragleave={() => (dropAt = null)} ondrop={(e) => drop(e, contentEnd)} role="listitem">
              {#if adding === contentEnd}
                {@render chooser(contentEnd)}
              {:else}
                <button type="button" class="add-between" aria-label="Baustein am Ende einfügen" onclick={() => (adding = contentEnd)}><Plus size={14} aria-hidden="true" /> Baustein</button>
              {/if}
            </div>
          {/if}
          {#if !belowCard}{@render footerLinesArea('mt-4 border-t border-[#e5e7eb] px-2 pt-3 pb-2')}{/if}
{/snippet}

{#snippet footerLinesArea(frameClass: string)}
  {#if blocks && contentEnd < blocks.length}
    <div class="mail-footer bg-white text-[#5f6670] {frameClass}" role="presentation" data-testid="footer-lines">
      {#each blocks.slice(contentEnd) as b, n (keys[contentEnd + n])}{@render slot(b, contentEnd + n)}{/each}
    </div>
  {/if}
{/snippet}

{#snippet chooser(at: number)}
  <div class="flex flex-wrap justify-center gap-1 rounded-md border bg-white p-2 text-sm shadow-sm" data-testid="block-palette">
    {#each kinds as k (k.label)}<button type="button" title={k.hint} class="cursor-pointer rounded border bg-white px-2 py-1 text-[#1f2937] hover:bg-[#f3f4f6] pointer-coarse:min-h-11" onclick={() => insert(k.type, at, k.part)}>{k.label}</button>{/each}
    <button type="button" class="cursor-pointer rounded border-0 bg-transparent px-2 py-1 text-[#6b7280] underline pointer-coarse:min-h-11" onclick={() => (adding = null)}>Abbrechen</button>
  </div>
{/snippet}

<!-- The boxes around a whole row of columns, one inside the other, then the columns. -->
{#snippet boxed(boxes: string[], row: number[][])}
  {#if boxes.length}
    <div role="presentation" use:styled={boxes[0]}>{@render boxed(boxes.slice(1), row)}</div>
  {:else if blocks}
    <div class={row.length > 1 ? 'flex items-stretch' : 'contents'} role="presentation">
      {#each row as column (keys[column[0]])}
        <div class={row.length > 1 ? 'min-w-0' : 'contents'} role="presentation" use:styled={row.length > 1 ? `flex:${blocks[column[0]].look?.column_width ?? 100 / row.length} 1 0;padding:0 ${blocks[column[0]].look?.gap ?? 8}px` : ''}>
          {#each column as i (keys[i])}
            {@render slot(blocks[i], i)}
          {/each}
        </div>
      {/each}
    </div>
  {/if}
{/snippet}

{#snippet slot(b: Block, i: number)}
  {#if blocks}
              <div role="listitem" class="mail-slot">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="drop-line {dropAt === i ? 'active' : ''} {joined(i) ? 'joined' : canvasPage || frame ? 'flush' : ''}" ondragover={(e) => over(e, i)} ondragleave={() => (dropAt = null)} ondrop={(e) => drop(e, i)}>
        {#if adding === i && i !== contentEnd}
           {@render chooser(i)}
         {:else if i > (hasPage ? 1 : 0) && i !== contentEnd && !joined(i)}
          <button type="button" class="add-between" aria-label="Baustein hier einfügen" onclick={() => (adding = i)}><Plus size={14} aria-hidden="true" /> Baustein</button>
        {/if}
      </div>
      <div role="button" class="mail-block {selected === i ? 'selected' : ''} {blockError?.index === i ? 'broken' : ''}" draggable="true" ondragstart={(e) => dragMove(e, i)} onclick={(e) => { e.preventDefault(); pick(i); }} onkeydown={(e) => e.key === 'Enter' && pick(i)} tabindex="0" aria-label={i >= contentEnd ? `${blockName(b)}, Fußzeile` : `${blockName(b)}, Baustein ${i + 1} von ${contentEnd}`} aria-current={selected === i ? 'true' : undefined} data-testid={i >= contentEnd ? 'footer-line' : 'mail-block'}>
        {#if parts[i]}
          <div class="contents" use:markedMailPart={{ html: parts[i], marks }}></div>
        {:else}
          <p class="m-0 rounded border border-dashed border-[#d1d5db] px-3 py-4 text-center text-sm text-[#6b7280]">{b.type === 'image' && !b.media ? 'Bild: bei den Einstellungen „Bild wählen“' : `${blockName(b)}: noch unvollständig`}</p>
        {/if}
        {#if selected === i}
          <div class="block-bar" role="toolbar" aria-label="{blockName(b)} bearbeiten">
            <span class="px-1 text-xs font-medium">{blockName(b)}</span>
            <button type="button" aria-label="Nach oben" title="Nach oben" disabled={i === (hasPage ? 1 : 0)} onclick={(e) => { e.stopPropagation(); move(i, i - 1); }}><ArrowUp size={14} aria-hidden="true" /></button>
            <button type="button" aria-label="Nach unten" title="Nach unten" disabled={i === blocks.length - 1} onclick={(e) => { e.stopPropagation(); move(i, i + 1); }}><ArrowDown size={14} aria-hidden="true" /></button>
            {#if b.type !== 'form' && b.type !== 'controls'}
              <button type="button" aria-label="Kopieren" title="Kopieren" onclick={(e) => { e.stopPropagation(); copy(i); }}><Copy size={14} aria-hidden="true" /></button>
              <button type="button" aria-label="Löschen" title="Löschen" onclick={(e) => { e.stopPropagation(); remove(i); }}><Trash2 size={14} aria-hidden="true" /></button>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {/if}
{/snippet}

{#snippet footerWarning()}
  {#if linkMissing}
    <div class="mb-3" data-testid="footer-link-missing"><Meldung art="warnung">Der Abmeldelink steht nicht mehr in dieser Mail. Damit sich alle austragen können, kommt die übliche Zeile mit dem Link beim Senden unten dazu.</Meldung></div>
  {:else if legalGone}
    <div class="mb-3" data-testid="footer-legal-gone"><Meldung art="warnung">Diese Mail zeigt Impressum und Datenschutz nicht mehr. Das ist möglich, aber meist nicht gewollt: Der Baustein „Impressum und Datenschutz“ bringt beides zurück.</Meldung></div>
  {/if}
{/snippet}

<!-- Own HTML: the footer comes on its own until somebody wants to change it. -->
{#snippet footerOffer()}
  {#if newsletter && !blocks && editable && html.trim()}
    {#if ownFooter}
      {@render footerWarning()}
    {:else}
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border bg-muted px-4 py-3 text-sm" data-testid="footer-offer">
        <span class="min-w-0 flex-1 basis-60">Die Fußzeile mit dem Abmeldelink kommt beim Senden dazu.</span>
        <Button type="button" variant="outline" size="sm" class="pointer-coarse:h-11" disabled={!usual} onclick={() => void writeOutFooter()}>Fußzeile bearbeiten</Button>
      </div>
    {/if}
  {/if}
{/snippet}

{#snippet convertHint()}
  <div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border bg-muted px-4 py-3 text-sm" data-testid="convert-hint">
    <span>Diese Mail ist eingefügtes HTML. Mit Bausteinen lässt sie sich im Baukasten weiter gestalten.</span>
    <Button type="button" variant="outline" size="sm" onclick={() => (converting = true)}>In Bausteine umwandeln …</Button>
  </div>
{/snippet}

{#if convertible}<ConvertBlocks bind:open={converting} {html} {ai} ontake={takeConverted} onused={(used, limit) => ai && (ai = { ...ai, used_today: used, daily_limit: limit })} />{/if}

<Dialog.Root bind:open={askConvert}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>In HTML umwandeln?</Dialog.Title>
      <Dialog.Description>Die Mail bleibt genau so, wie sie ist. Danach ändern Sie sie mit „Text ändern“ oder im HTML; Bausteine gibt es für diese Mail nicht mehr. „Rückgängig“ holt sie zurück.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (askConvert = false)}>Abbrechen</Button>
      <Button type="button" onclick={toHtml}>In HTML umwandeln</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<style>
  /* The canvas shows the server's mail HTML; the admin's base styles must not reset it. */
  /* The footer lines stand below the card and look and behave like the mail itself. */
  .mail-card :global(ul),
  .mail-footer :global(ul) {
    list-style: disc;
  }
  .mail-card :global(a),
  .mail-footer :global(a) {
    pointer-events: none;
  }
  .mail-footer :global(a) {
    color: #1d4ed8;
  }
  .mail-card :global(a.frame-link) {
    pointer-events: auto;
  }
  .mail-card :global(.placeholder-mark),
  .mail-footer :global(.placeholder-mark) {
    display: inline-block;
    border-radius: 4px;
    background: #dbeafe;
    color: #1e40af;
    padding: 0 0.35em;
    font-size: 0.9em;
    line-height: 1.5;
  }
  /* A pasted piece may be wider than a phone: its pictures and tables shrink to the mail, like in a mail app.
     Pasted mails set their own inline max-width (e.g. 600px), so only !important wins here. */
  .mail-card :global(img),
  .mail-footer :global(img) {
    max-width: 100% !important;
    height: auto !important;
  }
  .mail-card :global(table),
  .mail-footer :global(table) {
    max-width: 100% !important;
  }
  /* The toolbar with the save button stays in view while the mail scrolls. */
  .mail-toolbar {
    position: sticky;
    /* Below the bar at the top of the page (phone and tablet), never behind it. */
    top: 72px;
    z-index: 3;
    /* The surface it lies on (the page, or a card that says its own): a box around the controls looked like a mistake. */
    background: var(--mail-bar-surface, var(--desk));
    padding: 0.25rem 2px;
  }
  @media (min-width: 1024px) {
    .mail-toolbar {
      top: 0;
    }
  }
  .editor-fullscreen {
    position: fixed;
    inset: 0;
    z-index: 50;
    overflow: auto;
    background: var(--background);
    padding: 0 1rem 1rem;
  }
  /* On a phone the editor starts far down the page: the save button stays at the bottom of the screen. */
  @media (max-width: 639px) {
    .mail-toolbar :global(.mail-save) {
      position: fixed;
      /* A bar across the bottom instead of a button floating over the content. */
      left: 0.75rem;
      right: 0.75rem;
      bottom: 0.75rem;
      z-index: 30;
      box-shadow: 0 0 0 0.75rem var(--background), 0 -1px 0 0.75rem var(--border);
    }
    /* A tap leaves "hover" behind on a phone; the filled button stays solid there too. */
    .mail-toolbar :global(.mail-save:not(.mail-save-quiet):hover) {
      background: var(--primary);
    }
    /* The quiet (outline) look is see-through in dark mode; on the bar it has to cover what scrolls behind. */
    .mail-toolbar :global(.mail-save.mail-save-quiet) {
      background: var(--background);
    }
    .mail-toolbar :global(.mail-save.mail-save-quiet:disabled) {
      opacity: 1;
    }
  }
  /* Room under the end of the page and of the fullscreen editor for that bar. */
  @media (max-width: 639px) {
    :global(body:has(.mail-toolbar .mail-save)) {
      padding-bottom: 4.5rem;
    }
    .editor-fullscreen {
      padding-bottom: 4.5rem;
    }
    /* The long help of "Text ändern" was read before going fullscreen; here it would take a third of the screen and
       peek out in pieces below the toolbar once scrolled. Screen readers keep it. */
    .editor-fullscreen :global(.text-edit-help) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
  .editor-fullscreen .mail-toolbar {
    top: 0;
    padding-block: 0.75rem 0.5rem;
  }
  /* The preview beside the code is as high as the window, not as high as its column on the page. */
  .editor-fullscreen :global(.preview .preview-body),
  .editor-fullscreen :global(.preview .preview-frame) {
    flex: none;
  }
  .editor-fullscreen :global(.preview .preview-mail) {
    flex: none;
    height: max(20rem, calc(100dvh - 19rem));
  }
  /* The logo of the confirmation mail follows its alignment on the canvas too. */
  .mail-card :global(.nl-logo img) {
    display: inline-block;
  }
  /* A part brought into view on a phone stands below the bar and its own buttons. */
  @media (max-width: 639px) {
    .mail-stage :global([data-testid='mail-block']) {
      scroll-margin-top: calc(72px + var(--mail-bar, 0px) + 48px);
    }
    .block-sheet {
      max-height: 50dvh !important;
    }
    :global(body:has(.block-sheet) .mail-toolbar .mail-save) {
      display: none;
    }
  }
  .compact .mail-block {
    outline: 1px dashed #c4c8d0;
  }
  .compact .mail-block:hover {
    outline: 2px solid #93c5fd;
  }
  .compact .mail-block.selected,
  .compact .mail-block:focus-visible {
    outline: 2px solid #0054a3;
  }
  .compact .mail-block.broken {
    outline: 2px solid #b91c1c;
  }
  .add-between.visible-always {
    opacity: 1;
  }
  @media (hover: none) {
    /* Between two blocks only after a tap: "Darunter einfügen" in the sheet of the chosen block. */
    .compact .mail-slot .drop-line:not(.end) .add-between {
      display: none;
    }
    .compact .add-between {
      min-height: 44px;
      padding-inline: 16px;
    }
  }
  /* The settings of a block without a column beside the mail: a sheet over the lower edge, beside the sidebar
     (`--page-left` of the shell) and with its content as wide as the mail. */
  .block-sheet {
    --sheet-side: max(1rem, calc((100vw - var(--page-left, 0px) - 880px) / 2));
    position: fixed;
    inset: auto 0 0 var(--page-left, 0px);
    z-index: 30;
    max-height: 60dvh;
    overflow: auto;
    border-top: 1px solid var(--border);
    border-radius: 16px 16px 0 0;
    background: var(--background);
    padding: 0.75rem var(--sheet-side) calc(1rem + env(safe-area-inset-bottom));
    box-shadow: 0 -8px 24px rgb(0 0 0 / 0.18);
  }
  :global(body:has(.block-sheet)) {
    padding-bottom: 60dvh;
  }
  /* Over the card's own padding, like the rule in the mail itself. */
  .reader-narrow {
    --reader-side: 24px;
    padding-left: 24px !important;
    padding-right: 24px !important;
  }
  /* A logo at the top on a narrow card, as the rules of the finished mail have it on a phone. */
  .reader-narrow :global(p.nl-logo-right) {
    padding-right: 16px !important;
  }
  .reader-narrow :global(p.nl-logo-wide) {
    padding-left: 24px !important;
    padding-right: 24px !important;
  }
  .reader-narrow :global(p.nl-logo-wide img) {
    max-width: 100% !important;
    height: auto !important;
  }
  .reader-flush {
    padding-top: 0 !important;
  }
  .mail-block {
    position: relative;
    border-radius: 4px;
    outline: 2px solid transparent;
    outline-offset: 4px;
    cursor: pointer;
  }
  .mail-block:hover {
    outline-color: #93c5fd;
  }
  .mail-block.selected {
    outline-color: #0054a3;
  }
  .mail-block.broken {
    outline-color: #b91c1c;
  }
  .mail-block:focus-visible {
    outline-color: #0054a3;
  }
  .block-bar {
    position: absolute;
    top: -2.1rem;
    right: -4px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 6px;
    background: #0054a3;
    color: #ffffff;
  }
  .block-bar button {
    display: inline-flex;
    width: 1.75rem;
    height: 1.75rem;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .block-bar button:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.2);
  }
  .block-bar button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  /* Two blocks of one box: they touch, and the line between them only shows while something is dragged over it. */
  .drop-line.joined:not(.active) {
    position: relative;
    z-index: 1;
    height: 0.5rem;
    min-height: 0;
    margin: -0.25rem 0;
    opacity: 0;
  }
  .drop-line {
    display: flex;
    min-height: 1.75rem;
    align-items: center;
    justify-content: center;
    margin: 2px 0;
    border-radius: 4px;
  }
  /* The button of a reader page is as wide as the card on a phone (`mail_blocks::ReaderLook`). */
  .reader-phone {
    --reader-button-min: 100%;
  }
  /* A mail with a look of its own: the lines between blocks take no room, so the blocks stand as far apart as in the
     mail. „+ Baustein“ floats over the seam. */
  .drop-line.flush {
    position: relative;
    z-index: 2;
    top: -0.375rem;
    height: 0.75rem;
    min-height: 0;
    /* No negative margin above: on the first block it would fall out of the card and leave a strip over the mail. */
    margin: 0 0 -0.75rem;
  }
  .drop-line.flush:has(div) {
    top: 0;
    height: auto;
    margin: 2px 0;
  }
  .drop-line.flush .add-between:not(:focus-visible) {
    pointer-events: none;
  }
  /* Only on the seam itself: across the whole slot it would take the clicks meant for a block of one line. */
  .drop-line.flush:hover .add-between {
    pointer-events: auto;
  }
  /* The bar of the chosen block sits on the right of this line: „+ Baustein“ moves to the left, out from under it. */
  .mail-slot:has(.mail-block.selected) > .drop-line {
    justify-content: flex-start;
  }
  /* Same height when active: a growing line would push the mail away under the pointer. */
  .drop-line.active {
    background: #eef4fb;
    box-shadow: inset 0 0 0 2px #0054a3;
  }
  .add-between {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border: 1px dashed #9ca3af;
    border-radius: 999px;
    background: #ffffff;
    color: #4b5563;
    font-size: 12px;
    cursor: pointer;
    opacity: 0;
  }
  .mail-slot:hover .add-between,
  .drop-line.end .add-between,
  .add-between:focus-visible {
    opacity: 1;
  }
  @media (hover: none) {
    .add-between {
      opacity: 1;
    }
    /* Floating over the blocks they would cover the words: only the one above the chosen block shows. */
    .mail-slot:not(:has(.mail-block.selected)) > .drop-line.flush .add-between:not(:focus-visible) {
      opacity: 0;
    }
    .mail-slot:has(.mail-block.selected) > .drop-line.flush .add-between {
      pointer-events: auto;
    }
  }
</style>
