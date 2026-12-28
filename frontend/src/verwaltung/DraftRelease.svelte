<script lang="ts">
  // The bar "Test-Mail → Code → Freigabe" at the foot of the column "Versand"; for a paused send "Fortsetzen".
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
    senderWarning = null,
    after,
    label,
    nobody,
    code = $bindable(),
    sendTime = $bindable(),
    ontest,
    onrelease,
  }: {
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
    { name: resume ? 'Fortsetzen' : 'Freigabe', done: false, current: false },
  ]);
</script>

<section class="draft-release flex flex-col gap-3 border-t p-4" aria-labelledby="release-title">
  <h3 id="release-title" class="sr-only">{resume ? 'Test und Fortsetzen' : 'Test und Freigabe'}</h3>
  <!-- After the test mail its confirmation stands as one line below, so the spam check above stays in view. -->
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
    <Meldung art="warnung">Test-Mail und Freigabe gehen erst, wenn die Änderung unter „Text ändern“ berichtigt oder zurückgenommen ist.</Meldung>
  {/if}

  {#if tested}
    <p class="m-0 text-sm text-muted-foreground" role="status">
      {message?.art === 'ok' ? message.text : 'Test-Mail verschickt.'}
      <button type="button" class="ml-1 cursor-pointer border-0 bg-transparent p-0 py-1 text-sm font-normal underline underline-offset-4 hover:text-foreground disabled:opacity-50" disabled={busy} onclick={ontest}>Erneut senden</button>
    </p>
  {:else}
    {#if voided}<p class="m-0 text-sm" role="status">Sie haben den Entwurf nach der Test-Mail geändert. Der bisherige Code gilt nicht mehr: Schicken Sie sich eine neue Test-Mail.</p>{/if}
    <Button variant="outline" disabled={busy || blocked} onclick={ontest}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
    <p class="m-0 text-xs text-muted-foreground">Geht nur an {app.sitzung?.benutzer.email}. Darin steht der Code für {resume ? 'das Fortsetzen' : 'die Freigabe'}.</p>
  {/if}

  <!-- An error (e.g. a wrong code) comes first; the warning returns with the next test mail. -->
  {#if tested && senderWarning && message?.art !== 'fehler'}<Meldung art="warnung">{senderWarning} Senden geht trotzdem.</Meldung>{/if}

  {#if app.darf('versand.freigeben')}
    <form class="flex flex-col gap-3" onsubmit={onrelease} novalidate>
      <Feld id="code" titel="Code aus der Test-Mail">
        <Input id="code" inputmode="numeric" autocomplete="one-time-code" maxlength={6} bind:value={code} disabled={!tested || blocked} />
      </Feld>
      <!-- Offered once there is a code: before that nothing can be released, and the column above stays readable. -->
      {#if !resume && tested}<WhenFields bind:value={sendTime} />{/if}
      <Button type="submit" class="h-auto min-h-9 py-1.5 whitespace-normal" disabled={busy || blocked || !tested || (nobody && !resume) || code.trim().length !== 6 || (!resume && !usable(sendTime))}>{resume || sendTime.when === 'now' ? label : pastTime(sendTime) || !usable(sendTime) ? 'Für später planen' : `Für ${spoken(sendTime)} planen`}</Button>
    </form>
  {:else}
    <p class="m-0 text-sm text-muted-foreground">{resume ? 'Fortsetzen' : 'Freigeben'} darf eine Person mit dem Recht „Versand freigeben“.</p>
  {/if}
  <p class="m-0 text-xs text-muted-foreground">{after}{!resume && sendTime.when === 'later' ? ' Bis dahin können Sie die Zeit ändern oder die Planung abbrechen.' : ''}</p>
</section>
