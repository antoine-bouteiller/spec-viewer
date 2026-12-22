---
title: Terminal UI
status: amended
author: Antoine Bouteiller
date: 2026-10-16
module: [crates/render-tui, crates/config, crates/spec-viewer]
related: [spec/web-ui.spec.md]
---

## Why

`spec-viewer [ROOT]` shows a worktree's plans and specs in a terminal: from an SSH session, in a
pane beside an agent, or anywhere a browser is out of reach. This spec owns that surface: the
screen, the keys, the terminal rendering of the semantic document, the theme, and the configured
statuses and header chips. Discovery, metadata, the tree, and confinement live in the `source`,
`parser`, and `core` crates; this spec states the behaviour the screen relies on.

- `[NG-1]` No image diagrams: Mermaid renders as box-drawing text, or as source when it fails.
- `[NG-2]` No mouse interaction beyond wheel scrolling (vertical, horizontal, and Shift+wheel), left
  clicks on the panes and the left pane, and text selection in the document body.
- `[NG-3]` No editing: the viewer never writes to the worktree.
- ~~`[NG-4]` No config hot reload: the config is read once per session.~~ Superseded by
  `spec/daemon.spec.md` `[SO-5]`.

## Design

- `[PI-1]` Keyboard first: every action has a key, and the screen shows a worktree's whole corpus.
- `[PI-2.1]` One core: the terminal is a client of the daemon (`spec/daemon.spec.md` `[PI-1]`) and never
  re-derives corpus, metadata, tree, or confinement logic.
- ~~`[PI-2]` One core: the terminal reads `spec_viewer_core::Library` and never re-derives corpus,
  metadata, tree, or confinement logic.~~
- `[PI-3]` Colours name meanings, not values: every coloured element takes a role, a status, or an
  xref family, and each of those names a palette colour.

| Decision                  | Choice                                                                                                                                                                                                    | Rationale                                                                                                 |
| ------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| `[KD-1]` Stack            | `ratatui` on `crossterm`                                                                                                                                                                                  | `TestBackend` makes every frame snapshot-testable                                                         |
| `[KD-2]` Default worktree | The worktree containing `ROOT`, by longest path-prefix match                                                                                                                                              | A terminal user starts where they are working                                                             |
| `[KD-10]` One worktree    | A session stays on the worktree it opened; the web app switches projects and worktrees | A terminal runs in the folder being worked on |
| `[KD-3]` Clipboard        | OSC 52 (`ESC ]52;c;<base64> BEL`)                                                                                                                                                                         | Works over SSH and inside tmux                                                                            |
| `[KD-4]` In-body actions  | Hint mode labels every visible doc link and xref; a label opens the target document or copies the ID                                                                                                      | Reaches in-body targets without a pointer                                                                 |
| `[KD-5]` Theme model      | A theme is a palette of named colours. The built-in `terminal` defines the 16 ANSI slot names, each the terminal's own colour. Roles name palette colours; code tokens take the colour of their ANSI slot | Changing one palette colour recolours every role naming it; the default emits ANSI only, except `surface` |
| `[KD-6]` Mode             | `--theme`, else `theme.mode`; `auto` uses the OSC 11 background reply (120 ms), else dark. The mode picks `light_name` or `dark_name`                                                                     | The terminal background governs light and dark                                                            |
| `[KD-7]` Outline depth    | The rail outline lists the document `toc` (h1–h3); deeper headings are styled but not rail entries                                                                                                        | Keeps the rail short                                                                                      |
| `[KD-8.1]` Config layers | TOML, `deny_unknown_fields`. Frontend sections: embedded default < user config. Project sections: default < user < the worktree's `.spec-viewer.toml` (`spec/daemon.spec.md` `[CT-5]`). Tables merge key by key; arrays (`status`, `chip`, `tab`, `theme.roles.headings`) replace the lower layer wholesale | Element-wise array merging would make removing a default status or chip impossible |
| ~~`[KD-8]` Config layers~~ | ~~TOML, `deny_unknown_fields`: embedded default < user < worktree < `--config`. Tables merge key by key; arrays (`status`, `chip`, `theme.roles.headings`) replace the lower layer wholesale~~ | ~~Element-wise array merging would make removing a default status or chip impossible~~ |
| ~~`[KD-9]` Worktree config~~ | ~~`.spec-viewer.toml` is read once at start-up from the worktree containing `ROOT`; switching worktree does not reload it~~ | Superseded by `spec/daemon.spec.md` `[KD-12.2]` and `[KD-13]` |

