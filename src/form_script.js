// Sign-up forms of this newsletter: one `<script src=".../embed/v1.js" async>` per page fills every
// `[data-newsletter-form]` with its fields and sets up every form whose `action` points here, wherever it stands and
// whenever it appears.
// The path carries the contract with the markup: an incompatible change gets a new path, v1 stays.
(() => {
  const self = document.currentScript;
  // A real script element only: `<img name="currentScript">` in a page's content would otherwise choose the address
  // everything else is loaded from (DOM clobbering).
  if (self?.tagName !== "SCRIPT" || !self.src) return;
  const base = self.src.split(/[?#]/)[0].replace(/\/embed\/v1\.js$/, "");
  const ways = `${base}/api/ways/`;
  // The line may stand on a page several times: the first copy does the work.
  const registry = (window.nlForms ??= {});
  if (registry[base]) return;
  const ready = (registry[base] = new WeakSet());
  let ids = 0;

  const setup = (form) => {
{FIELD_CHECK}  const submit = form.querySelector(".nl-submit");
  let check = null;
  const turnstile = form.querySelector(".nl-turnstile");
  const own = form.querySelector(".nl-check");
  // A copy of a set-up form (sliders, popups) brings the old widget along: start empty.
  (turnstile ?? own)?.replaceChildren();
  if (turnstile) {
{TURNSTILE_LOADER}  check = { key: "turnstile", getToken, resetToken };
  } else if (own) {
{PROTECTION_LOADER}  check = { key: "check", getToken, resetToken };
  }
  // The person may be in the form already when the script arrives.
  if (check && form.contains(document.activeElement)) start().catch(() => {});
{SUBMIT}  };

  /** Whether the form posts to this newsletter. */
  const ours = (form) => {
    const action = form.getAttribute("action");
    if (!action) return false;
    try {
      return new URL(action, document.baseURI).href.startsWith(ways);
    } catch {
      return false;
    }
  };
  // Older embed codes name their form `nl-<identifier>` and bring their own script: that one keeps the form.
  const hasOwnScript = (form) =>
    form.id === `nl-${form.getAttribute("action").split("/").pop()}` &&
    (form.noValidate ||
      [...document.scripts].some((s) => !s.src && s.text.includes(`getElementById("${form.id}")`)));
  // Complete only: a form that is still being built is taken at the next change.
  const whole = (form) =>
    form.querySelector(".nl-status") && form.querySelector(".nl-submit") &&
    form.elements.email && form.elements.consent;

  // The fields come as a list of names, attributes, styles and texts, built one by one: nothing in it is read as HTML.
  const build = (part) => {
    if (typeof part === "string") return document.createTextNode(part);
    const [name, attributes, styles, children] = part;
    const element = document.createElement(name);
    for (const [key, value] of attributes) element.setAttribute(key, value);
    for (const [key, value] of styles) element.style.setProperty(key, value);
    element.append(...children.map(build));
    return element;
  };
  const answers = new Map();
  const partsOf = (id) => {
    if (!answers.has(id)) {
      answers.set(id, fetch(`${base}/embed/forms/${encodeURIComponent(id)}`, { credentials: "omit" })
        .then((answer) => (answer.ok ? answer.json() : Promise.reject(answer.status)))
        .then((answer) => answer.parts));
    }
    return answers.get(id);
  };
  // What stands in the page is kept until the fields are there, and for good when they do not come.
  const fill = async (place) => {
    try {
      const id = place.dataset.newsletterForm;
      const parts = await partsOf(id);
      const form = document.createElement("form");
      form.className = "nl-form";
      form.method = "post";
      form.action = ways + encodeURIComponent(id);
      for (const [key, value] of {FORM_STYLE}) form.style.setProperty(key, value);
      form.append(...parts.map(build));
      place.replaceChildren(form);
      place.style.minHeight = "";
      scan();
    } catch {}
  };

  const scan = () => {
    for (const place of document.querySelectorAll("[data-newsletter-form]")) {
      if (ready.has(place)) continue;
      ready.add(place);
      fill(place);
    }
    for (const form of document.querySelectorAll("form.nl-form")) {
      if (ready.has(form) || !ours(form) || !whole(form) || hasOwnScript(form)) continue;
      ready.add(form);
      // The message line needs an id of its own: the field with a mistake points to it.
      const line = form.querySelector(".nl-status");
      if (!line.id || document.getElementById(line.id) !== line) {
        do line.id = `nl-status-${++ids}`;
        while (document.getElementById(line.id) !== line);
      }
      setup(form);
    }
  };
  const run = () => {
    scan();
    new MutationObserver(scan).observe(document.documentElement, {
      childList: true, subtree: true, attributes: true, attributeFilter: ["action", "class"],
    });
  };
  // After the document is read, so the scripts of older embed codes have run first.
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", run, { once: true });
  else run();
})();
