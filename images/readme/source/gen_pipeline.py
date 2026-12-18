"""Generate the README's request-pipeline diagram (pipeline-dark.svg, pipeline-light.svg).

Every fact comes from docs/src/security-layers.md ("What generated applications
already have" and "Recommended production composition") and
docs/src/testing-your-app.md. Run: python3 images/readme/source/gen_pipeline.py
"""
import pathlib

OUT = pathlib.Path(__file__).resolve().parent.parent

THEME = {
    "dark": dict(bg="#070b16", bg2="#0d1428", panel="#111827", border="#334155",
                 title="#f8fafc", text="#cbd5e1", muted="#94a3b8", arrow="#64748b"),
    "light": dict(bg="#ffffff", bg2="#f1f5f9", panel="#ffffff", border="#cbd5e1",
                  title="#0f172a", text="#334155", muted="#64748b", arrow="#94a3b8"),
}

# (title, detail, accent)
STAGES = [
    ("Request", "browser or API client", "#64748b"),
    ("Secure headers", "CSP with a nonce per request", "#f97316"),
    ("WAF", "refuses in staging and production", "#ef4444"),
    ("CSRF", "double-submit token on writes", "#eab308"),
    ("Your handler", "your auth and ownership rules", "#22c55e"),
]

GENERATED = "Generated with every project: a smoke test of each page, security tests and a CI workflow (Clippy, tests, cargo audit, secret scan; skip it with --no-ci)"
NOTE = "Server applies these layers in every starter. In development the WAF only logs; CORS is added when you configure origins."

W, H = 1440, 330
BOX_W, BOX_H, GAP, TOP = 250, 112, 34, 92


def svg(theme: str) -> str:
    t = THEME[theme]
    left = (W - (len(STAGES) * BOX_W + (len(STAGES) - 1) * GAP)) // 2
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-labelledby="t d">',
        '<title id="t">What a request passes through in a new Rullst project</title>',
        '<desc id="d">A request passes through secure headers with a per-request CSP nonce, the WAF, '
        'which refuses suspicious requests in staging and production, and CSRF protection before it '
        'reaches your handler, where your own authentication and ownership rules run. '
        + NOTE + ' ' + GENERATED + '.</desc>',
        '<style>text{font-family:Inter,"Segoe UI",-apple-system,"Helvetica Neue",Arial,sans-serif}</style>',
        f'<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{t["bg"]}"/>'
        f'<stop offset="1" stop-color="{t["bg2"]}"/></linearGradient>'
        f'<marker id="a" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto">'
        f'<path d="M0 0L10 5L0 10z" fill="{t["arrow"]}"/></marker></defs>',
        f'<rect width="{W}" height="{H}" rx="24" fill="url(#bg)"/>',
        f'<text x="{W // 2}" y="52" text-anchor="middle" font-size="26" font-weight="800" fill="{t["title"]}">'
        'What a request passes through in a new Rullst project</text>',
    ]
    for index, (title, detail, accent) in enumerate(STAGES):
        x = left + index * (BOX_W + GAP)
        parts.append(f'<rect x="{x}" y="{TOP}" width="{BOX_W}" height="{BOX_H}" rx="16" fill="{t["panel"]}" stroke="{t["border"]}"/>')
        parts.append(f'<rect x="{x + 18}" y="{TOP}" width="{BOX_W - 36}" height="4" rx="2" fill="{accent}"/>')
        parts.append(f'<text x="{x + BOX_W // 2}" y="{TOP + 48}" text-anchor="middle" font-size="21" font-weight="700" fill="{t["title"]}">{title}</text>')
        parts.append(f'<text x="{x + BOX_W // 2}" y="{TOP + 80}" text-anchor="middle" font-size="14" fill="{t["text"]}">{detail}</text>')
        if index:
            ax = x - GAP + 6
            parts.append(f'<line x1="{ax}" y1="{TOP + BOX_H // 2}" x2="{x - 6}" y2="{TOP + BOX_H // 2}" stroke="{t["arrow"]}" stroke-width="2.5" marker-end="url(#a)"/>')
    parts.append(f'<text x="{W // 2}" y="{TOP + BOX_H + 44}" text-anchor="middle" font-size="15.5" fill="{t["muted"]}">{NOTE}</text>')
    parts.append(f'<rect x="{left}" y="{TOP + BOX_H + 70}" width="{W - 2 * left}" height="44" rx="12" fill="{t["panel"]}" stroke="{t["border"]}"/>')
    parts.append(f'<text x="{W // 2}" y="{TOP + BOX_H + 98}" text-anchor="middle" font-size="15.5" font-weight="600" fill="{t["text"]}">{GENERATED}</text>')
    parts.append('</svg>')
    return "\n".join(parts) + "\n"


if __name__ == "__main__":
    for name in THEME:
        (OUT / f"pipeline-{name}.svg").write_text(svg(name), encoding="utf-8")
        print(f"wrote {OUT / f'pipeline-{name}.svg'}")