## Outcome

- `[SO-1]` `spec-viewer` in any worktree shows, navigable by keyboard, its tabs,
  corpus tree with status chips, search dialog, `Diff`, structure rail, document header, and rendered
  body. — demonstrated by `[VC-1]`, `[VC-2]`
- `[SO-2]` A corpus change refreshes the tree and the open document, keeping its scroll position.
  — demonstrated by `[VC-3]`
- `[SO-3]` A user or project configures statuses, header chips, and the theme through layered
  TOML. — demonstrated by `[VC-4]`, `[VC-5]`, `[VC-6]`, `[VC-7]`

## Contracts

### [CT-1] Terminal rendering

Kind: api · Anchor: `crates/render-tui/src/terminal.rs#to_terminal`

```rust
pub fn to_terminal(document: &spec_viewer_core::Document, width: u16, theme: &Theme) -> TermDoc;
pub struct TermDoc { lines: Vec<Line<'static>>, toc: Vec<(TocEntry, usize)>, targets: Vec<TargetSpan>, wide: Vec<WideBlock>,
                     gutters: Vec<(usize, Range<usize>)> } // frame borders: line, columns
pub struct WideBlock { line: usize, column: usize, width: usize, rows: Vec<Line<'static>>, targets: Vec<TargetSpan> }
pub struct TargetSpan { target: Target, line: usize, column: usize, length: usize } // terminal columns
pub enum Target { Doc(String), Xref(String) }
impl TermDoc {
    fn line(&self, index: usize, pan: usize) -> Line<'static>; // wide blocks panned
    fn targets_at(&self, pan: usize) -> Vec<TargetSpan>;      // visible columns only
    fn max_pan(&self) -> usize;
    fn text(&self, start: (usize, usize), end: (usize, usize), pan: usize) -> String; // inclusive (line, column)
    fn word(&self, line: usize, column: usize, pan: usize) -> Option<(usize, usize)>; // inclusive columns
}
```

A wide block is content wider than its window: a code fence with a longer line, a Mermaid diagram,
or a GFM table whose columns cannot fit. Every line still fits the width; the block's full rows are
shown through its window, panned by `pan` columns and clamped to its own overflow. A framed block
keeps its border and label; `‹` and `›` replace the frame's inner padding while content is hidden on
that side.

`text` returns the characters shown between two points at `pan`, one line per row, each cut of
trailing blanks. It leaves out gutters: the top and bottom edges of code and Mermaid frames, the
bottom edge and title rule of bordered cards, and the `│` borders of frames, cards, quotes, and the
step rail. A selected row made only of gutters is dropped. Table borders are kept. `word` spans the
characters around a column up to whitespace or a gutter.

| Construct                      | Terminal form                                                                                             |
| ------------------------------ | --------------------------------------------------------------------------------------------------------- |
| Headings                       | Bold, coloured by `roles.headings[depth - 1]` (last entry reused)                                         |
| Paragraphs, lists, task lists  | Wrapped to width; `[x]`/`[ ]` markers                                                                     |
| GFM tables                     | Box-drawn in `muted`, cells wrapped; columns keep their longest word, the table pans when they cannot fit |
| Code fences                    | Highlighted by ANSI slot, boxed on `code_bg`, border in `muted`; long lines pan, never wrap               |
| Mermaid fences                 | Box-drawn diagram labelled `mermaid`, panned when wider; source on error                                  |
| Inline code                    | `inline_code`                                                                                             |
| Xref IDs                       | `roles.xref.<family>`, family `g ng pi kd so ct vc c oq ex other`                                         |
| Doc links                      | Underlined hint targets                                                                                   |
| `CodeTabs`                     | Each tab as a labelled code block                                                                         |
| `Comparison` / `Option`        | Titled cards side by side; bordered blocks when too narrow                                                |
| `DecisionMatrix`               | Table carrying the score                                                                                  |
| `AnnotatedDiff` / `MarginNote` | Diff block followed by numbered notes, line labels `annotation`                                           |
| `Flowchart` / `NodeDetail`     | Mermaid diagram, then the node details as cards                                                           |
| `StepRail` / `Step`            | `○` title per step on a `│` rail                                                                          |
| Unknown component              | `warning` box `Unsupported <Name>`; inline `{expr}`, `<Name>…`                                            |
| Raw HTML                       | Dimmed source text                                                                                        |
| Degraded document              | `warning` banner line above the plain-markdown fallback                                                   |

