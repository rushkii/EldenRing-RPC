# Design Tokens

The GUI follows **shadcn-svelte**, configured as in the reference project ([rushkii/storage.kiizuha.dev](https://github.com/rushkii/storage.kiizuha.dev/tree/main), `components.json` + `src/routes/layout.css`):

| Setting | Value | Meaning here |
|---|---|---|
| `style` | `mira` | Compact density: 12 px base text, 28 px controls, 20 px badges |
| `baseColor` | `zinc` | Neutral greys with a faint blue tint |
| `iconLibrary` | `lucide` | All icons are Lucide, 2 px stroke, 14–16 px |
| `menuAccent` | `bold` | Menu highlight uses the primary color, not grey |
| `--radius` | `0.625rem` (10 px) | Base radius |
| Font | Inter (variable) | UI text; JetBrains Mono for code |

The desktop app ships the **dark** theme (`.dark` block). The light values are kept in the reference CSS for a later light mode. Tokens live in `src/gui/theme.rs`, the only place colors are written.

## Color (dark)

Hex values are the sRGB conversions of the `oklch()` values in `layout.css`. Values with alpha are kept as alpha so they blend correctly.

| Token | CSS source | Value | Use |
|---|---|---|---|
| `background` | `--background` | `#09090b` | Window, page area |
| `foreground` | `--foreground` | `#fafafa` | Primary text |
| `card` | `--card` | `#18181b` | Cards |
| `card_border` | `ring-foreground/10` | `#fafafa` @ 10% (≈ `#2e2e32` on card) | Card outline |
| `sidebar` | `--sidebar` | `#18181b` | Sidebar |
| `sidebar_accent` | `--sidebar-accent` | `#27272a` | Active / hover sidebar item |
| `sidebar_primary` | `--sidebar-primary` | `#2b7fff` | Sidebar highlights |
| `secondary` / `muted` | `--secondary`, `--muted` | `#27272a` | Tabs list, avatar fallback, preview buttons |
| `muted_foreground` | `--muted-foreground` | `#a1a1aa` | Descriptions, labels, status bar |
| `border` | `--border` | `#fafafa` @ 10% (≈ `#27272a` on background) | Dividers, header and footer borders |
| `input` | `--input` | `#fafafa` @ 15% (≈ `#3a3a3e` on card) | Input and outline-button borders |
| `input_bg` | `bg-input/30` | `#fafafa` @ 4.5% (≈ `#212124` on card) | Input fill |
| `ring` | `--ring` | `#71717a` | Focus ring (2 px at 30–50%) |
| `primary` | `--primary` | `#193cb8` | Primary button, switch on, app mark |
| `primary_foreground` | `--primary-foreground` | `#eff6ff` | Text on primary |
| `link` | blue-400 | `#60a5fa` | Links, text buttons, resolved values (`#93c5fd` on `primary` @ 16%) |
| `destructive` | `--destructive` | `#ff6467` (text `#ff8a8c`) | Errors; destructive buttons and badges use it at 10–20% as background |

Not in shadcn; added in the same style (400 text on 12% fill):

| Token | Value | Use |
|---|---|---|
| `success` | `#34d399` on `rgba(52,211,153,.12)` | Auto-detected, Connected, Watching dot |
| `warning` | `#fbbf24` on `rgba(251,191,36,.12)` | Several profiles, Connecting |

Status is never shown by color alone: every badge or dot sits next to a word.

## Type

| Role | Size / line | Weight |
|---|---|---|
| Page title (h1) | 18 / 1.3, tracking −0.01em | 600 |
| Card title | 14 | 500 |
| Body, inputs, buttons (`text-xs/relaxed`) | 12 / 1.625 | 400 / 500 |
| Sidebar group label, status bar | 11 | 500 / 400 |
| Badge | 10 | 500 |
| Mono (paths, template, placeholders, JSON) | 11–12, JetBrains Mono | 400 |

## Size, spacing, radius (mira)

| Element | Size |
|---|---|
| Button default / `sm` / `lg` | h 28 / 24 / 32, padding-x 8–10 |
| Icon button | 28 × 28 |
| Input, select | h 28, padding-x 8 |
| Badge | h 20, fully rounded |
| Sidebar menu button | h 32, padding 8 |
| Tabs list / trigger | h 32 with 3 px inset / h 26 |
| Switch | 32 × 18 |
| Radio, checkbox | 16 |
| Card | padding 16, gap 12, radius 10 |

Radius scale from `--radius` (10 px): `sm` 6, `md` 8, `lg` 10, `xl` 14. Inputs and buttons use `md`, cards `lg`, chips `sm`.

Spacing: page padding 24; gap between cards 16; inside cards 8–12.

## Mapping to GPUI

`gpui-component`'s theme is itself modelled on shadcn/ui, so most tokens map by name (`background`, `foreground`, `primary`, `primary_foreground`, `secondary`, `muted`, `muted_foreground`, `border`, `input`, `ring`, `destructive`, `sidebar`, `sidebar_accent`, …). Check the field names against the pinned `gpui-component` version.

```rust
pub fn apply_shadcn_zinc_dark(theme: &mut gpui_component::Theme) {
    theme.background = rgb(0x09090b).into();
    theme.foreground = rgb(0xfafafa).into();
    theme.card = rgb(0x18181b).into();
    theme.primary = rgb(0x193cb8).into();
    theme.primary_foreground = rgb(0xeff6ff).into();
    theme.muted_foreground = rgb(0xa1a1aa).into();
    theme.border = rgba(0xfafafa1a).into();
    theme.input = rgba(0xfafafa26).into();
    theme.ring = rgb(0x71717a).into();
    theme.destructive = rgb(0xff6467).into();
    theme.radius = px(10.);
    // ... every token above
}
```

Our own `success` / `warning` tokens live in a small `AppColors` global next to it.
