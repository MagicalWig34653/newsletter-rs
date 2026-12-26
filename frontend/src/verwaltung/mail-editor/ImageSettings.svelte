<script lang="ts">
  // Image block (concept view M.4): pick from "Medien", the description is the medium's own (it is written there),
  // load over the link (default) or send inside the mail. "Zwei Spalten" uses the same image part, with a text beside it.
  import { AlignCenter, AlignLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import { MAX_DESCRIPTION, size, type MediumDetail } from '../media';
  import MediaPicker from './MediaPicker.svelte';
  import type { Block } from './blocks';

  type Image = Extract<Block, { type: 'image' | 'columns' }>;
  let { block, error, onchange, ondescribed, target = 'mail' }: { block: Image; error: string | null; onchange: (b: Block) => void; ondescribed: () => void; target?: 'mail' | 'page' } = $props();

  let picking = $state(false);
  let medium = $state<MediumDetail | null>(null);
  let description = $state('');
  let saved = $state('');
  let saveError = $state<string | null>(null);
  /** The chosen image was deleted in „Medien“: another one can be chosen right here. */
  let missing = $state(false);

  $effect(() => {
    const id = block.media;
    missing = false;
    if (!id) {
      medium = null;
      return;
    }
    void anfrage<MediumDetail>('GET', `media/${id}`).then((r) => {
      if (block.media !== id) return;
      if (r.status === 404) {
        medium = null;
        missing = true;
      }
      if (r.status !== 200) return;
      medium = r.daten;
      description = saved = r.daten.alt_text;
    });
  });

  async function describe() {
    if (!medium || description.trim() === saved.trim()) return;
    saveError = null;
    const r = await anfrage<MediumDetail>('POST', `media/${medium.id}/alt-text`, { alt_text: description.trim() });
    if (r.status === 200) {
      saved = r.daten.alt_text;
      ondescribed();
    } else saveError = r.fehler ?? 'Die Beschreibung ließ sich nicht speichern.';
  }

  const set = (patch: Partial<Image>) => onchange({ ...block, ...patch } as Block);
  const tool = 'inline-flex size-8 cursor-pointer items-center justify-center rounded-md border bg-background hover:bg-muted aria-pressed:bg-muted';
  const choice = 'flex cursor-pointer gap-2 rounded-lg border p-3 has-[:checked]:border-foreground/50 has-[:checked]:bg-muted';
</script>

<section class="flex flex-col gap-3" aria-labelledby="image-settings-title" data-testid="image-settings">
  <h3 id="image-settings-title" class="m-0 text-sm font-semibold">{block.type === 'columns' ? 'Zwei Spalten einstellen' : 'Bild einstellen'}</h3>
  {#if medium}
    <div class="flex items-center gap-3">
      <img src={medium.preview} alt="" class="size-16 rounded border object-cover" />
      <div class="min-w-0 text-sm">
        <p class="m-0 truncate font-medium" title={medium.filename}>{medium.filename}</p>
        <p class="m-0 text-xs text-muted-foreground">{medium.width} × {medium.height} · {size(medium.bytes)}</p>
      </div>
    </div>
    <Button type="button" variant="outline" size="sm" onclick={() => (picking = true)}>Anderes Bild wählen</Button>
    <Feld id="image-description" titel="Beschreibung" hinweis="Für Bildschirmleser und wenn Bilder nicht geladen werden. Gilt für das Bild in „Medien“." fehler={saveError ?? (!saved.trim() ? 'Die Test-Mail geht erst raus, wenn das Bild eine Beschreibung hat.' : null)}>
      <Input id="image-description" maxlength={MAX_DESCRIPTION} placeholder="z. B. Das Team vor der Praxis" bind:value={description} onblur={() => void describe()} onkeydown={(e) => e.key === 'Enter' && void describe()} aria-invalid={!saved.trim() ? 'true' : undefined} />
    </Feld>
  {:else if !block.media || missing}
    {#if missing}
      <p class="m-0 text-sm text-destructive" role="alert">Dieses Bild gibt es unter „Medien“ nicht mehr.</p>
    {:else}
      <p class="m-0 text-sm text-muted-foreground">Noch kein Bild gewählt.</p>
    {/if}
    <Button type="button" onclick={() => (picking = true)}>Bild wählen</Button>
  {/if}
  {#if error && block.media && !missing}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}

  <!-- A page in the browser always loads its images by link; only a mail can carry them inside. -->
  {#if target === 'mail'}
  <fieldset class="m-0 flex flex-col gap-2 border-0 p-0">
    <legend class="mb-1 text-sm font-medium">So kommt das Bild in die Mail</legend>
    <label class={choice}>
      <input type="radio" name="image-embed" class="mt-1" checked={!block.embed} onchange={() => set({ embed: false })} />
      <span class="text-sm"><span class="font-medium">Über Link laden</span> (empfohlen)<br /><span class="text-xs text-muted-foreground">Die Mail bleibt klein, und „Ersetzen“ unter „Medien“ wirkt auch später. Manche Mailprogramme fragen erst, ob Bilder geladen werden sollen.</span></span>
    </label>
    <label class={choice}>
      <input type="radio" name="image-embed" class="mt-1" checked={!!block.embed} onchange={() => set({ embed: true })} />
      <span class="text-sm"><span class="font-medium">In die Mail einbetten</span><br /><span class="text-xs text-muted-foreground">Meist sofort sichtbar, aber jede Mail wird um das Bild größer. Gut für kleine Bilder wie ein Logo; ab 300 KB warnt die Spam-Einschätzung.</span></span>
    </label>
  </fieldset>
  {/if}

  {#if block.type === 'columns'}
    <div class="flex flex-col gap-1.5">
      <label for="columns-text" class="text-sm font-medium">Text neben dem Bild</label>
      <textarea id="columns-text" rows="6" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 text-sm" value={block.text} oninput={(e) => set({ text: e.currentTarget.value })} aria-describedby="columns-text-hinweis"></textarea>
      <p id="columns-text-hinweis" class="m-0 text-xs text-muted-foreground">Leerzeile = neuer Absatz. **fett**, *kursiv*, [Linktext](https://…), Zeilen mit „- “ werden eine Liste.</p>
    </div>
    <div class="flex items-center gap-2">
      <span class="text-sm" id="columns-side">Bild steht</span>
      <div class="flex gap-1" role="group" aria-labelledby="columns-side">
        <button type="button" class="h-8 cursor-pointer rounded-md border bg-background px-3 text-sm hover:bg-muted aria-pressed:bg-muted aria-pressed:font-semibold" aria-pressed={!block.image_right} onclick={() => set({ image_right: false })}>Links</button>
        <button type="button" class="h-8 cursor-pointer rounded-md border bg-background px-3 text-sm hover:bg-muted aria-pressed:bg-muted aria-pressed:font-semibold" aria-pressed={!!block.image_right} onclick={() => set({ image_right: true })}>Rechts</button>
      </div>
    </div>
  {:else}
  <Feld id="image-link" titel="Link beim Antippen (freiwillig)" hinweis="Leer lassen, dann ist das Bild kein Link.">
    <Input id="image-link" type="url" inputmode="url" placeholder="https://" value={block.link ?? ''} oninput={(e) => set({ link: e.currentTarget.value })} />
  </Feld>
  <div class="flex items-center gap-2">
    <span class="text-sm">Ausrichtung</span>
    <div class="flex gap-1" role="group" aria-label="Ausrichtung">
      <button type="button" class={tool} aria-pressed={block.align === 'left'} aria-label="Links" title="Links" onclick={() => set({ align: 'left' })}><AlignLeft size={16} aria-hidden="true" /></button>
      <button type="button" class={tool} aria-pressed={(block.align ?? 'left') === 'center'} aria-label="Mittig" title="Mittig" onclick={() => set({ align: 'center' })}><AlignCenter size={16} aria-hidden="true" /></button>
    </div>
  </div>
  {/if}
</section>

<MediaPicker bind:open={picking} onpick={(m) => set({ media: m.id })} />