### [CT-2] Screen and keys

Kind: type · Anchor: `crates/render-tui/src/tui/app.rs#App`

```text
┌ sidebar or rail ───────┬ document ──────────────────────────────┐
│ worktree (main) Diff   │ Title  [status]                         │
│ [plans] specs          │ AC 3/5 ▮▮▯ T 2/9 ▮▯▯  N lines           │
│ ▸ doc/architecture     │ kind · owner · N phases · author · date │
│   spec title  [chip]   │ related: …   path  y path · Y name      │
│                        │ rendered body                           │
└────────────────────────┴─────────────────────────────────────────┘
```

Default keys, each a `[keys]` action ([CT-4]):

```text
state: worktree, tab, doc, search, diff, navigator, panel, focus (sidebar|rail|document), scroll, pan
Tab / S-Tab   toggle focus           1 … 9    tabs in config order (keeps doc)
/             search dialog ([CT-6])
d             Diff toggle; disabled when changed documents are unknown
↑↓ jk         move   → ← lh  in the document, pan wide blocks 8 columns   Enter  open
PgUp PgDn g G scroll document        f        hint mode (open link / copy xref)
y / Y         copy absolute path / file name   e        sidebar / rail (open document only)
o             open the current view in the web app (spec/web-ui.spec.md)
b             hide / show the left pane (open document only)
q / C-c       quit (C-c also in every dialog and mode)
click         focus a pane; in the left pane, activate a tab (1 … 9), Diff (d),
              or a row or rail entry (select + Enter)
drag          in the document body, select text; release copies it (OSC 52)
double-click  in the document body, copy the word under the pointer (OSC 52)
```

Every key hint (footer, header copy keys, dialog footers) shows
the first configured key of its action and is dropped when the action is unbound. Tabs show as
`1/2` for two tabs and `1…N` for more, from the first `switch_tab` key.

One pane left of the document shows either the sidebar (the corpus tree) or the rail, never both.
Opening a document shows the rail; `e` swaps them, and a tab key
shows the sidebar. `b` hides the pane so the document takes the full width; `e` or a tab key
shows it again. The pane is at least 30 columns wide. Each header line is
cut to the pane width with `…`; the title is cut before its status, and the path before
`y path · Y name`. The footer lists the
key hints that fit whole, ending with `…` when some are dropped; `←→ pan` is listed while the
document has a wide block. Every wide block pans together. Horizontal wheel and Shift+wheel pan
the same way. Opening another document or resizing the pane resets the pan; a live reload keeps it.
A live reload keeps the shown
pane and focus.

A drag in the document body selects from the press to the pointer, in reading order, shown
reversed. Dragging past the body's top or bottom edge scrolls one line per motion. Release copies
`TermDoc::text` at the current pan; every copy shows a `Copied to clipboard` popup in the body's
bottom-right corner for 1.5 s; a release without
motion selects nothing. A selection survives scrolling and panning. A click, `Esc`, opening a
document, a reload, or a resize clears it.

The footer's web URL is an OSC 8 hyperlink to the current view, the URL `o` opens.

Tabs: each `[[tab]]` lists the `.md` and `.mdx` files below its folder, or below the worktree,
through Git, when it has none. A file belongs to the tab with the deepest folder containing it, and
is listed only when that tab's `kinds` (the `<kind>` of `<name>.<kind>.md`) or `companions` match
it; a tab without `kinds` matches every file. The defaults are `plans` for `.plan` with `examples`
companions, then `specs` for the worktree with `spec` kinds and `examples` and `discovery`
companions. Only listed files open.

