// Appended to the served widget script (card 4E74AE45): the status line setting of the administration reaches every
// embed code of a form without a new snippet. An own data-status on the element wins; errors show in any case.
(() => {
  "use strict";

  const widget = window.turnstile;
  const render = widget.render;
  const setting = new URL("v1/status-line", document.currentScript.src);
  const unseen = "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap";
  const seen = new WeakSet();

  // Undoes what keeps the check invisible in the embed code.
  function show(box, form) {
    box.style.cssText = "min-height:1.5em;min-height:1lh";
    const tidy = () => {
      // The form's own message line, if the embed code has one.
      const line = form.querySelector(".nl-status");
      for (const note of box.querySelectorAll(":scope > span")) {
        // A span that is not the widget's line is the form's announcement for screen readers. An error the message
        // line already shows is not shown twice.
        const hide = !note.classList.contains("torwache-status") ||
          (!!note.textContent && line?.textContent === note.textContent);
        if (hide) note.style.cssText = unseen;
        else note.style.cssText = "";
      }
    };
    new MutationObserver(tidy).observe(form, { subtree: true, childList: true, characterData: true });
    tidy();
  }

  widget.render = (target, options = {}) => {
    const element = typeof target === "string" ? document.querySelector(target) : target;
    const form = element?.closest("form.nl-form[id^='nl-']");
    // Only embed codes of forms; the signup page brings its setting along itself.
    if (!form || seen.has(element)) return render(target, options);
    seen.add(element);
    const own = options.status ?? element.getAttribute("data-status");
    const id = render(element, own === null ? { ...options, status: "screen-reader" } : options);
    if (own === null) {
      setting.searchParams.set("form", form.id.slice(3));
      fetch(setting, { credentials: "omit" })
        .then((response) => response.json())
        .then((answer) => answer.visible === true && show(element, form))
        // Without an answer the line stays hidden; errors show all the same.
        .catch(() => {});
    } else if (own !== "screen-reader") {
      show(element, form);
    }
    return id;
  };
})();
