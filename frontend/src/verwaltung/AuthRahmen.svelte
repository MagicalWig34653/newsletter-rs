<script lang="ts">
  // Rahmen der Anmeldeseiten nach dem Vorbild von thermoctl-fleet (templates/ui/login.html, static/ui/auth.css):
  // links Bild und Versprechen, rechts das Formular. Auf schmalen Anzeigen bleibt nur die rechte Seite.
  import { Lock, Mail, ShieldCheck } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  let { children }: { children: Snippet } = $props();
</script>

{#snippet marke()}
  <div class="marke">
    <span class="zeichen" aria-hidden="true"><Mail size={23} /></span>
    <span><strong>newsletter</strong><small>VERWALTUNG</small></span>
  </div>
{/snippet}

<div class="rahmen">
  <aside class="bild">
    {@render marke()}
    <div class="werbung">
      <p class="vorzeile">Für alles, was Ihre Leserinnen und Leser lesen.</p>
      <p class="schlagzeile">Ihre Newsletter.<br />Ein guter Eindruck.<br /><span>Ein klarer Überblick.</span></p>
      <p class="darunter">Damit Sie wissen, wer was bekommt.<br />Und wo etwas Ihre Aufmerksamkeit braucht.</p>
    </div>
    <svg class="zeichnung" viewBox="115 750 895 390" aria-hidden="true">
      <circle class="sonne" cx="661" cy="946" r="184" />
      <path class="linie" d="M121 1132H1001" />
      <rect class="blatt" x="241" y="906" width="380" height="223" rx="16" />
      <path class="linie" d="M245 913 431 1046 617 913" />
      <rect class="strich" x="305" y="982" width="80" height="10" rx="5" />
      <rect class="strich" x="305" y="1010" width="52" height="10" rx="5" />
      <g transform="rotate(8 796 1022)">
        <rect class="blatt" x="646" y="932" width="300" height="180" rx="14" />
        <path class="linie" d="M650 936 796 1040 942 936" />
      </g>
      <rect class="blatt" x="865" y="970" width="92" height="159" rx="20" />
      <circle class="punkt" cx="911" cy="1042" r="24" />
      <path class="haken" d="M898 1042l9 9 17-18" />
      <rect class="blatt" x="421" y="802" width="300" height="68" rx="34" />
      <circle class="gut-grund" cx="461" cy="836" r="18" />
      <path class="gut" d="M452 836l7 7 12-13" />
      <text x="497" y="845">Alles zugestellt.</text>
    </svg>
    <div class="unten">
      <ShieldCheck size={21} aria-hidden="true" />
      <div><strong>Adressen bleiben auf diesem Server.</strong><span>Berichte und Protokolle enthalten keine Adressen.</span></div>
    </div>
  </aside>

  <div class="seite">
    <div class="marke-klein">{@render marke()}</div>
    <main class="inhalt">{@render children()}</main>
    <footer>
      <span>newsletter · Alles im Blick.</span>
      <span class="schutz"><Lock size={13} aria-hidden="true" />Geschützter Zugang</span>
    </footer>
  </div>
</div>

<style>
  .rahmen {
    --marke: var(--akzent, #0054a3);
    --grund: color-mix(in oklab, var(--akzent, #0054a3) 9%, var(--background));
    --strich: color-mix(in oklab, var(--akzent, #0054a3) 35%, var(--background));
    --kreis: color-mix(in oklab, var(--akzent, #0054a3) 15%, var(--background));
    min-height: 100svh;
    display: grid;
    grid-template-columns: minmax(430px, 1fr) minmax(500px, 1fr);
  }
  :global(.dark) .rahmen {
    --marke: color-mix(in oklab, var(--akzent, #0054a3) 70%, white);
    --grund: color-mix(in oklab, var(--akzent, #0054a3) 22%, var(--background));
    --strich: color-mix(in oklab, var(--akzent, #0054a3) 70%, white 8%);
    --kreis: color-mix(in oklab, var(--akzent, #0054a3) 45%, var(--background));
  }
  .bild {
    display: flex;
    flex-direction: column;
    padding: 43px 55px 31px;
    overflow: hidden;
    background: var(--grund);
  }
  .marke {
    display: flex;
    align-items: center;
    gap: 11px;
  }
  .zeichen {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: var(--akzent, #0054a3);
    color: var(--auf-akzent, #fff);
  }
  .marke strong {
    display: block;
    font-size: 20px;
    font-weight: 650;
    letter-spacing: -0.8px;
    line-height: 1.15;
  }
  .marke small {
    display: block;
    font-size: 10px;
    letter-spacing: 2.3px;
    color: var(--muted-foreground);
  }
  .werbung {
    width: 100%;
    max-width: 425px;
    margin: clamp(70px, 12vh, 135px) auto 0;
  }
  .vorzeile {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 1.8px;
    text-transform: uppercase;
    color: var(--muted-foreground);
  }
  .schlagzeile {
    font-size: clamp(36px, 3.1vw, 49px);
    line-height: 1.15;
    letter-spacing: -1.9px;
    font-weight: 600;
    margin: 0;
  }
  .schlagzeile span {
    color: var(--marke);
  }
  .darunter {
    font-size: 13px;
    line-height: 1.8;
    margin: 22px 0 0;
    color: var(--muted-foreground);
  }
  .zeichnung {
    width: 100%;
    max-width: 510px;
    max-height: 305px;
    margin: 15px auto 8px;
  }
  .sonne {
    fill: var(--kreis);
  }
  .linie {
    fill: none;
    stroke: var(--strich);
    stroke-width: 4;
  }
  .blatt {
    fill: var(--background);
    stroke: var(--strich);
    stroke-width: 4;
  }
  .strich,
  .punkt {
    fill: var(--kreis);
  }
  .haken,
  .gut {
    fill: none;
    stroke: var(--marke);
    stroke-width: 6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .gut {
    stroke: var(--ok);
  }
  .gut-grund {
    fill: color-mix(in oklab, var(--ok) 14%, var(--background));
  }
  .zeichnung text {
    fill: var(--foreground);
    font-size: 26px;
  }
  .unten {
    display: flex;
    gap: 11px;
    margin-top: auto;
    padding-top: 21px;
    border-top: 1px solid var(--border);
    font-size: 12px;
  }
  .unten :global(svg) {
    flex: none;
    color: var(--marke);
  }
  .unten strong,
  .unten span {
    display: block;
  }
  .unten span {
    color: var(--muted-foreground);
  }
  .seite {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 39px 45px 26px;
  }
  .marke-klein {
    display: none;
  }
  .inhalt {
    width: 100%;
    max-width: 355px;
    margin: auto;
    padding: 55px 0;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 6px 16px;
    font-size: 11px;
    color: var(--muted-foreground);
  }
  .schutz {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  /* Bausteine der Seiten im rechten Teil. */
  .inhalt :global(h1) {
    font-size: 32px;
    margin: 0;
  }
  .inhalt :global(.einleitung) {
    font-size: 14px;
    line-height: 1.8;
    margin: 12px 0 27px;
    color: var(--muted-foreground);
  }
  .inhalt :global(.meldung) {
    margin: 16px 0 20px;
  }
  .inhalt :global(.knopf) {
    width: 100%;
    height: auto;
    min-height: 45px;
    padding-block: 8px;
    border-radius: 7px;
    font-size: 14px;
    font-weight: 550;
    white-space: normal;
    text-wrap: balance;
  }
  .inhalt :global(.knopf-marke:not(:disabled)) {
    background: var(--akzent, #0054a3);
    color: var(--auf-akzent, #fff);
  }
  .inhalt :global(.knopf-marke:not(:disabled):hover) {
    background: var(--akzent-hover, #004283);
  }
  .inhalt :global(.hinweis) {
    margin: 9px 0 0;
    text-align: center;
    font-size: 12px;
    color: var(--muted-foreground);
    text-wrap: balance;
  }
  .inhalt :global(.trenner) {
    display: flex;
    align-items: center;
    gap: 13px;
    margin: 23px 0 10px;
    font-size: 12px;
    color: var(--muted-foreground);
  }
  .inhalt :global(.trenner::before),
  .inhalt :global(.trenner::after) {
    content: '';
    flex: 1;
    border-top: 1px solid var(--border);
  }
  .inhalt :global(.symbol) {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    margin-bottom: 18px;
    border-radius: 12px;
    background: var(--grund);
    color: var(--marke);
  }

  @media (min-width: 1550px) {
    .bild {
      padding-inline: 75px;
    }
    .inhalt {
      max-width: 380px;
    }
  }
  @media (min-width: 861px) and (max-height: 800px) {
    .bild {
      padding-block: 28px 22px;
    }
    .werbung {
      margin-top: 40px;
    }
    .zeichnung {
      max-height: 220px;
    }
  }
  @media (max-width: 1100px) {
    .rahmen {
      grid-template-columns: minmax(320px, 0.9fr) minmax(410px, 1fr);
    }
    .bild {
      padding-inline: 34px;
    }
    .schlagzeile {
      font-size: 36px;
    }
  }
  @media (max-width: 860px) {
    .rahmen {
      grid-template-columns: minmax(0, 1fr);
    }
    .bild {
      display: none;
    }
    .seite {
      padding: 24px 24px 26px;
    }
    .marke-klein {
      display: block;
    }
    .inhalt {
      max-width: 380px;
      padding: 44px 0;
    }
  }
</style>