Tree semantics: every tab lists its top-level documents, without folder rows. A spec nests under
its parent, and an umbrella owns a directory it fully explains; a nested document is reached
through its family's rail. A spec's
parent is its `parent-spec` when set, else by position: a leaf's is the only `kind: umbrella` spec
in its directory, a sub-umbrella's the only one in the parent directory. A directory with two
umbrellas gives no positional parent. A subfolder's `index.md` is a `plan` owning the other files there as
its `phase` files. Companions (`<stem>[.<topic>].<companion>.*`) sit under the document of the
longest stem that has one, in `companions` order. `Diff` keeps the documents changed since the
merge base with the remote `main`, committed, uncommitted, or untracked, and every Git-ignored file
of a tab with a `folder`. It shows a
flat list with paths and omits attached companions and an umbrella's leaves, listing the umbrella
when one of its leaves changed. A family member keeps its owner row current. `Diff` persists
across tab switches; `tui.diff` sets `Diff` at start-up. A tab without documents is
hidden and its key ignored, unless all are empty; start-up and a corpus change select a shown tab. A tab
switch keeps the open document and selects its row when the tab lists it. An archived document
shows an `archived` chip in `status_unknown`. The header kind is the document's tree kind (`plan`,
`phase`, `umbrella`, `leaf`, or a companion kind), then the name of the family owner it belongs to. The rail lists the nearest family's files
when the document belongs to one, then the document's outline. A file changed by `Diff`'s rule shows
an `M` in `warning` after its name.

Header chips: each `[[chip]]` is matched against the document's `##` sections, the first listed
section present winning. A `checklist` chip renders as `<label> done/total` with a meter on the
metrics line, before `N lines`, in `meter_progress` or, when complete, `meter_complete`; it is
omitted when its total is zero. A `headings` chip counts the section's `###` headings and renders
as `N <label>` in the details line; it is omitted when zero.

Statuses: the status head (trimmed, lower-cased, cut at `;`, `,`, `—`, or `-`) matches a
`[[status]]` name or alias case-insensitively and shows as `[<name>]` in that entry's colour. An
unmatched head shows as-is in `status_unknown`. Focus borders, the current row, and the active
rail entry use `accent`; the current row and active rail entry sit on `current_bg`. The cursor row of
the focused list sits on `highlight_bg`. Unfocused borders, paths, header details, and the footer use
`muted`. Hint labels use `hint_fg` on `hint_bg`.

### [CT-3] Live reload

Kind: invariant · Anchor: `crates/render-tui/src/tui/mod.rs#start`

Each `Changed` of the daemon watch (`spec/daemon.spec.md` `[CT-2]`) refreshes the statuses
and the corpus, and reopens the current document at its scroll position. Raw mode, mouse
capture, and the alternate screen are restored on exit and on panic.

Each frame is drawn as a synchronized update (mode 2026). The terminal title is
`<document title> — spec-viewer`, or the project name without a document; the previous title is
pushed at start (XTWINOPS 22) and popped on exit (23). When the terminal answers the kitty keyboard
query, the session pushes the disambiguate flag so `cmd+` bindings arrive, and pops it on exit and
on panic.

### [CT-4] Config

Kind: config · Anchor: `crates/config/default.toml`

`crates/config/default.toml` is the default layer and the reference for every key. Lower layers
first: default < `$XDG_CONFIG_HOME/spec-viewer/config.toml` (else `~/.config/spec-viewer/config.toml`)
< the worktree's `.spec-viewer.toml`, which sets only `[[tab]]`, `[[status]]`, and `[[chip]]`
(`spec/daemon.spec.md` `[CT-5]`).

| Key                                     | Meaning                                                                                                                                                                                              |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `theme.mode`                            | `auto`, `light`, or `dark`                                                                                                                                                                           |
| `theme.name`, `light_name`, `dark_name` | Built-in theme, per mode when set: `terminal`                                                                                                                                                        |
| `theme.palette`, `theme.palette.<mode>` | Name → colour: `#rrggbb`, `rgb(r,g,b)`, an ANSI slot name, or `reset`. New names allowed. Applied over the built-in, mode table last                                                                 |
| `theme.roles.*`, `theme.roles.xref.*`   | Palette names for `accent`, `muted`, `inline_code`, `code_bg`, `annotation`, `warning`, `headings`, `meter_progress`, `meter_complete`, `hint_fg`, `hint_bg`, `status_unknown`, `highlight_bg`, `current_bg`, and each xref family |
| `[[status]]`                            | `name`, optional `aliases`, `color` (palette name); names and aliases unique across entries                                                                                                          |
| `[[chip]]`                              | `label`, `kind` (`checklist` or `headings`), `sections` (`##` names, any case)                                                                                                                       |
| `[[tab]]`                               | `name`, optional `folder` (worktree-relative, no `.` or `..` parts), `kinds`, `companions`; names and folders unique, 1 to 9 tabs                                                                    |
| `tui.diff`                              | `true` starts with `Diff` on                                                                                                                                                                         |
| `[keys]`, `keys.<table>.*`              | herdr-style bindings, shared with the web app: `action = "key"` or `["key", …]`, `[]` unbinds. Main-screen actions, then `search_dialog` and `hint_mode` tables; actions per `default.toml` |
| `[web]`, `[[host]]`                     | Daemon sections per `spec/daemon.spec.md` `[CT-5]`                                                                                                                                                 |

