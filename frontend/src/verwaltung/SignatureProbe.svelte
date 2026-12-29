<script lang="ts">
  import { LoaderCircle, Send, Upload } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { tick } from 'svelte';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';

  /**
   * Does the own signature of a sender arrive intact (card F3B00450)? A test mail goes to the signed-in person; the
   * mail as it arrived comes back here and the signature is checked against the key published at the domain.
   */
  let { id }: { id: number } = $props();

  type Verdict = { valid: boolean; undecided: boolean; message: string };
  /** Far more than a test mail needs; keeps the request small. */
  const LIMIT = 1_000_000;

  let sending = $state(false);
  let sent = $state<{ ok: boolean; text: string } | null>(null);
  let mail = $state('');
  let checking = $state(false);
  let verdict = $state<Verdict | null>(null);
  let error = $state('');
  /** Name of the chosen file, said next to its verdict (its technical content is not shown). */
  let chosen = $state('');
  let answer: HTMLDivElement;

  /** The answer stands below the field: bring it on screen, else it looks as if nothing had happened. */
  async function show() {
    await tick();
    answer.scrollIntoView({ block: 'nearest' });
  }

  async function send() {
    sending = true;
    sent = null;
    // `doppelt`: the server's answer to a second click right after the first; it names no recipient.
    const r = await anfrage<{ to?: string; doppelt?: boolean }>('POST', `senders/${id}/test`);
    sending = false;
    if (r.abgebrochen) return;
    sent = r.status === 200
      ? { ok: true, text: `Die Test-Mail ist ${r.daten.doppelt ? 'schon unterwegs' : `unterwegs an ${r.daten.to}`}. Sehen Sie gleich in Ihr Postfach, notfalls auch in den Spam-Ordner.` }
      : { ok: false, text: r.fehler ?? 'Die Test-Mail ging nicht raus.' };
  }

  function changed() {
    verdict = null;
    error = '';
    chosen = '';
  }

  async function choose(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    changed();
    if (file.size > LIMIT) {
      error = 'Die Datei ist zu groß. Bitte die Test-Mail wählen, die diese Seite verschickt hat.';
      return show();
    }
    mail = '';
    chosen = file.name;
    await check(await file.text(), file.name);
  }

  async function check(text = mail, file = '') {
    changed();
    chosen = file;
    if (!text.trim()) {
      error = 'Bitte zuerst die angekommene Mail als Datei wählen oder einfügen.';
      return show();
    }
    if (text.length > LIMIT) {
      error = 'Der Text ist zu lang. Bitte die Test-Mail nehmen, die diese Seite verschickt hat.';
      return show();
    }
    checking = true;
    const r = await anfrage<Verdict>('POST', `senders/${id}/signature`, { mail: text });
    checking = false;
    if (r.abgebrochen) return;
    if (r.status === 200) verdict = r.daten;
    else error = r.fehler ?? 'Die Prüfung hat nicht geklappt.';
    await show();
  }
</script>

<section class="grid gap-3 rounded-xl border bg-card p-4" aria-labelledby="probe-heading" data-testid="signature-probe">
  <div>
    <h2 id="probe-heading" class="m-0 text-base font-semibold">Kommt die Unterschrift gültig an?</h2>
    <p class="m-0 mt-1 text-sm text-muted-foreground">Schicken Sie sich eine Test-Mail und geben Sie die angekommene Mail hier zurück. Setzen Sie vorher die DNS-Einträge beim Anbieter Ihrer Domain.</p>
  </div>

  <div class="grid justify-items-start gap-2">
    <h3 class="m-0 text-sm font-semibold">1. Test-Mail senden</h3>
    <Button disabled={sending} onclick={send}>
      {#if sending}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />Wird gesendet …{:else}<Send size={16} aria-hidden="true" />Test-Mail an mich senden{/if}
    </Button>
    {#if sent}<Meldung art={sent.ok ? 'ok' : 'fehler'}>{sent.text}</Meldung>{/if}
  </div>

  <div class="grid gap-2">
    <h3 class="m-0 text-sm font-semibold">2. Angekommene Mail prüfen</h3>
    <p class="m-0 text-sm text-muted-foreground">
      Öffnen Sie die Test-Mail in Ihrem Mailprogramm, wählen Sie „Original anzeigen“ (heißt auch „Nachrichtenquelle“ oder
      „Original herunterladen“) und speichern Sie das als Datei, oder kopieren Sie den ganzen Text.
    </p>
    <div class="flex flex-wrap items-center gap-2">
      <label class="inline-flex min-h-9 cursor-pointer items-center gap-2 rounded-md border bg-background px-3 text-sm font-medium focus-within:ring-2 focus-within:ring-ring pointer-coarse:min-h-11">
        <Upload size={16} aria-hidden="true" />Gespeicherte Mail wählen
        <input type="file" class="sr-only" accept=".eml,.txt,message/rfc822,text/plain" onchange={choose} disabled={checking} />
      </label>
      <span class="text-sm text-muted-foreground">oder hier einfügen:</span>
    </div>
    <label class="sr-only" for="probe-mail">Text der angekommenen Mail</label>
    <textarea id="probe-mail" class="h-28 w-full min-w-0 rounded-md border bg-background px-3 py-2 font-mono text-xs" spellcheck="false" autocomplete="off" bind:value={mail} oninput={changed}></textarea>
    <div>
      <Button variant="outline" disabled={checking} onclick={() => check()}>
        {#if checking}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />Prüfung läuft …{:else}Unterschrift prüfen{/if}
      </Button>
    </div>
    <div bind:this={answer} aria-live="polite" data-testid="signature-verdict">
      {#if chosen}<p class="m-0 mb-1 text-xs break-all text-muted-foreground">Gewählte Datei: {chosen}</p>{/if}
      {#if error}<Meldung art="fehler">{error}</Meldung>
      {:else if verdict}<Meldung art={verdict.valid ? 'ok' : verdict.undecided ? 'warnung' : 'fehler'}>{verdict.message}</Meldung>{/if}
    </div>
  </div>
  <p class="m-0 text-xs text-muted-foreground">Die eingefügte Mail wird nur für diese Prüfung gelesen und nicht gespeichert.</p>
</section>
