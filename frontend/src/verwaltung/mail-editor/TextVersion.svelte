<script lang="ts">
  // Text version of a mail, for mail programs without HTML. With blocks it follows the mail by itself; "Selbst
  // schreiben" keeps one's own text. Without blocks (pasted HTML or text only) it is always one's own.
  let {
    text = $bindable(),
    textManual = $bindable(),
    auto,
    editable = true,
    error = null,
    behind = false,
    title = 'Textfassung',
    marks = [],
    note = 'Für Mailprogramme ohne HTML. Der Weg zum Abmelden kommt automatisch dazu.',
  }: {
    text: string;
    textManual: boolean;
    auto: boolean;
    editable?: boolean;
    error?: string | null;
    /** A block of the mail is incomplete; the text follows once it is complete. */
    behind?: boolean;
    title?: string;
    /** Placeholders shown by name while the text writes itself; one's own text keeps the codes to type with. */
    marks?: { code: string; label: string }[];
    /** What happens to one's own text on the way out (each kind of mail adds a different footer). */
    note?: string;
  } = $props();
  const own = $derived(!auto || textManual);
  const shown = $derived(own ? text : marks.reduce((t, m) => t.replaceAll(m.code, `[${m.label}]`), text));
</script>

<section class="flex flex-col gap-2" aria-labelledby="text-version-title" data-testid="text-version">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h3 id="text-version-title" class="m-0 text-sm font-semibold">{title}</h3>
    {#if auto && editable}
      <label class="flex cursor-pointer items-center gap-2 text-sm">
        <input type="checkbox" class="size-4" checked={textManual} onchange={(e) => (textManual = e.currentTarget.checked)} />
        Selbst schreiben
      </label>
    {/if}
  </div>
  <p id="text-version-hinweis" class="m-0 text-xs text-muted-foreground">
    {#if !auto}{note}
    {:else if textManual}Ihr eigener Text. Er ändert sich nicht mehr mit der Mail.
    {:else}Entsteht automatisch aus der Mail, für Mailprogramme ohne HTML.{/if}
  </p>
  {#if behind && auto && !textManual}<p class="m-0 text-xs text-amber-800 dark:text-amber-400" role="status">Sie folgt der Mail, sobald alle Bausteine vollständig sind.</p>{/if}
  <textarea id="text" aria-labelledby="text-version-title" rows="8" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 text-sm {own ? '' : 'text-muted-foreground'}" readonly={!own || !editable} value={shown} oninput={(e) => (text = e.currentTarget.value)} aria-describedby="text-version-hinweis{error ? ' text-fehler' : ''}" aria-invalid={error ? 'true' : undefined}></textarea>
  {#if error}<p id="text-fehler" class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
</section>