A palette value that is an ANSI slot name means the terminal's own colour for that slot, not
another palette entry: palette values do not chain. Under `mode = "auto"`, every role and status
must resolve in both the light and the dark palette, because the mode is known only after start-up.

A key is a character or a name (`enter`, `tab`, `esc`, `backspace`, `up`, `pageup`, `space`,
`plus`, `f1`, …) after optional `ctrl+`, `alt+`, `shift+`, and `cmd+`; `shift+y` is `Y`.
`keys.switch_tab` takes herdr's `1..9` range, as in `alt+1..9`, matching tab 1 to 9. A key is bound
at most once per table; `force_quit` counts in every table. Tables merge per action, so a layer
rebinding one action keeps the others' defaults. Printable keys a dialog does not bind type into
its query or hint label.

A missing user or worktree file is skipped. A `[[status]]` of the worktree file naming no colour
of this palette shows in `status_unknown`. Invalid TOML, an unknown key, an unknown theme, a malformed colour, a role or status naming no palette colour, an unknown
`kind`, a duplicate status name or alias, a malformed key, a range outside `switch_tab`, or a key
bound twice in one table exits 1 with one stderr line naming the file and the
key, or `line N` for a TOML syntax error.

### [CT-5] CLI

Kind: api · Anchor: `crates/spec-viewer/src/cli.rs#parse`

```text
spec-viewer [ROOT] [--host NAME] [--theme light|dark]     per spec/daemon.spec.md [CT-4]
exit 1: unresolvable or non-directory ROOT, invalid --theme, config error per [CT-4],
        client error; one stderr line
```

### [CT-6] Search

Kind: api · Anchor: `crates/core/src/search.rs#search`

```rust
pub fn search(tabs: &[TabDocs], query: &str) -> Vec<Hit>;
pub struct Hit { tab: usize, node: DocNode, path: String, title_matches: Vec<usize>, path_matches: Vec<usize> }
```

```text
┌ Search ─────────────────────────────── 3/16 ┐
│ > roll des▏                                  │
└──────────────────────────────────────────────┘
┌ Results ─────────────────────────────────────┐
│ > Design phase [ready]  .plan/rollout/01-design.md
│   …                                          │
└──────────────────────────────────────────────┘
↑↓ C-n C-p C-j C-k  move    Enter  open in its tab    C-u  clear    C-w  delete word    Esc  close
```

`/` opens a centered dialog over every tab's documents, companions and an umbrella's leaves
included. Each
whitespace-separated term must match the title or the path as a case-insensitive subsequence;
a blank query lists every document in tab order. Each term scores in the title or the path,
whichever is higher, the title on a tie. Hits rank by score: 16 per matched character,
8 more at a word start or right after the previous match, less the gaps inside the match window;
equal scores rank the shorter path first. Matched characters (indices in code points) show in
bold `accent`. The counter shows matches over all documents. The web app's dialog uses the same
function through `/api/search` (`spec/web-ui.spec.md` `[CT-2]`).

## Acceptance

- `[VC-1]` Given the shared fixture rendered by `TestBackend` at 160×48 under the default config,
  then snapshots show the sidebar tree with status chips after `e`, the header fields, the rail as a
  family list for a plan phase and as a section outline for a standalone spec, and every `[CT-1]`
  construct of `fixtures/dialect.spec.mdx`. — demonstrates `[SO-1]`
- `[VC-2]` Given key sequences on the fixture, then: `/` from the plans tab finds a spec by a
  fuzzy title, and Enter opens it and selects the specs tab, while Esc keeps the open document; `d` restricts the tab to the changed set; no key or
  click changes the worktree; `1` and `2` keep the open document; `b` hides the left pane; opening a phase
  keeps its plan row current; hint mode on an xref writes an OSC 52 sequence carrying the ID; hint
  mode on a doc link opens its target; clicking a pane focuses it and clicking a left-pane row or
  tab activates it; opening a document replaces the sidebar with the rail and `e`
  swaps them back; `l` and `h` in the document pan a long code line inside its frame, up to its
  end; dragging from prose into a code block writes an OSC 52 sequence carrying the text without
  frame borders, a click without motion writes none, and a double click carries the word; the
  footer's web URL occupies the recorded link cells, and the title names the open document.
  — demonstrates `[SO-1]`
