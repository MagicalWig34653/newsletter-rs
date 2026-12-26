import { onDestroy, onMount } from 'svelte';
import { leave } from './api.svelte';

/** Asks before unsaved input of the page is dropped: menu, links, back, sign-out, newsletter switch, closing the tab. */
export function askBeforeLeaving(dirty: () => boolean) {
  const question = () => !dirty() || confirm('Ihre Änderungen sind noch nicht gespeichert. Trotzdem verlassen?');
  const unload = (e: BeforeUnloadEvent) => {
    if (!leave.agreed && dirty()) e.preventDefault();
  };
  onMount(() => {
    leave.ask = question;
    window.addEventListener('beforeunload', unload);
  });
  onDestroy(() => {
    if (leave.ask === question) leave.ask = null;
    window.removeEventListener('beforeunload', unload);
  });
}
