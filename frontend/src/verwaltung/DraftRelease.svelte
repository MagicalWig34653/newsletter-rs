<script lang="ts">
  // The next step at the foot of the column "Versand": test mail, then its code and "senden"; only that step is shown.
  // For a paused send the last step is "Fortsetzen". On a phone the first step is a bar at the lower edge.
  import { Send } from '@lucide/svelte';
  import StatusIcon from './StatusIcon.svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { app } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import WhenFields from './WhenFields.svelte';
  import { pastTime, spoken, usable, type SendTime } from './send-time';

  let {
    resume,
    tested,
    voided,
    blocked,
    refusedText = false,
    busy,
    message,
    codeError = $bindable(null),
    senderWarning = null,
    after,
    label,
    nobody,
    code = $bindable(),
    sendTime = $bindable(),
    ontest,
    onrelease,
    barHeight = $bindable(0),
  }: {
    /** Height of this block, so that the page keeps room for it where it is a bar over the lower edge. */
    barHeight?: number;
    resume: boolean;
    /** The test mail shows the content as it is now. */
    tested: boolean;
    /** The content changed after a test mail: the old code is void. */
    voided: boolean;
    /** The content is not stored: no test mail and no release. */
    blocked: boolean;
    /** Something typed under „Text ändern“ was refused. */
    refusedText?: boolean;
    busy: boolean;
    message: { art: 'ok' | 'fehler'; text: string } | null;
    /** Why the entered code was refused. */
    codeError?: string | null;
    /** What is still missing at the sender's domain, from the last test mail; sending still works. */
    senderWarning?: string | null;
    /** What happens after the release, in one sentence. */
    after: string;
    /** Text of the release button. */
    label: string;
    nobody: boolean;
    code: string;
    /** Now or later; not offered when a paused send is resumed. */
    sendTime: SendTime;
    ontest: () => void;
    onrelease: (e: SubmitEvent) => void;
  } = $props();

  const steps = $derived([
    { name: 'Test-Mail', done: tested, current: !tested },
    { name: 'Code', done: false, current: tested },
    { name: resume ? 'Fortsetzen' : 'Senden', done: false, current: false },
  ]);
  const mayRelease = $derived(app.darf('versand.freigeben'));
</script>

<section class="draft-release flex flex-col gap-3 border-t p-4 {tested ? '' : 'release-bar'}" aria-labelledby="release-title" bind:offsetHeight={barHeight}>
  <h3 id="release-title" class="sr-only">{resume ? 'Test und Fortsetzen' : 'Test und Senden'}</h3>
  <!-- After the test mail its confirmation stands as one line below the code. -->
  {#if message && !(tested && message.art === 'ok')}<Meldung art={message.art}>{message.text}</Meldung>{/if}
  <ol class="m-0 flex list-none flex-wrap items-center justify-between gap-x-2 gap-y-1 p-0 text-xs">
    {#each steps as step, i (step.name)}
      <li class="flex items-center gap-1.5 {step.current ? 'font-semibold' : 'text-muted-foreground'}" aria-current={step.current ? 'step' : undefined}>
        {#if step.done}
          <span class="flex size-5 shrink-0 items-center justify-center"><StatusIcon status="ok" size={16} /></span>
        {:else}
          <span aria-hidden="true" class="flex size-5 shrink-0 items-center justify-center rounded-full border font-semibold {step.current ? 'border-on bg-on text-background' : ''}">{i + 1}</span>
        {/if}
        <span>{#if step.done}<span class="sr-only">Erledigt: </span>{/if}{step.name}</span>
      </li>
    {/each}
  </ol>

  {#if refusedText}
    <Meldung art="warnung">Test-Mail und Senden gehen erst, wenn die Änderung unter „Text ändern“ berichtigt oder zurückgenommen ist.</Meldung>
  {/if}

  {#if !tested}
    {#if voided}<p class="m-0 text-sm" role="status">Sie haben den Entwurf nach der Test-Mail geändert. Der bisherige Code gilt nicht mehr: Schicken Sie sich eine neue Test-Mail.</p>{/if}
    <Button class="h-11 w-full" disabled={busy || blocked} onclick={ontest}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
    <p class="m-0 text-xs text-muted-foreground">
      {#if blocked}Geht erst, wenn alles gespeichert ist.
      {:else}Geht an {app.sitzung?.benutzer.email}. Darin steht der Code {resume ? 'zum Fortsetzen' : 'zum Senden'}.
        {#if nobody && !resume} Senden geht erst, wenn jemand angemeldet ist.{/if}
      {/if}
    </p>
    {#if !mayRelease}<p class="m-0 text-sm text-muted-foreground">{resume ? 'Fortsetzen' : 'Senden'} darf eine Person mit dem Recht „Versand freigeben“.</p>{/if}
  {:else}
    <!-- An error (e.g. a wrong code) comes first; the warning returns with the next test mail. -->
    {#if senderWarning && !codeError && message?.art !== 'fehler'}<Meldung art="warnung">{senderWarning} Senden geht trotzdem.</Meldung>{/if}
    <form class="flex flex-col gap-3" onsubmit={onrelease} novalidate>
      {#if mayRelease}
        <Feld id="code" titel="Code aus der Test-Mail" fehler={codeError}>
          <Input id="code" inputmode="numeric" autocomplete="one-time-code" maxlength={6} class="h-11 text-lg tracking-[0.2em]" bind:value={code} disabled={blocked} aria-invalid={!!codeError} aria-describedby={codeError ? 'code-fehler' : undefined} oninput={() => (codeError = null)} />
        </Feld>
      {/if}
      <p class="m-0 -mt-1 text-sm text-muted-foreground" role="status">
        {message?.art === 'ok' ? message.text : `Geschickt an ${app.sitzung?.benutzer.email}.`}
        <button type="button" class="ml-1 cursor-pointer border-0 bg-transparent p-0 py-1 text-sm font-normal underline underline-offset-4 hover:text-foreground disabled:opacity-50 pointer-coarse:min-h-11" disabled={busy} onclick={ontest}>Erneut senden</button>
      </p>
      {#if mayRelease}
        {#if !resume}
          <WhenFields bind:value={sendTime} />
          <p class="m-0 text-xs text-muted-foreground">Eine geplante Zeit können Sie bis dahin ändern oder abbrechen.</p>
        {/if}
        <Button type="submit" class="h-auto min-h-11 w-full py-1.5 whitespace-normal" disabled={busy || blocked || (nobody && !resume) || code.trim().length !== 6 || (!resume && !usable(sendTime))}>{resume || sendTime.when === 'now' ? label : pastTime(sendTime) || !usable(sendTime) ? 'Für später planen' : `Für ${spoken(sendTime)} planen`}</Button>
      {:else}
        <p class="m-0 text-sm text-muted-foreground">{resume ? 'Fortsetzen' : 'Senden'} darf eine Person mit dem Recht „Versand freigeben“.</p>
      {/if}
    </form>
  {/if}
  {#if after}<p class="m-0 text-xs text-muted-foreground">{after}</p>{/if}
</section>