- `[VC-3]` Given an open document, when a new `.plan/*.md` file is written and the open file is
  edited, then a reload arrives, the tree lists the new plan, the body shows the edit, and the
  scroll position is kept. — demonstrates `[SO-2]`
- `[VC-4]` Given a worktree config whose `[[status]]` list holds only
  `{ name = "shipped", aliases = ["released"], color = "magenta" }`, then `status: released` shows
  `[shipped]` in magenta in the tree and the header, and `status: done` shows `[done]` in
  `status_unknown`. — demonstrates `[SO-3]`
- `[VC-5]` Given the single chip `{ label = "R", kind = "checklist", sections = ["risks"] }` and a
  `## Risks` checklist with one of two items checked, then the header shows `R 1/2` and no `AC`,
  `T`, or `phases`. — demonstrates `[SO-3]`
- `[VC-6]` Given a palette setting every ANSI slot, `surface`, `highlight`, and `current` to hex colours, then the dialect
  document, code blocks included, uses only those colours. Given `[theme.palette] blue = "#123456"`
  on `terminal`, then the focused border, `kd` xrefs, and `[accepted]` render `#123456`. A
  `[theme.palette.light]` colour applies under light mode only, and `--theme light` beats
  `mode = "dark"`. A new palette name used by a role applies. A role naming no palette colour exits
  1. — demonstrates `[SO-3]`
- `[VC-7.1]` Given a user config setting `accent` and a `[[status]]` list, and a worktree
  `[[status]]` list, then the worktree list fully replaces the user's and `accent` is the user's.
  Invalid TOML or an unknown key exits 1 with one stderr line naming the file. — demonstrates
  `[SO-3]`
- ~~`[VC-7]` Given user, worktree, and `--config` layers each setting `accent`, then `--config` wins.
  A worktree `[[status]]` list fully replaces the user's. Invalid TOML, an unknown key, or a missing
  `--config` path exits 1 with one stderr line naming the file. — demonstrates `[SO-3]`~~

- `[VC-8]` Given `[keys]` with `quit = 'x'`, `switch_tab = 'alt+1..9'`, `copy_name = 'shift+n'`,
  `hints = []`, and `search_dialog.close = 'ctrl+g'`, then `q` does not quit and `x` does, `2`
  keeps the tab and Alt-2 switches it, `f` starts no hints, Esc in search types nothing and Ctrl-G
  closes it, and the footer and header show `M-1/M-2 tabs`, `y/N copy`, `x quit`,
  `y path · N name`, and no `links`. A key bound to two actions exits 1 naming the action a config
  file set. — demonstrates `[PI-1]`

## Caveats

- `[C-1]` OSC 52 depends on the terminal; tmux needs `set-clipboard on`.
- `[C-2]` The OSC 11 background query runs on Unix only; elsewhere `auto` resolves to dark.
- `[C-3]` Hex palette colours, including the default `surface`, `highlight`, and `current`, need a truecolor terminal;
  otherwise the terminal approximates them.
- `[C-4]` OSC 8 links, the title stack, synchronized updates, and the kitty keyboard flags depend on
  the terminal, which ignores what it does not support. With mouse capture on, opening the footer
  link takes the terminal's link modifier.

## Changelog

