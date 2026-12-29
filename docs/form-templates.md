# HTML of the sign-up forms

One HTML template per newsletter; a form may have its own HTML instead. The website holds two lines of code and asks
the program for the fields, so a change shows there without embedding the code again (card 656D40E8).

Code: `src/form_html.rs` (check and render), `src/form_templates.rs` (drafts, versions, publishing, preview),
`src/form_look.rs` (styles of the website for the preview), `src/form_script.js` (browser part),
`src/verwaltung/form_templates.rs` (administration), `src/mcp/form_templates.rs` (assistant),
`migrations/0101_form_templates.sql` (storage).

## Placeholders

| Placeholder | Comes from | Where it may stand |
|---|---|---|
| `{{heading}}` | form | text |
| `{{button_label}}` | form, else “Anmelden” | text |
| `{{consent_text}}` | form, else the sentence of the program; stored with each sign-up | text |
| `{{privacy_url}}` | form, else newsletter | only as the whole `href` of a link |

`<div class="nl-check"></div>` marks the place of the bot check; without it the check stands before the button.
A link to the privacy page and a heading vanish when nothing is entered for them. Values are always text, never markup.
At most 20,000 characters. What is allowed is decided by the lists in `form_html.rs`: everything else is refused with a
sentence and a line number.

## Rules

- The HTML is stored as typed and checked every time it is previewed, published or delivered. The result of the check is
  a tree of names, attributes and styles; HTML as typed never reaches a page.
- The script puts the fields into a `<form>` of its own with `contain: paint` (`form_html::FORM_STYLE`): nothing in the form
  is painted or clickable outside of it, whatever its styles or the classes of the website say.
- In the label of the consent stand only the box and elements for text (`form_html::CONSENT_TEXT`), at most one of them
  empty (for a drawn box), and at most five `<br>`. The label stands in no heading and no `<legend>`.
- Around and in this label only a short list of styles is allowed (`form_html::CONSENT_PROPERTIES`, `room`): borders, spacing,
  weight, slant and alignment of the text, `max-width` from 200 px, `display` block or a flexible column. In the label
  also a flexible row, `align-items`, `flex:1` on the text, and a width for the box or an empty element. Spacing and borders
  take 160 px in all, up, down, left and right together; lists (40 px) and a `<fieldset>` (48 px) count without any style.
  Lengths are in px, pt, em or rem; a value not known here is refused. Around the label nothing takes its width from its
  content: no `width`, no box in a line; a `<fieldset>` gets `min-width:0`. Colours, sizes and widths go through classes.
- `{{consent_text}}` comes before any other text in its label, and with other text there neither `style` nor `dir` may
  arrange the label. The system puts the label on top and lets long words in it break.
- All of this makes hiding the sentence harder, it does not prevent it: classes of the website and areas in the colour of
  the text can still do it.
- Delivery falls back when the check fails: own HTML of the form, template of the newsletter, shipped template.
- A form has `field_source`: `website` (as before, the fields stand in the page) or `system` (the page asks for them).
  Existing forms stay on `website`; their code does not change. PHP forms have no HTML here.
- Looking and previewing need `kontakte.lesen`, changing `forms.edit_html`. Publishing and going back to the newsletter's
  template ask for the passkey again; over MCP they need `confirm: true`. Both need the `revision` the person saw.
- Every published version stays stored as proof of what people saw, until the form is deleted; the last 30 are offered for
  going back. Restoring makes a draft.

## Administration

`{target}` is `newsletter` or the number of a form. Every changing call answers with the state below.

| Call | Body | Does |
|---|---|---|
| `GET /admin/api/form-templates/{target}` | – | state |
| `POST /admin/api/form-templates/{target}` | `html`, `revision` | saves the draft, also with mistakes |
| `POST …/{target}/preview` | `html`, `state` (`empty`, `error`, `sent`) | `{url, problems}`; `url` is a page for a frame (`sandbox="allow-same-origin"`), without scripts |
| `POST …/{target}/discard` | `revision` | drops the draft |
| `POST …/{target}/publish` | `revision` (required) | draft to the websites (asks for the passkey) |
| `POST …/{target}/restore` | `version`, `revision` | version becomes the draft |
| `POST …/{target}/use-newsletter` | `revision` (required) | form uses the newsletter's template again (asks for the passkey) |
| `POST /admin/api/form-look` | `url` | reads the styles of a page of the newsletter's website: `{page_url, host, missing}` |

State:

```json
{
  "form": {"id": 7, "name": "Startseite", "effect": "changes"},
  "html": "…", "has_draft": true, "draft_saved_at": "2026-12-29T14:00:00", "draft_saved_by": "…",
  "published": true, "published_at": "…", "published_by": "…", "own_in_use": true,
  "revision": "…",
  "problems": [{"line": 3, "text": "…"}],
  "versions": [{"id": 1, "published_at": null, "published_by": null}],
  "forms": [{"id": 7, "name": "Startseite", "effect": "own_template"}],
  "look": {"page_url": "https://www.example.test/", "host": "www.example.test", "missing": []},
  "hosts": ["www.example.test"]
}
```

`form` is `null` for the newsletter's template, `look` until one was loaded. `published_at: null` in a version is the
shipped template. Times are UTC. `effect` says what publishing the newsletter's template means for a form: `changes`,
`not_embedded` (the two lines are not on the website yet), `on_website` (its fields stand there), `own_template`.

Refusals: 422 `{fehler, field: "html", problems}` or `{fehler, field: "url"}`; 409 `{fehler, conflict: true}` when
someone else changed it since `revision`, or it is missing where required; 409 `{fehler}` when the step does not fit; 403 without the right.

The forms themselves (`/admin/api/ways`) additionally take and return `field_source`, `heading`, `button_label` and
`consent_text`; they also return `embed_seen_at` and `own_template`.

## Websites

- `<div data-newsletter-form="{public id}">…</div><script src="https://…/embed/v1.js" async></script>`. What stands in the
  `div` is shown until the form is there and stays when it cannot be loaded.
- `GET /embed/forms/{public id}` → `{"parts": […]}`, readable from every website. A part is a text or
  `[name, [[attribute, value], …], [[style, value], …], [parts]]`. The script builds the elements one by one; nothing is
  interpreted as HTML. The first request from a website sets `embed_seen_at`.

## Assistant (MCP)

`form_template`, `form_template_save`, `form_template_discard`, `form_template_publish`, `form_template_restore`,
`form_template_use_newsletter`, `form_template_look`; `optin_way_save` takes the four fields of the form.
