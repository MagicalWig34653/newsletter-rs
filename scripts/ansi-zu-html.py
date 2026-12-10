#!/usr/bin/env python3
"""Wandelt die Ausgabe von `tmux capture-pane -e -p` (ANSI) in eine HTML-Seite, die wie ein Terminal aussieht.
Aufruf: ansi-zu-html.py EINGABE.ans AUSGABE.html hell|dunkel [TITEL]
Die Farben stehen als Variablen im Kopf; hell und dunkel unterscheiden sich nur im Fensterhintergrund und in der
Grundfarbe, wie bei einem Terminal mit hellem oder dunklem Profil."""
import html
import re
import sys

PAL = ["#000000", "#c91b00", "#00a600", "#c7c400", "#0225c7", "#c930c7", "#00a6b2", "#c7c7c7"]
HELL = ["#8a8a8a", "#ff6e67", "#5ffa68", "#fffc67", "#6871ff", "#ff77ff", "#60fdff", "#ffffff"]


def farbe(n):
    if n < 8:
        return PAL[n]
    if n < 16:
        return HELL[n - 8]
    if n < 232:
        n -= 16
        w = [0, 95, 135, 175, 215, 255]
        return "#%02x%02x%02x" % (w[n // 36], w[(n // 6) % 6], w[n % 6])
    g = 8 + (n - 232) * 10
    return "#%02x%02x%02x" % (g, g, g)


def zeilen(text):
    fg = bg = None
    fett = unterstrichen = invers = False
    aus = []
    for zeile in text.rstrip("\n").split("\n"):
        teile = re.split(r"(\x1b\[[0-9;]*m)", zeile)
        h = ""
        for t in teile:
            m = re.fullmatch(r"\x1b\[([0-9;]*)m", t)
            if m:
                c = [int(x or 0) for x in m.group(1).split(";")]
                i = 0
                while i < len(c):
                    k = c[i]
                    if k == 0:
                        fg = bg = None
                        fett = unterstrichen = invers = False
                    elif k == 1:
                        fett = True
                    elif k == 4:
                        unterstrichen = True
                    elif k == 7:
                        invers = True
                    elif k == 22:
                        fett = False
                    elif k == 24:
                        unterstrichen = False
                    elif k == 27:
                        invers = False
                    elif 30 <= k <= 37:
                        fg = farbe(k - 30)
                    elif 90 <= k <= 97:
                        fg = farbe(k - 90 + 8)
                    elif 40 <= k <= 47:
                        bg = farbe(k - 40)
                    elif 100 <= k <= 107:
                        bg = farbe(k - 100 + 8)
                    elif k == 39:
                        fg = None
                    elif k == 49:
                        bg = None
                    elif k in (38, 48) and i + 2 < len(c) and c[i + 1] == 5:
                        if k == 38:
                            fg = farbe(c[i + 2])
                        else:
                            bg = farbe(c[i + 2])
                        i += 2
                    i += 1
                continue
            if not t:
                continue
            f, b = fg, bg
            if invers:
                f, b = (bg or "var(--bg)"), (fg or "var(--fg)")
            st = []
            if f:
                st.append(f"color:{f}")
            if b:
                st.append(f"background:{b}")
            if fett:
                st.append("font-weight:700")
            if unterstrichen:
                st.append("text-decoration:underline")
            e = html.escape(t)
            h += f'<span style="{";".join(st)}">{e}</span>' 
        aus.append(h)
    return aus


def main():
    src, dst, modus = sys.argv[1:4]
    titel = sys.argv[4] if len(sys.argv) > 4 else "Terminal"
    text = open(src, encoding="utf-8").read()
    dunkel = modus == "dunkel"
    bg, fg, leiste = ("#1e1e1e", "#e6e6e6", "#323232") if dunkel else ("#fbfbfb", "#1f1f1f", "#e4e4e4")
    körper = "\n".join(zeilen(text))
    open(dst, "w", encoding="utf-8").write(f"""<!doctype html><html lang="de"><meta charset="utf-8">
<style>
:root{{--bg:{bg};--fg:{fg}}}
body{{margin:0;padding:24px;background:{'#0f0f0f' if dunkel else '#d9dde3'};display:inline-block}}
.fenster{{border-radius:10px;overflow:hidden;box-shadow:0 8px 30px #0006;background:var(--bg)}}
.leiste{{background:{leiste};color:{'#aaa' if dunkel else '#555'};font:12px -apple-system,system-ui,sans-serif;padding:8px 14px;display:flex;gap:8px;align-items:center}}
.leiste i{{width:11px;height:11px;border-radius:50%;display:inline-block}}
pre span{{display:inline-block;vertical-align:top;height:1.25em;white-space:pre}}
pre{{margin:0;padding:12px 14px;color:var(--fg);font:14px/1.25 Menlo,"DejaVu Sans Mono",monospace;white-space:pre}}
</style><body><div class="fenster"><div class="leiste"><i style="background:#ff5f57"></i><i style="background:#febc2e"></i><i style="background:#28c840"></i><span style="margin-left:8px">{html.escape(titel)}</span></div><pre>{körper}</pre></div></body></html>""")


main()