| Date       | Amendment                                                                                                                                    | Sections affected                    | Reason                                                           |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ | ---------------------------------------------------------------- |
| 2026-10-18 | Moved out of spec-kit; dropped `parent-spec`; tree semantics stated in `[CT-2]`                                                              | Why, Design, CT-2                    | `spec-viewer` became its own repository and owns this behaviour  |
| 2026-10-18 | `to_terminal` takes the semantic `Document`; module paths follow the workspace crates                                                        | CT-1, CT-3                           | The HTML-shaped tree existed only for parity with the Bun viewer |
| 2026-10-18 | Layered config for theme, statuses, and header chips (`[KD-5]`, `[KD-8]`, `[KD-9]`, `[CT-4]`)                                                | Design, CT-2, CT-4, CT-5, Acceptance | Projects use other statuses, header sections, and colours        |
| 2026-10-19 | `o` opens the web app; the session also serves it                                                                                            | CT-2, CT-5                           | The browser view moved into `spec-viewer` (spec/web-ui.spec.md)  |
| 2026-10-19 | Code blocks boxed on `code_bg` and highlighted by ANSI slot; Mermaid drawn as text; Catppuccin built-ins and code themes removed             | CT-1, CT-4, Design, VC-6, C-3        | Colours follow the configured palette                            |
| 2026-10-19 | The sidebar and the rail share one pane; opening a document shows the rail, `e` swaps them; `surface` defaults to hex                        | Design, CT-2, VC-1, VC-2, C-3        | Wider document; code blocks stand out on any terminal background |
| 2026-10-19 | Inline expressions stay in the paragraph; comparison and node-detail cards side by side; step rail; `muted` table borders                    | CT-1                                 | Closer to the web rendering                                      |
| 2026-10-19 | Tab switches keep the open document; `b` hides the left pane; the pane is at least 30 columns; the footer drops whole hints                  | CT-2, VC-2                           | Browsing the other tab lost the document; narrow terminals       |
| 2026-10-19 | `tui.diff` sets the initial `Diff`; a tab without documents is hidden                                                                        | CT-2, CT-4                           | Diff-first review; an empty tab is noise                         |
| 2026-10-19 | Header lines truncate instead of wrapping, keeping the status and the copy keys                                                              | CT-2                                 | A wrapping header pushed the body down on narrow panes           |
| 2026-10-19 | Left clicks focus panes and activate left-pane rows, tabs, `Diff`, the filter, and the worktree line                                         | NG-2, CT-2, VC-2                     | Pointer users expect the panes to respond to clicks              |
| 2026-10-20 | Wide code, Mermaid diagrams, and tables pan with `h` / `l` and the horizontal wheel instead of wrapping, stacking, or falling back to source | NG-2, CT-1, CT-2, VC-2               | Sequence diagrams ignore the width budget and showed as source   |
| 2026-10-20 | `[[tab]]` maps folders to tabs before specs; keys `1` … `9` select tabs in order                                                             | CT-2, CT-4                           | Projects keep plans and other documents in other folders         |
| 2026-10-20 | Every tab, specs included, is a `[[tab]]` path tree with optional `folder`, `kinds`, and `companions`; `Diff` on every tab                   | CT-2, CT-4                           | Projects name their own document kinds and companions            |
| 2026-10-20 | `/` opens a fuzzy title and path search over every tab, shared with the web app (`[CT-6]`); the per-tab filter is removed               | SO-1, CT-2, CT-6, VC-2               | Finding a document should not depend on knowing its tab          |
| 2026-10-20 | Every key is a herdr-style `[keys]` binding shared with the web app; hints show the configured keys                                       | CT-2, CT-4, VC-8                     | Users bring their own muscle memory                              |
| 2026-10-23 | Leaves and sub-umbrellas nest under their umbrella by position; search omits an umbrella's leaves                                        | CT-2, CT-6                           | Specs no longer declare `parent-spec:`                           |
| 2026-10-28 | `Diff` lists an umbrella instead of its leaves; search finds leaves again                                                                | CT-2, CT-6                           | Leaves are reached through the umbrella's rail                   |
| 2026-10-30 | Drag and double-click copy document text without frame borders; the footer URL is an OSC 8 link; terminal title, synchronized frames, and the kitty keyboard flags | NG-2, CT-1, CT-2, CT-3, VC-2, C-4 | Better integration with Ghostty-based terminals such as Rex      |
| 2026-11-02 | The terminal is a client of the daemon: the worktree file holds project sections only and applies live, `--config` is removed, and `--host` opens a remote worktree | Why, Design, CT-3, CT-4, CT-5, VC-7 | `spec/daemon.spec.md` `[C-7]` |
| 2026-11-18 | `Diff` keeps the Git-ignored files of a tab with a `folder` | CT-2 | An ignored folder such as `.plan` never showed under `Diff` |
| 2026-12-02 | The sidebar lists each tab's top-level documents without folder rows; rows no longer expand or collapse | CT-2 | Folders added depth without explaining the specs |
| 2026-12-22 | A session stays on its worktree: the worktree picker, `keys.worktrees`, and `[keys.worktree_picker]` are removed | Design, SO-1, CT-2, CT-3, CT-4, VC-2 | The terminal shows the folder it runs in; the web app switches |
