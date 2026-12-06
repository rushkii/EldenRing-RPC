# Sidebar

shadcn `Sidebar` pattern: header with the app identity, one menu group, footer with the character being played.

## Structure

```
[⚔] EldenRing RPC          header: app mark (32 px, primary) + name + version
    v0.1.0

Outputs                    group label (11 px, muted_foreground)
▓ >_   Stdout              menu button, active
  ((•)) Discord (Connected) menu button with status badge

                           flexible space

⚙  Settings                menu button (Ctrl+,)
[T] Tarnished              footer: active character
    Slot 1 · Lv 126 · 63h 48m
```

Width 220 px, full window height, background `sidebar`, right `border`, padding 8.

## Header

- App mark: 32 px square, radius 8, `primary` background, Lucide `swords` in `primary_foreground`.
- "EldenRing RPC" 13 px semibold; version 11 px `muted_foreground`.

## Menu buttons

| Item | Lucide icon | Extra |
|---|---|---|
| Stdout | `terminal` | none |
| Discord | `radio` | badge on the right with the Discord state word: Running and Connected (`success`; they differ by label), Connecting (`warning`), Offline (`muted`), Error (`destructive`) |
| Settings | `settings` | pinned above the character card; opens [settings-page.md](../pages/settings-page.md) |

The Discord brand logo is not used.

States (shadcn `SidebarMenuButton`, mira sizes):
- **Default**: h 32, padding 8, radius 8, 12 px text in a light zinc (`#d4d4d8`), icon 16 px.
- **Hover**: `sidebar_accent` background, `foreground` text.
- **Active**: `sidebar_accent` background, `foreground` text, medium weight. Exposed as the current page to accessibility.
- **Focus**: 2 px `ring` halo.

Order is fixed: Stdout, Discord. Future outputs go under the same "Outputs" group.

## Footer: active character

Shaped like shadcn's `NavUser` block.

| Part | Source | Empty state |
|---|---|---|
| Avatar | first letter of the name on `muted`, 32 px, radius 8 | "?" |
| Name (semibold) | `stats.name` | "No active character" |
| Line 2 (11 px, `muted_foreground`) | `Slot {slot} · Lv {level} · {playtime}` | hidden |

Updates on every save change. When the last parse failed it keeps the last good values and shows a "Stale" `warning` badge.

Clicking it opens the Stdout page with the placeholder filter cleared, as a shortcut to "which values can I use?".
