<script lang="ts">
  // A letter as a picture: tinted envelope with the sender, a stamp and a window that shows the subject.
  // In the overview it is decoration next to the same words; in a list (`live`) the window is the entry's title.
  // Without a `subject` nothing has been sent yet: an empty window and a place for the stamp. `posted` adds the
  // postmark, `unposted` keeps the stamp place empty (a draft), `share` draws the progress of a send.
  let { subject = '', sender = '', stamp = 0, live = false, posted = false, unposted = false, share = undefined, indent = false, preview = '' }: {
    subject?: string; sender?: string; stamp?: number; live?: boolean; posted?: boolean; unposted?: boolean; share?: number; indent?: boolean;
    /** Address of the saved mail: the window then shows it, scaled down, below the subject. */
    preview?: string;
  } = $props();
  const empty = $derived(unposted || !subject);
</script>

<div class="envelope" class:live class:indent aria-hidden={live ? undefined : 'true'} data-testid="envelope">
  <span class="sender" aria-hidden="true">{sender}</span>
  {#if posted}<svg class="postmark" aria-hidden="true" viewBox="0 0 98 46" width="84" height="40"><circle cx="24" cy="23" r="19" /><circle cx="24" cy="23" r="13" /><path d="M46 13q8-5 16 0t16 0 16 0M46 23q8-5 16 0t16 0 16 0M46 33q8-5 16 0t16 0 16 0" /></svg>{/if}
  <span class="stamp" class:open={empty} aria-hidden="true">
    {#if !empty}<svg viewBox="0 0 40 48" width="26" height="31">
      {#if stamp % 4 === 0}<path d="M4 26 36 8 26 40 19 29z" opacity=".55" /><path d="M36 8 19 29l-1 9 4-4z" />
      {:else if stamp % 4 === 1}<path d="M20 5 33 21h-6l9 12H4l9-12H7z" opacity=".55" /><path d="M17 33h6v9h-6z" />
      {:else if stamp % 4 === 2}<path d="M20 41C2 28 4 12 13 12c4 0 6 3 7 6 1-3 3-6 7-6 9 0 11 16-7 29z" />
      {:else}<path d="M20 12c12-4 16 6 13 16-3 9-9 12-13 10-4 2-10-1-13-10C4 18 8 8 20 12z" /><path d="M20 12c0-5 4-8 9-8-1 5-4 8-9 8z" opacity=".55" />{/if}
    </svg>{/if}
  </span>
  <span class="window" class:with-mail={preview}><b>{subject}</b>{#if preview}<span class="mail" aria-hidden="true">
      <!-- The empty `sandbox` runs nothing; the picture cannot be clicked, so the envelope stays the target. -->
      <iframe title="Vorschau der Mail „{subject}“" src={preview} sandbox="" referrerpolicy="no-referrer" tabindex="-1" loading="lazy"></iframe></span>{/if}{#if share !== undefined}<span class="progress bar" style:--share="{share}%" aria-hidden="true"></span>{/if}</span>
</div>

<style>
  .envelope {
    position: relative;
    aspect-ratio: 1.55;
    border-radius: 12px;
    background: var(--envelope);
    box-shadow:
      inset 0 0 0 1px var(--line),
      0 12px 18px -14px #12292d77;
  }
  .sender {
    display: none;
    position: absolute;
    left: 16px;
    right: 60px;
    top: 13px;
    overflow: hidden;
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0.72;
  }
  .postmark {
    position: absolute;
    right: 26px;
    top: 9px;
    z-index: 1;
    fill: none;
    stroke: var(--mute);
    stroke-width: 1.5;
    opacity: 0.6;
  }
  .bar {
    display: block;
    margin-top: 8px;
  }
  .stamp {
    position: absolute;
    right: 12px;
    top: 11px;
    display: grid;
    place-items: center;
    width: 36px;
    height: 42px;
    border-radius: 6px;
    background: var(--window);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--envelope-line) 70%, transparent);
    fill: var(--mute);
  }
  .stamp.open {
    border: 1.5px dashed var(--envelope-line);
    background: none;
    box-shadow: none;
  }
  .window {
    position: absolute;
    inset: 62px 12px 12px;
    overflow: hidden;
    padding: 9px 10px 0;
    border-radius: 9px;
    background:
      linear-gradient(112deg, #0000 52%, var(--glint-1) 52% 66%, #0000 66% 71%, var(--glint-2) 71% 76%, #0000 76%),
      var(--window);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--envelope-line) 60%, transparent),
      inset 0 2px 5px #12292d1f;
  }
  b {
    display: -webkit-box;
    overflow: hidden;
    font:
      700 17px/1.05 var(--font-heading, 'National Park Variable'),
      sans-serif;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow-wrap: anywhere;
  }
  /* In a list the window is the entry's title: the whole subject, the envelope grows with a long one. */
  .live {
    display: flex;
    flex-direction: column;
  }
  .live .window {
    position: static;
    flex: 1;
    margin: 62px 12px 12px;
    padding-bottom: 9px;
  }
  .live .window.with-mail {
    display: flex;
    flex-direction: column;
    padding-inline: 0;
    padding-bottom: 0;
  }
  .with-mail b {
    padding-inline: 10px;
  }
  .mail {
    position: relative;
    display: block;
    flex: 1;
    min-height: 3.5rem;
    margin-top: 8px;
    overflow: hidden;
    background: #fff;
  }
  .mail iframe {
    position: absolute;
    top: 0;
    left: 0;
    width: 250%;
    height: 250%;
    border: 0;
    transform: scale(0.4);
    transform-origin: top left;
    pointer-events: none;
  }
  .live b {
    display: block;
    overflow: visible;
    -webkit-line-clamp: none;
    line-clamp: none;
  }
  @media (max-width: 639px) {
    .envelope {
      aspect-ratio: 2.1;
    }
    .sender {
      display: block;
    }
    .indent .sender {
      left: 52px;
    }
  }
</style>
