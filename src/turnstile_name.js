// End of the served protection script: whose `window.turnstile` is from here on.
if (before) window.turnstile = before;
else if (document.querySelector('.nl-turnstile, script[src^="https://challenges.cloudflare.com/turnstile/"]')) {
  // Turnstile forms need the name free, embed codes of the check from before 21.12. read it: right after this script
  // has loaded, or every 50 ms while it loads. So it is lent for a moment. Without the script element such a code
  // that is used later loads its own copy and gets the name again.
  const own = window.turnstile;
  const script = document.currentScript;
  setTimeout(() => {
    script.remove();
    if (window.turnstile === own) delete window.turnstile;
  }, 200);
}
