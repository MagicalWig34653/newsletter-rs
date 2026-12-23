import { MediaQuery } from 'svelte/reactivity';

/** Below the `sm` breakpoint: pages are shortened there (assigning behind „Bearbeiten“, roles closed). */
export const phone = new MediaQuery('max-width: 639px');
