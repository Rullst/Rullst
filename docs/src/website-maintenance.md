# Website maintenance and privacy boundaries

`https://rullst.win/` has one landing page, in English at `/` and in
Brazilian Portuguese at `/pt-br/`. Its source lives in this repository; two
deployments publish it:

| Address | Built by | Contents |
| --- | --- | --- |
| `https://rullst.win/`, `/privacy.html`, `/compare/`, `/pt-br/`, `/pt-br/privacy.html`, `/pt-br/comparar/`, `/assets/` | `Rullst/Rullst.github.io`, workflow `deploy.yml`, which runs this repository's site generator | The landing, privacy and comparison pages in both languages, the stylesheet, script and language-switcher flags |
| `https://rullst.win/Rullst/` | This repository's `pages.yml` | Only a redirect page to `https://rullst.win/`; nothing else moved |
| `https://rullst.win/Rullst/book/`, `/Rullst/benches/`, `/Rullst/images/`, `/Rullst/llms.txt` | This repository's `pages.yml` | The mdBook, the benchmark dashboards, images and the LLM text indexes |
| `https://rullst.win/Benchmarks/` | `Rullst/Benchmarks` | The cross-framework comparison (a separate project) |
| `gh-pages` branch in this repository | Benchmark workflow data | Criterion history consumed by the Pages build; not a development branch |

The pages are written by a Rust program in `site/` with Rullst's own `html!`
macro: the design and copy are its source. It is a package of its own
(`rullst-site`, `publish = false`, with its own `Cargo.lock` and an empty
`[workspace]` table), outside the framework workspace and
`.github/release-order.json`, so it is never published and the workspace build
never compiles it. It depends on the published `rullst` crate, pinned exactly
in `site/Cargo.toml`, rather than on this repository's path: the website then
builds the same way whatever `main`'s workspace contains, a dependency change in
the framework cannot break the site's `--locked` build, and the version the
footer names is a release anyone can install. Moving the site to a newer
Rullst is a change to that pin and to `site/Cargo.lock`.

| Source | Published at |
| --- | --- |
| `site/src/pages/landing/en_top.rs`, `en_bottom.rs` | `/` |
| `site/src/pages/landing/pt_top.rs`, `pt_bottom.rs` | `/pt-br/` |
| `site/src/pages/landing/art.rs` | the landing's illustrations, shared by both languages |
| `site/src/pages/landing/mod.rs`, `site/src/pages/blocks.rs` | markup both languages share: the Included and example cards, head links, language switcher, static-page navigation and comparison topics |
| `site/src/pages/made_with.rs` | the Made with Rullst card and footer line |
| `site/src/pages/privacy/en.rs`, `pt.rs` | `/privacy.html`, `/pt-br/privacy.html` |
| `site/src/pages/compare/en.rs`, `pt.rs` | `/compare/`, `/pt-br/comparar/` |
| `site/src/benchmarks/` | the benchmark blocks of the landing and comparison pages |
| `docs/site.css`, `docs/site.js` | `/assets/site.css`, `/assets/site.js` (embedded by the generator) |
| `docs/flags/us.svg`, `docs/flags/br.svg` | `/assets/flags/` |
| `docs/redirect_template.html` | `/Rullst/` (copied by `pages.yml`) |

Text in the pages is written as `html!` string literals, which are the page's
own source and are written as they are (`&amp;` stays an entity); every value
that comes from data (benchmark results, page weights, versions) is
interpolated with `{…}` and escaped by `html!`.

