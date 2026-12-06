# Layout

A shadcn "sidebar + inset content" layout. The sidebar runs the full window height; the content column holds the window controls, the save file bar, the page, and the status bar. Colors and sizes: [design-tokens.md](../gui/design-tokens.md).

```
┌───────────────┬──────────────────────────────────────────────────────┐
│ [⚔] EldenRing │                                         ─   □   ✕    │ window controls 32 px
│     RPC v0.1  ├──────────────────────────────────────────────────────┤
│               │ Save file [C:\…\EldenRing\7656…\ER0000.sl2 (Auto-detected)] [Profile 1▾] [Browse…] [⟳] │ save file bar
│ Outputs       ├──────────────────────────────────────────────────────┤
│ ▓ >_ Stdout   │ Page title                         [page-level control] │
│   ((•)) Discord (Connected) │ description                          │
│               │ ┌ main column ─────────────┐ ┌ side column ────────┐  │ page
│               │ │ cards                    │ │ cards               │  │
│               │ └──────────────────────────┘ └─────────────────────┘  │
│ [T] Tarnished │                                                      │
│ Slot 1 · Lv126├──────────────────────────────────────────────────────┤
│               │ ● Watching ER0000.sl2 · 14:02:31  Discord · Connected │ status bar 28 px
└───────────────┴──────────────────────────────────────────────────────┘
   sidebar 220 px
```

## Window

- Default 1280×820, minimum 960×640, resizable. Position and size persist in settings.
- Client-side decorations: there is no separate title bar row. The sidebar header shows the app identity; the content column's top 32 px is the drag area with the window controls on the right.
- Background `background`.

## Window controls

- Minimize, maximize/restore, close: 44×32 each, Lucide `minus`, `square`, `x` at 14 px in `muted_foreground`, accessible labels. Hover: `muted` background; close hover: `destructive` at 20%.
- The empty part of the 32 px row drags the window; double-click toggles maximize.

## Save file bar

See [save-path-bar.md](save-path-bar.md). Sits under the window controls on every page, padding 0 24 12, bottom `border`.

## Sidebar

See [sidebar.md](sidebar.md). 220 px, full height.

## Page

- Padding 24. Scrolls vertically when taller than the window; sidebar, save file bar, and status bar never scroll.
- Header row: page title (h1, 18 px semibold) and a one-line description in `muted_foreground` on the left, one page-level control on the right (Stdout: output mode tabs; Discord: the "Connect while Elden Ring runs" and "Update on save change" switches, stacked).
- Every page's content is a column centered in the page area (`widgets::page::centered_page`, padding 24): Stdout and Discord up to 876 px (520 + 16 + 340, a main and a side column), Settings up to 720 px. The page scrolls vertically.
- Body: two columns that wrap. Main column grows from 420–520 px, side column from 320–340 px, gap 16. Below ~800 px of page width the side column drops under the main column.
- Content is grouped in shadcn cards: `card` background, 1 px `card_border`, radius 10, padding 16; card title 14 px medium with an optional description line under it.

## Status bar

- 28 px, top `border`, 11 px text in `muted_foreground`, padding-x 24.
- Left: watcher state with a 6 px dot and words: "Watching ER0000.sl2 · last change 14:02:31", "Save not found", "Reading… (retry 3/8)", "Parse error: …" (only for parser failures; a temp-copy or guard error shows its own message without that label).
- Right: Discord state: "Discord · Connected as <name>", "Discord · Running", "Discord · Connecting", "Discord · Offline", "Discord · Error 4000" (the code when Discord sent one).
- Clicking the left part focuses the save file bar; clicking the right part opens the Discord page.

## Keyboard

| Keys | Action |
|---|---|
| `Ctrl+1` / `Ctrl+2` | Stdout / Discord page |
| `Ctrl+,` | Settings page |
| `Ctrl+O` | Browse for a save file |
| `Ctrl+R` | Detect the save again |
| `Ctrl+Enter` | Update presence (Discord page) |
| `Tab` / `Shift+Tab` | Focus in reading order: sidebar → window controls → save file bar → page |

Every control has the shadcn focus style: border `ring` plus a 2 px `ring` halo at 30–50%.
