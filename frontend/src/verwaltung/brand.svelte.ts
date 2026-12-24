// Own look of the administration (name, logo, symbol, color of the whole installation); public, also on the sign-in page.
import { API } from './api.svelte';

export type Look = { name: string | null; color: string | null; has_logo: boolean; has_symbol: boolean };
export const brand = $state<Look & { version: number }>({ name: null, color: null, has_logo: false, has_symbol: false, version: 0 });

export async function loadBrand() {
  try {
    const r = await fetch(`${API}/branding`);
    if (r.ok) {
      Object.assign(brand, (await r.json()) as Look);
      // Only a chosen color replaces the action color of the look; theme.css always carries one.
      document.documentElement.toggleAttribute('data-own-color', !!brand.color);
    }
  } catch {
    // Without an answer the program's own marks stay.
  }
}

/** After a change: new pictures, symbol and colors without reloading the page. */
export function refreshBrandAssets() {
  brand.version += 1;
  const theme = document.querySelector<HTMLLinkElement>('link[href^="/admin/theme.css"]');
  if (theme) theme.href = `/admin/theme.css?v=${Date.now()}`;
}

export const logoSrc = () => (brand.has_logo ? '/admin/branding/logo' : '/admin/icon/kachel.svg') + (brand.version ? `?v=${brand.version}` : '');
