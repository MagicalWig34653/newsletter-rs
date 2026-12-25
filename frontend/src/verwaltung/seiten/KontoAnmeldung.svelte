<script lang="ts" module>
  export type Anmeldestand = {
    passwort: boolean;
    zweistufig: boolean;
    codes_uebrig: number;
    passkeys: number;
    nur_mit_zweiter_stufe: boolean;
    geraete: { id: number; art: string; angelegt: string; zuletzt: string; bis: string; dieses: boolean }[];
  };
</script>

<script lang="ts">
  // „Mein Konto“: Passwort, zweite Stufe und gemerkte Geräte.
  import { Monitor, Smartphone } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum } from '../api.svelte';
  import Codefeld from '../Codefeld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import NeuesPasswort from '../NeuesPasswort.svelte';

  type Meldetext = { art: 'ok' | 'fehler'; text: string };
  // `passkeys`: die Zahl aus der Passkey-Liste daneben; ändert sie sich, wird neu geladen.
  let { passkeys, stand = $bindable(null), geaendert }: { passkeys: number; stand?: Anmeldestand | null; geaendert: () => void } = $props();

  let ladeFehler = $state<string | null>(null);
  let laeuft = $state(false);
  let passwortMeldung = $state<Meldetext | null>(null);
  let stufeMeldung = $state<Meldetext | null>(null);
  let geraeteMeldung = $state<Meldetext | null>(null);

  let passwortOffen = $state(false);
  let passwort = $state('');
  let passwortFehler = $state<string | null>(null);
  let passwortWeg = $state(false);

  let einrichten = $state<{ geheimnis: string; uri: string; qr: string } | null>(null);
  let codes = $state<string[] | null>(null);
  let code = $state('');
  let codeFehler = $state<string | null>(null);
  let ausFrage = $state(false);

  const sperrtPasswort = $derived(!!stand && stand.nur_mit_zweiter_stufe && !stand.zweistufig);
  const gruppiert = $derived(einrichten?.geheimnis.replace(/(.{4})/g, '$1 ').trim() ?? '');

  async function laden() {
    ladeFehler = null;
    const r = await anfrage<Anmeldestand>('GET', 'account/sign-in');
    if (r.status === 200) stand = r.daten;
    else ladeFehler = r.fehler;
  }
  $effect(() => {
    void passkeys;
    laden();
  });

  /** Eine Änderung am eigenen Zugang; meldet das Ergebnis und lädt neu. */
  async function aendern(pfad: string, inhalt?: unknown) {
    if (laeuft) return null;
    laeuft = true;
    const r = await anfrage<Record<string, unknown>>('POST', pfad, inhalt);
    laeuft = false;
    return r.abgebrochen ? null : r;
  }

  async function passwortSpeichern(e: SubmitEvent) {
    e.preventDefault();
    passwortFehler = null;
    const r = await aendern('account/password', { passwort });
    if (!r) return;
    if (r.status !== 200) {
      passwortFehler = r.fehler;
      return;
    }
    passwortOffen = false;
    passwortMeldung = { art: 'ok', text: 'Passwort gespeichert. Auf anderen Geräten müssen Sie sich neu anmelden.' };
    await laden();
    geaendert();
  }

  async function passwortEntfernen() {
    const r = await aendern('account/password/remove');
    passwortWeg = false;
    if (!r) return;
    passwortMeldung = r.status === 200 ? { art: 'ok', text: 'Passwort entfernt. Sie melden sich mit Passkey an.' } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
    geaendert();
  }

  async function beginnen() {
    stufeMeldung = null;
    const r = await aendern('account/two-factor/begin');
    if (!r) return;
    if (r.status === 200) {
      einrichten = r.daten as { geheimnis: string; uri: string; qr: string };
      codes = null;
      code = '';
      codeFehler = null;
    } else stufeMeldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function aktivieren(e: SubmitEvent) {
    e.preventDefault();
    codeFehler = null;
    const r = await aendern('account/two-factor/activate', { code: code.trim() });
    if (!r) return;
    if (r.status === 200) {
      codes = r.daten.codes as string[];
      await laden();
    } else codeFehler = r.fehler;
  }

  function fertig() {
    einrichten = null;
    codes = null;
    stufeMeldung = { art: 'ok', text: 'Die zweite Stufe ist eingeschaltet.' };
  }

  async function ausschalten() {
    const r = await aendern('account/two-factor/disable');
    ausFrage = false;
    if (!r) return;
    stufeMeldung = r.status === 200 ? { art: 'ok', text: 'Die zweite Stufe ist ausgeschaltet.' } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  async function geraetEntfernen(id: number) {
    const r = await aendern(`account/devices/${id}/remove`);
    if (!r) return;
    geraeteMeldung =
      r.status === 200
        ? { art: 'ok', text: 'Gerät entfernt. Dort fragen wir beim nächsten Anmelden wieder nach einem Code.' }
        : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }
</script>

<section class="rounded-xl border p-5" aria-labelledby="passwort">
  <h2 id="passwort" class="text-base">Passwort</h2>
  {#if passwortMeldung}<div class="mb-3"><Meldung art={passwortMeldung.art}>{passwortMeldung.text}</Meldung></div>{/if}
  {#if ladeFehler}
    <Ladefehler text={ladeFehler} erneut={laden} />
  {:else if !stand}
    <!-- The placeholder is the box as most accounts see it, so the rows below do not move. -->
    <Laden>
      <p class="text-sm text-muted-foreground"><span class="laden-wert">Noch keines. Mit einem Passwort melden Sie sich auch ohne Passkey an.</span></p>
      {#if app.darf('superadmin')}
        <div class="mb-3"><Meldung art="info"><span class="laden-wert">Sie haben Rechte über alle Newsletter. Deshalb geht ein Passwort nur zusammen mit der zweiten Stufe: Schalten Sie diese zuerst ein.</span></Meldung></div>
      {/if}
      <div class="flex flex-wrap gap-2"><Button variant="outline">Passwort festlegen</Button></div>
    </Laden>
  {:else}
    <p class="text-sm text-muted-foreground">
      {stand.passwort
        ? 'Eingerichtet. Sie können sich mit E-Mail-Adresse und Passwort anmelden.'
        : 'Noch keines. Mit einem Passwort melden Sie sich auch ohne Passkey an.'}
    </p>
    {#if sperrtPasswort}
      <div class="mb-3"><Meldung art="info">Sie haben Rechte über alle Newsletter. Deshalb geht ein Passwort nur zusammen mit der zweiten Stufe: Schalten Sie diese zuerst ein.</Meldung></div>
    {/if}
    <div class="flex flex-wrap gap-2">
      <Button variant="outline" disabled={sperrtPasswort} onclick={() => { passwortOffen = true; passwort = ''; passwortFehler = null; passwortMeldung = null; }}>
        {stand.passwort ? 'Passwort ändern' : 'Passwort festlegen'}
      </Button>
      {#if stand.passwort && stand.passkeys > 0}
        <Button variant="destructive" onclick={() => (passwortWeg = true)}>Passwort entfernen</Button>
      {/if}
    </div>
  {/if}
</section>

<!-- After a load error the password card above says so and retries; these two would stay empty. -->
{#if !ladeFehler}
<section class="rounded-xl border p-5" aria-labelledby="zweistufig">
  <h2 id="zweistufig" class="text-base">Zweite Stufe (freiwillig)</h2>
  {#if stufeMeldung}<div class="mb-3"><Meldung art={stufeMeldung.art}>{stufeMeldung.text}</Meldung></div>{/if}
  {#if stand}
    {#if stand.zweistufig}
      <p class="text-sm text-muted-foreground">
        Eingeschaltet. Nach dem Passwort fragen wir nach dem Code aus Ihrer Authenticator-App. Noch {stand.codes_uebrig} von 10 Wiederherstellungscodes unbenutzt.
      </p>
      <Button variant="outline" disabled={laeuft} onclick={() => (ausFrage = true)}>Zweite Stufe ausschalten</Button>
    {:else}
      <p class="text-sm text-muted-foreground">
        Zusätzlich zum Passwort ein Code aus einer Authenticator-App auf Ihrem Handy. Er ersetzt den Code per E-Mail.
      </p>
      <Button variant="outline" disabled={laeuft} onclick={beginnen}>Zweite Stufe einschalten</Button>
    {/if}
  {:else}
    <Laden>
      <p class="text-sm text-muted-foreground"><span class="laden-wert">Zusätzlich zum Passwort ein Code aus einer Authenticator-App auf Ihrem Handy. Er ersetzt den Code per E-Mail.</span></p>
      <Button variant="outline">Zweite Stufe einschalten</Button>
    </Laden>
  {/if}
</section>

<section class="rounded-xl border p-5" aria-labelledby="gemerkt">
  <h2 id="gemerkt" class="text-base">Gemerkte Geräte</h2>
  {#if geraeteMeldung}<div class="mb-3"><Meldung art={geraeteMeldung.art}>{geraeteMeldung.text}</Meldung></div>{/if}
  {#if stand}
    {#if stand.geraete.length === 0}
      <p class="m-0 text-sm text-muted-foreground">Keine. Beim Anmelden mit Passwort auf einem neuen Gerät können Sie es für 90 Tage merken lassen.</p>
    {:else}
      <p class="text-sm text-muted-foreground">Hier fragen wir nach dem Passwort nicht zusätzlich nach einem Code per E-Mail.</p>
      <ul class="m-0 flex list-none flex-col gap-2 p-0" aria-label="Gemerkte Geräte">
        {#each stand.geraete as g (g.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5">
            <div class="flex min-w-0 items-center gap-2.5">
              {#if /iPhone|Android/.test(g.art)}<Smartphone size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />
              {:else}<Monitor size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />{/if}
              <div class="min-w-0">
                <div class="text-sm font-medium">{g.art}{g.dieses ? ' (dieses Gerät)' : ''}</div>
                <div class="text-xs text-muted-foreground">Gemerkt {datum(g.angelegt)} · gilt bis {datum(g.bis)}</div>
              </div>
            </div>
            <Button variant="outline" size="sm" disabled={laeuft} aria-label="{g.art} entfernen" onclick={() => geraetEntfernen(g.id)}>Entfernen</Button>
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <Laden>
      <p class="m-0 text-sm text-muted-foreground"><span class="laden-wert">Keine. Beim Anmelden mit Passwort auf einem neuen Gerät können Sie es für 90 Tage merken lassen.</span></p>
    </Laden>
  {/if}
</section>
{/if}

<Dialog.Root bind:open={passwortOffen}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={passwortSpeichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{stand?.passwort ? 'Passwort ändern' : 'Passwort festlegen'}</Dialog.Title>
        <Dialog.Description>Danach müssen Sie sich auf anderen Geräten neu anmelden, und gemerkte Geräte werden vergessen.</Dialog.Description>
      </Dialog.Header>
      <input type="email" name="email" autocomplete="username" value={app.sitzung?.benutzer.email} readonly hidden />
      <div class="flex flex-col"><NeuesPasswort bind:wert={passwort} bind:fehler={passwortFehler} /></div>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (passwortOffen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !passwort}>Passwort speichern</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={passwortWeg}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Passwort entfernen?</Dialog.Title>
      <Dialog.Description>Danach melden Sie sich nur noch mit Passkey an.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (passwortWeg = false)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={passwortEntfernen}>Entfernen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={einrichten !== null} onOpenChange={(o) => { if (!o) { if (codes) fertig(); else einrichten = null; } }}>
  <Dialog.Content class="max-h-[92svh] overflow-y-auto sm:max-w-md" onInteractOutside={(e) => e.preventDefault()}>
    {#if codes}
      <Dialog.Header>
        <Dialog.Title>Wiederherstellungscodes sichern</Dialog.Title>
        <Dialog.Description>Ohne Ihr Handy kommen Sie nur mit einem dieser Codes hinein. Jeder gilt einmal. Schreiben Sie sie auf oder drucken Sie sie: Wir zeigen sie nur jetzt.</Dialog.Description>
      </Dialog.Header>
      <ul class="m-0 grid list-none grid-cols-2 gap-x-4 gap-y-1.5 rounded-lg border p-4 font-mono text-sm" aria-label="Wiederherstellungscodes">
        {#each codes as c (c)}<li>{c}</li>{/each}
      </ul>
      <Dialog.Footer><Button onclick={fertig}>Codes sind gesichert</Button></Dialog.Footer>
    {:else if einrichten}
      <form class="grid gap-4" onsubmit={aktivieren} novalidate>
        <Dialog.Header>
          <Dialog.Title>Zweite Stufe einschalten</Dialog.Title>
          <Dialog.Description>Öffnen Sie auf Ihrem Handy eine Authenticator-App, etwa „Google Authenticator“ oder die Passwörter-App, und scannen Sie den Code.</Dialog.Description>
        </Dialog.Header>
        <img class="mx-auto size-48 rounded-lg bg-white p-2" alt="QR-Code für die Authenticator-App" src="data:image/svg+xml;charset=utf-8,{encodeURIComponent(einrichten.qr)}" />
        <p class="m-0 text-center text-xs text-muted-foreground">
          Scannen geht nicht? <a class="underline underline-offset-4" href={einrichten.uri}>In der App öffnen</a> oder diesen Schlüssel eingeben:
          <span class="mt-1 block font-mono text-[13px] break-all text-foreground sm:text-sm" data-testid="geheimnis">{gruppiert}</span>
        </p>
        <Codefeld id="stufe-code" titel="Code aus der App" bind:wert={code} fehler={codeFehler} hinweis="Die sechs Ziffern, die die App jetzt anzeigt." />
        <Dialog.Footer>
          <Button type="button" variant="outline" onclick={() => (einrichten = null)}>Abbrechen</Button>
          <Button type="submit" disabled={laeuft || !code.trim()}>Einschalten</Button>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={ausFrage}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Zweite Stufe ausschalten?</Dialog.Title>
      <Dialog.Description>Danach reicht auf gemerkten Geräten das Passwort. Auf neuen Geräten kommt wieder ein Code per E-Mail.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (ausFrage = false)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={ausschalten}>Ausschalten</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
