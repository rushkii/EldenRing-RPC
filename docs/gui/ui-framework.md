# UI Framework: GPUI

## Choice

The GUI uses **GPUI**, the GPU-accelerated UI framework from the Zed editor (crate `gpui`).

| Need | Why GPUI fits |
|---|---|
| Native, small, fast | Renders straight to the GPU (DirectX on Windows, Metal on macOS, Vulkan/Blade on Linux); no webview, no bundled browser. |
| Rust end to end | The watcher and parser are Rust; the UI shares their types directly, no IPC or serialization in between. |
| Live data | Entity + `cx.notify()` model makes "save changed → repaint" one call. |
| Custom look | Styling is code (Tailwind-like builder methods), so the dark theme in [design-tokens.md](design-tokens.md) maps one to one. |

Alternatives considered: `egui` (immediate mode, harder to make look native and polished), `iced` (Elm model, fine but weaker text input story on Windows), Tauri (webview, larger footprint, second language). GPUI was picked by the project owner.

## Companion crate for widgets

GPUI itself ships primitives (`div`, text, images, scrolling, focus, actions), not form controls. The pages need text inputs, selects, radios, checkboxes, number inputs, and date-time pickers, so the GUI uses **`gpui-component`** (Longbridge), which provides `Input`, `Select`/`Dropdown`, `Radio`, `Checkbox`, `Switch`, `Button`, `NumberInput`, `DatePicker`, `Tooltip`, and a theme system. Its components and theme are modelled on shadcn/ui, which makes it the natural fit for the shadcn-svelte look in [design-tokens.md](design-tokens.md).

Rules:
- Pin `gpui` and `gpui-component` to versions that are known to build together; upgrade them together.
- Theme `gpui-component` from [design-tokens.md](design-tokens.md); never leave its default colors visible.
- If a widget is missing, build it as a small GPUI component in `src/gui/widgets/`, not by pulling in another UI crate.

## How GPUI is used here

| GPUI concept | Use in this app |
|---|---|
| `Application::new().run(...)` | Entry point of the GUI binary. |
| `cx.open_window(WindowOptions { .. }, ..)` | One main window, default size 1280×820, minimum 960×640. |
| Client-side decorations (`WindowDecorations::Client`, transparent title bar) | No title bar row: app identity in the sidebar header, window controls in a 32 px drag row ([layout.md](../ui/layout.md)); fall back to the native frame if the platform refuses. |
| `Entity<AppState>` | The single app model (save status, parsed save, active slot, settings, Discord status). |
| `impl Render for Workspace` | Root view: title bar, save file bar, sidebar, page, status bar. |
| `cx.spawn` / `background_executor` | Bridge from the watcher thread and the Discord IPC thread into the UI (see [architecture.md](architecture.md)). |
| `cx.notify()` | Called after every state change that must repaint. |
| Actions + key bindings | `ctrl-1` Stdout, `ctrl-2` Discord, `ctrl-o` Browse save, `ctrl-enter` Update presence. |

Styling example (sidebar item, active):

```rust
div()
    .h(px(32.))
    .px(px(8.))
    .flex()
    .items_center()
    .gap(px(8.))
    .rounded(px(8.))
    .bg(theme.sidebar_accent)
    .text_color(theme.foreground)
    .text_xs()
    .font_medium()
    .child(Icon::new(IconName::SquareTerminal).size_4())
    .child("Stdout")
```

## Fonts

Bundle the fonts with the binary (`cx.text_system().add_fonts(...)`), so the look does not depend on what is installed:

| Role | Font |
|---|---|
| All UI text (titles included), as in the shadcn-svelte reference | Inter |
| Paths, templates, placeholders, JSON | JetBrains Mono |

Both are under the SIL Open Font License; keep their license files next to the font files.

As built: `assets/fonts/inter/` (Inter 4.1: Regular, Medium, SemiBold) and `assets/fonts/jetbrains-mono/` (JetBrains Mono 2.304: Regular, Medium), each with its `OFL.txt`, embedded by `gui::fonts::register_bundled_fonts`. The user can swap either family for an installed font on the Settings page ([settings-page.md](../pages/settings-page.md)).

## Binary layout

Keep the CLI and the GUI as two binaries over one library, so the CLI stays dependency-light:

```
src/lib.rs          shared: snapshot, watcher, temp_copy, save/, output/, active_slot
src/main.rs         CLI binary (elden-watch), unchanged
src/bin/gui.rs      GUI binary, wiring only
src/gui/            GUI modules (see architecture.md)
```

GPUI and `gpui-component` are behind a `gui` Cargo feature so `cargo build` of the CLI does not compile them.