Change both languages in the same pull request: `validate-site.py` fails when
the two landing pages differ in section ids, external links (apart from the
listed language counterparts, such as the Academy's `/pt-BR` pages) or
integration names, or when the privacy pages differ in section ids or
external links. The interface text that `site.js` writes (copy status, intro
and Academy buttons) is chosen by the page's `<html lang>`. The documentation
and the benchmark dashboards exist in English only; the Portuguese page says
so and links to them.

Preserve the footer dedication and the release notice and keep it current: the
12.x line reached end of life on 16 October 2026, v13 is in prerelease until
13.0.0, and v5 is end of life. The install command must pin the current
`cargo-rullst` version; the validator checks it. Use actual source and release
evidence for claims; do not hardcode aspirational coverage, scorecard, speed or
certification values. The Integrations section lists exactly the entries of
README.md's Integrations table (the validator compares them item by item), and
MongoDB, DuckDB and Qdrant appear only as recipes. Integrations are named in
plain text: a third-party logo may appear only where that brand's published
guidelines allow it to indicate an integration, and the pull request that adds
it names the guideline.

## The landing page

The landing's sections come in this order, with the same ids in both
languages: the first screen (the "suite" framing with the maintainer's slogan and the
optional packages around the framework in one sentence, the install command,
the animated concept illustration labelled as not live telemetry, and three
proof points), `#live-applications` (the Made with Rullst card),
`#performance`, `#security` (with the `#verification` list), `#included`,
`#integrations`, `#examples` (with the `#made-with` card), `#academy` and
`#community`, then the release notice. The validator checks the order, the
sentence, the install command, the illustration and the three proof points;
the browser test checks that the install command and the illustration fit in a
1440 × 1100 first screen, and that every animation stops under reduced motion.

- **The first screen** has the eyebrow "The open-source Rust framework suite"
  and one lede that starts with the maintainer's slogan, "Because With Rullst,
  We Rule!" (kept in English on the Portuguese page), then says what the suite
  is (a full-stack Rust framework suite: web apps on Axum and SQLx with Blank,
  API and SaaS starters) and names the parts around it, each an optional
  Extension package linked to its documentation: AI (`crates/ai`), payments
  (`crates/capital`), mail (`crates/mail`), messaging (`crates/messaging`),
  IoT devices (`crates/iot`), learning platforms (the Labs runner contract)
  and privacy (the `rullst-privacy` README). The validator requires the line
  and its seven links in both languages. Name only parts whose documentation
  and [maturity tier](maturity.md) support them.
- **Made with Rullst** (`#made-with`, in its own `#live-applications` section
  right after the first screen) lists the
  maintainer's applications that are live and built with Rullst: Rullst
  Academy, Capoeira Vene, vene.win, the Rullst/Benchmarks results website and
  these pages, each with a link and one line taken from its own front page
  (checked on 22 November 2026; no figures). The card says that Academy,
  capoeira and vene.win run on one Oracle Ampere A1 Arm machine and that the
  two static websites are on GitHub Pages. Recheck the lines when an
  application changes what it offers; add an application only when it is live
  and built with Rullst, and leave out any application the maintainer has not
  made public. The validator requires the five links in both languages.
- **The footer of every page** says "Made with Rullst <version>" (Portuguese
  "Feito com Rullst"), linked to `site/`, where the version is the `rullst`
  crate in `site/Cargo.lock` (the validator checks it). On the two landings it
  continues with the page's weight when the deployment measured it (see
  [How the root site is deployed](#how-the-root-site-is-deployed)).

- **Performance** opens with a static "How to read these numbers" block
  (`landing-explain`: what 1.00× Axum means, that the scores come from one
  harness on GitHub-hosted runners rather than production, why Memory and
  Startup ties sit at the scores' floors, what the minimal row does and does not
  show, the connection-pool difference and a link to issue #832 for the 13.1
  work; it holds no figure from the results, so it cannot go stale). The generator then adds an "In plain words" list
  (`landing-meaning`) inside the summary block, with every sentence and number
  chosen from the data (memory after the logins, startup, the Hello world score
  with and without the security layers, the speed categories below Axum), so it
  can never contradict the results. A `compare-callout` card links the
  comparison page. Performance shows Rullst as `cargo rullst new` generates it, from the
  same Rullst/Benchmarks `results/site.json` as the comparison page and with
  the same checks (see [the comparison page](#the-comparison-page)). The
  generator fills two blocks of each landing: `landing-proof` (the first
  screen's measured card: Rullst's lowest speed score first, then RAM under load
  and after the logins against Axum's, with what the RAM after the logins likely
  reflects) and `landing-benchmarks` (the
  overall score and position range, who shares that range among the rows the
  comparison page shows, the categories level with or above Axum and those
  below it, memory, stability, the minimal row and a legend of every sign
  shown, ‡ included). Without current data each block keeps its pending text;
  the proof point also stays pending when Rullst's RAM was not measured. The
  disclosure that Rullst's maintainer maintains the benchmark stays above the
  results.
- **Integrations** ends with a call to help (`integration-help`): the tracking
  issue #801 and the Rullst Discord community; README's Integrations section
  carries the same invitation. The validator requires both links.
- **Security** says what every generated application has on by default, what
  is opt-in and which automated checks run against the framework's code, each
  linked to its workflow. It keeps "no external audit has been completed" (as
  [the assurance case](assurance-case.md) says) and the sole-maintainer
  statement; the validator requires both. A change that is only on `main`
  says which release brings it.
- **Included** lists what ships with the framework. A statement about what
  another framework documents names that framework, its version and the day
  it was checked, in the section's checked line (`checked-security`,
  `checked-included`); the validator requires the line, the same versions as
  the comparison page and the same line in both languages. Recheck those
  statements when Loco or Topcoat releases.
- The validator rejects marketing and absolute wording on the landing
  ("blazing", "the only framework", "unique", "more secure", "experimental"
  and their Portuguese counterparts).

## Validate before deployment

From the framework checkout, using Node 24 and a locally installed Chromium
(`google-chrome`, or set `CHROME_BIN`):

```bash
cargo test --locked --manifest-path site/Cargo.toml
cargo build --locked --manifest-path site/Cargo.toml
mdbook build docs
python3 .github/set-book-language.py
python3 .github/validate-site.py
python3 .github/test-llms-txt.py
node --check docs/site.js
node .github/site-browser-smoke.mjs
```

mdBook writes the book's language, `en`, into the `<html lang>` of every
page. `.github/set-book-language.py`, which `pages.yml` and
`documentation.yml` run after the build, sets `lang="pt-BR"` on the pages
under `pt-BR/`, so screen readers read them in Portuguese, and fails when a
translated page or any other page declares the wrong language, or a
translation has no page.

The Pages build also writes `llms.txt` (an index of every book page in
`SUMMARY.md` order) and `llms-full.txt` (their Markdown, with mdBook include
directives expanded; pages over 64 KiB other than the spec and the CLI
reference are listed under `## Optional`) to `/Rullst/` with `.github/generate-llms-txt.py`.
They are generated on every deployment and never edited by hand; preview them
with `python3 .github/generate-llms-txt.py --out <directory>`.
`validate-site.py` generates both files and fails when either is missing a
`SUMMARY.md` page or exceeds its size bound (128 KiB and 8 MiB).

The browser test checks both languages at desktop and 390/320-pixel layouts,
the flag language switcher, keyboard and mobile navigation, the Academy
greeting, clipboard success/denial, both privacy pages, both comparison pages
and both landings at three widths (as generated without data and with
benchmark results from the fixture, served under `/_rendered/`), reduced motion,
no-JavaScript navigation, resource failures, CSP errors, external requests and
browser storage. It is not a complete accessibility audit or cross-browser
certification. Optional `--screenshots /absolute/output/directory` records
viewport previews without adding binary artifacts to the repository.

### Keep cached assets in sync with the page

The landing references CSS and JavaScript with a content version, such as
`/assets/site.css?v=<first-16-hex-digits-of-SHA-256>`. The generator embeds
`docs/site.css` and `docs/site.js` when it is built and computes that version
from their bytes, so a rebuilt generator always writes the current one; it
refuses to write a page whose asset reference is stale, unpublished or
missing, and the validator checks the published asset against `docs/`. This is
cache invalidation, not an artifact-signing or browser integrity guarantee.

The browser regression check first stores an old unversioned stylesheet and
script in a real four-hour browser cache, confirms they are reused, then loads
the new landing and checks the three first-screen proof cards' actual styles.
The privacy pages share the versioned stylesheet. Keep query
parameters in any CDN cache key; an intermediary configured to ignore them
requires a cache-policy change or content-hashed asset filenames instead.
Previously cached HTML can still show the previous design until refreshed.

The source landing has no analytics, social embeds, remote fonts, cookies or
local/session storage. CSS and JavaScript are local; ambient, hero, workflow and
scroll-reveal motion is finite, progressively enhanced and disabled by the
reduced-motion preference. Content stays visible when JavaScript is unavailable.
Clipboard access follows an explicit button click and copies only the displayed
command.

Hosting still processes requests. The privacy notice links GitHub's statement
and does not promise control of its logs or retention. Benchmark dashboards
load integrity-pinned Chart.js from jsDelivr; documentation can store display
preferences and contain external content. Do not extend the landing's narrower
description to those surfaces or to user-built applications. New tracking,
embeds, forms or storage require a fresh privacy review before deployment.

## The comparison page

`/compare/` and `/pt-br/comparar/` compare Rullst, Loco and Topcoat topic by
topic. Every Loco and Topcoat fact comes from that project's own
documentation, repository or crates.io page, and the page states the versions
and the date it was checked against (`loco-rs 1.3.1` and `topcoat 0.12.1` on
25 November 2026; Loco's documentation website lagged its release then, so
cookie sessions, OAuth and notifications come from the repository's v1.3.1
sources); Rullst facts come from this repository. When either
project releases a version that changes a fact, update both languages and the
checked versions together: the validator requires the same topics, the same
checked versions and dates and the same external links in both pages. Each topic opens with a plain-words
explanation (`compare-plain`) and gives, for each of the three, what it chose,
the advantage and the cost of that choice (`blocks::topic`; the validator
requires all three paragraphs for every framework); the advantage and the cost
are the author's reading, not a measurement. Say
"not documented" rather than guessing, and keep the "where each one fits"
section fair to all three.

The page reads in this order, which the validator checks (`COMPARE_ORDER`):
"In one minute" (`in-one-minute`, five plain points for a reader who is not
a developer: what the four have in common, Rullst's defaults, what else it
includes, what to weigh, and one line on each of the others), the method
paragraph and the `checked` line with the authorship disclosure, the
"where each one fits" cards followed by the at-a-glance table (`fit`), the
topics, Performance, "what this page leaves out" (`not-covered`), the
Leptos and Dioxus section and the glossary (`glossary`) before the Sources.
The glossary (`glossary()` in `en_topics.rs` and `pt_topics.rs`, with the
same entry ids in both, which the validator compares) gives one plain line
per term; jargon in the at-a-glance table links its entry (`#term-…`), and
the validator fails on a link to a missing entry.

A "Why not Leptos or Dioxus?" / "Por que não Leptos ou Dioxus?" section
(`ui-frameworks`, after Performance and "what this page leaves out") explains why the page
leaves those two out: they are UI frameworks whose components render on the
server and run in the browser as WebAssembly, with server functions; they ship
no ORM, migrations or authentication; their server side runs on Axum (and, for
Leptos, Actix Web), which is already the benchmark's baseline; and a Leptos or
Dioxus interface can call a Rullst API. Its facts come from the Leptos book,
the Leptos repository, the Dioxus 0.7 documentation and crates.io, and its own
checked line (`checked-ui`) names `leptos 0.8.23` and `dioxus 0.7.10`, checked
on 19 November 2026 (stable releases; `leptos 0.9.0-rc1` and
`dioxus 0.8.0-alpha.3` were prereleases then). The validator applies the same
rules to both checked lines, `checked` and `checked-ui`: the same versions and
date in both languages, the named packages present, and a crates.io link in
Sources for every package a line names. Recheck the section when either project
releases a new stable line.

Its Performance section is filled at build time, never by hand. The
deployment downloads the site summary that `Rullst/Benchmarks` publishes with
every set of results (`results/site.json` on its `main` branch, read from
`raw.githubusercontent.com` because Cloudflare in front of `rullst.win`
refuses runner requests), saves it as `benchmarks.json` in the working
directory and runs the generator with `--benchmarks`. The page has no script
and its CSP keeps `connect-src 'none'`. Rullst/Benchmarks documents the file
in its README ("Machine-readable results") and writes it with
`bench/site_summary.py`; `results/latest.json` there (schema
`rullst.benchmarks.latest.v1`, over 1 MiB since the v3 results) is no longer
read by this site. The file must be JSON of this shape (abridged):

```json
{
  "schema": "rullst.benchmarks.site.v2",
  "measured_on": "2026-11-20",
  "rullst_version": "13.0.0-alpha.6",
  "rullst_source": {"kind": "crates.io", "label": "crates.io"},
  "run": {"id": "1", "url": "https://github.com/Rullst/Benchmarks/actions/runs/1"},
  "reference": {"slug": "axum", "framework": "Axum", "version": "0.8.9"},
  "ranked": 14,
  "overall_published": true,
  "weights": {"hello": 2, "database": 2, "application": 2, "memory": 1, "startup": 1},
  "categories": [{"key": "hello", "title": "Hello world"}, {"key": "database", "title": "Database"},
                 {"key": "application", "title": "Application"},
                 {"key": "memory", "title": "Memory (high-water mark)"}, {"key": "startup", "title": "Startup"}],
  "flags": {"cpu_cost": "*", "database_note": "†", "put_not_written": "‡", "within_reference_margin": "≈"},
  "logins": 125,
  "rows": [
    {"slug": "rullst", "version": "13.0.0-alpha.6", "role": "ranked",
     "overall": {"status": "ranked", "score": 0.7489, "position": [4, 5],
                 "margin_percent": 5.48, "flags": ["put_not_written"]},
     "categories": {"hello": {"status": "ranked", "score": 0.497, "position": [3, 6],
                              "margin_percent": 8.98, "flags": ["cpu_cost"]}},
     "stability": "pass",
     "memory": {"peak_ram_mib": 12.1, "axum_peak_ram_mib": 16.6,
                "after_logins_peak_ram_mib": 470.4, "axum_after_logins_peak_ram_mib": 927.2}}
  ],
  "reading": {"en": "Rullst as `cargo rullst new` generates it …", "pt_br": "O Rullst como o `cargo rullst new` o gera …"},
  "note": "",
  "note_pt_br": ""
}
```

The page shows the rows `rullst` (the application `cargo rullst new`
generates, with its security middleware on), `loco`, `topcoat`, `actix`
(Actix Web) and `gin`, ordered by overall position, then `rullst-minimal`
("Rullst (minimal)" / "Rullst (mínimo)", the framework without that
middleware, a diagnostic without a position) last and only when the data has
it; other rows are ignored, and a missing compared framework says it is not
in this run. Each cell shows the position range (a tie such as "3–7"), the
score relative to Axum (1.00×, higher is better everywhere) with its flag
signs and the tie margin (±); a score without a value shows its status
(errors, incomplete, …). A legend under the table explains the position,
margin and every sign that appears, so the ‡ caveat (a PUT that mostly did not
write, which raises the Application and overall scores) is always explained
where it is shown. A second table gives the RAM high-water mark under load
and the peak after the logins of the application endpoints, each with Axum's
on the same runners, and the generated "What this means for Rullst" reading
follows in the page's language (`reading.en` or `reading.pt_br`; backtick
spans become `<code>` as in notes). `note` is shown on the English page and
`note_pt_br` on the Portuguese one (the English note, marked `lang="en"`,
when there is no Portuguese note). The meta line names the date, the Rullst
version and its source, Axum's version and links the measurement run and the
[full results](https://rullst.win/Benchmarks/).

Above the results, a static "How to read these numbers" block on each
comparison page (`benchmark-howto`, seven points: 1.00× is Axum, ties and ±,
the categories, a general note on databases that says it is not a result of
the benchmark, the overall score is a summary with the 2:2:2:1:1 weights, the
two Rullst rows and the database pools) follows the "How to read these
results" section of the Rullst/Benchmarks README; the validator requires it
in both languages, before the results block, naming the minimal row as the
generator labels it. A number this block quotes from one run names that run's
date. Above it, a plain summary (`benchmark-summary`,
`benchmarks::compare::summary`) is generated from the same data: the date of
the run, the overall position range of the generated application and who
shares it, and the lowest and highest speed scores of the minimal row; it is
absent whenever the pending text is shown. Rullst's maintainer also maintains that benchmark: the
section says so above the results and the reading ends with the same
disclosure. Show Rullst's weaker results as plainly as its better ones; do
not add wording that ranks or praises a framework beyond the data.

Every value is checked before it reaches the page, and the whole file is
discarded, leaving the page's "no current results" text, when any of
these holds: another schema; a bad date, a date after the build day or a
measurement more than 90 days old (`--benchmarks-max-age-days DAYS`, which
`Rullst/Rullst.github.io` sets with its `BENCHMARKS_MAX_AGE_DAYS` variable);
a category set, weighting (when the overall score is published), flag, flag
sign, status, stability result or role the page does not explain; a
position outside 1 to `ranked`; a negative or non-finite number; an
unexpected version string; a reference other than Axum; a run URL outside
`Rullst/Benchmarks` Actions runs; an empty reading or a note longer than 1,000
characters; a file that is not a regular file of at most 1 MiB inside the
working directory (a link out of it included). A file over 1 MiB is not
downloaded. The deployment continues in
every case and logs the reason as a warning, so the page never shows older or
partially understood numbers. A change on the Benchmarks side that the page
must show (a new flag, category, status or field) needs a new schema string
there and a change to the generator (`site/src/benchmarks/`), this section
and the fixture here.

`.github/fixtures/site-benchmarks.json` is the test fixture (its numbers are
not measurements); `validate-site.py` renders it as of 21 November 2026 and
checks the rendered rows, cells, legend, memory table and reading in both
languages, the landing's proof point and summary (including how it words a
shared position range, a missing Rullst row, missing memory, an unpublished
overall score and a category without a score), and that each kind of rejected
data keeps the pending text on every page; `site-browser-smoke.mjs` renders it
dated the current day and checks the tables and the landing summary at three
widths without horizontal page scrolling. Passing `--organization-site` a
directory generated with `--benchmarks` previews the pages with real results.
The checks that are about the program rather than its pages (dates, number
formatting, note rendering) are its unit tests (`cargo test`).

## How the root site is deployed

`Rullst/Rullst.github.io` has no copy of these files. Its `deploy.yml`
workflow runs daily, on a push to that repository and on demand: it checks out
`site/` and `docs/`'s assets from this repository's `main` branch read-only (no
token beyond its own read-only `GITHUB_TOKEN`, no secret), installs the Rust
toolchain that `rust-toolchain.toml` names, builds the generator with
`--locked`, downloads the benchmark summary, weighs the published landing
pages and runs

```bash
site/target/debug/rullst-site --out public_site [--benchmarks] [--benchmarks-max-age-days DAYS] --footprint
```

then deploys the result with `actions/deploy-pages`. A manual run can name
another branch or commit of this repository (`rullst-ref`); it then builds and
uploads the site without deploying it.

The page weight is measured by `cargo rullst footprint`, the CLI release of the
same version as the `rullst` crate the site is made with:
`site/cargo-rullst.sha256` names the release file
(`cargo-rullst-<version>-x86_64-unknown-linux-gnu`) and its SHA-256, which the
workflow checks before running it, and the validator checks that its version
is the one in `site/Cargo.lock`. Before generating, the workflow runs

```bash
cargo-rullst rullst footprint --url https://rullst.win --path / --page-weight --json > footprint.json
cargo-rullst rullst footprint --url https://rullst.win --path /pt-br/ --page-weight --json > footprint-pt-br.json
```

so the figure is the page as published before that deployment (the previous
day's build, as visitors download it through Cloudflare, with its compression
and anything Cloudflare adds). `--footprint` reads both reports from the
working directory and shows "This page: N kB in M requests on a first visit …"
on each landing only when its report passes every check: schema
`rullst.footprint.v1`, the CLI version the site is made with, the published
origin and that page's path, a measurement from the build day or the day
before (UTC), no failure, every resource answered with 200, nothing left
unfetched and no third-party origin. Otherwise the line is left out and the
deployment logs why; it never shows an older number. Cloudflare answers most
requests from GitHub's runners with 403, but on 22 November 2026 it let the
`cargo-rullst-footprint/<version>` client through; if that changes, the
reports fail their checks and the line disappears.
`.github/fixtures/site-footprint.json` is a report of `/` measured on 22
November 2026 (with the machine section replaced): the validator renders it,
in both languages, and rejects an older report, another CLI version, a failed
run, a refused resource, a third-party origin, another site, an unmeasured
page and unfetched resources. The generator refuses an
output directory that is not empty, and a page without its canonical URL or
CSP or with an asset reference that is stale or not published. To preview the
root site locally:

```bash
cargo build --locked --manifest-path site/Cargo.toml
site/target/debug/rullst-site --out /path/to/empty/directory
node .github/site-browser-smoke.mjs --organization-site /path/to/empty/directory
```

A merge to `main` therefore reaches `https://rullst.win/` at the next daily run;
run the `deploy.yml` workflow of `Rullst/Rullst.github.io` by hand to publish it
sooner. The pages also load `/Rullst/Rullst.png` and `/Rullst/images/`, which
`pages.yml` deploys from the same commit.

The footer's seventeen destination links are the owner's supplied community
list. Instagram, TikTok and YouTube handles are normalized to full profile
URLs. These are normal links, not embedded feeds or a claim that account
availability has been independently verified. Recheck ownership and links
when the owner changes that list.
