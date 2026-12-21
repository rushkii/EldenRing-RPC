# Stdout Page

Shapes what the GUI prints to stdout on each save change, with the same rules as the CLI ([workflow.md §9](../workflow.md#9-output-exists)). The GUI process writes this stream so it can still be piped (`eldenring-rpc-gui | other-tool`); the page also shows the equivalent `elden-watch` command for headless use.

## Layout

```
Stdout                                              [ Text | JSON | Pretty JSON ]
One entry is printed per save change. …

┌ Template ─────────────────── [Reset to default] ┐  ┌ Placeholders   52 keys · values from the active slot ┐
│ [slot {slot}] {name} | Lv {level} | …           │  │ [Filter, e.g. hp or bless              ]          │
│ Click a placeholder to append it. …             │  │ IDENTITY                                           │
└─────────────────────────────────────────────────┘  │ [{slot}|1] [{name}|Tarnished] [{level}|126] …     │
┌ Preview ─────────── 6 placeholders · 0 unknown ┐  │ PROGRESS                                           │
│ [slot 1] Tarnished | Lv 126 | Runes 76851 | …   │  │ …  (scrolls inside the card)                       │
│ ─────────────────────────────────────────────── │  └────────────────────────────────────────────────────┘
│ CLI  elden-watch --format "[slot {slot}] …" [⧉] │
└─────────────────────────────────────────────────┘
```

## Output mode (page header)

Segmented control: **Text** (default), **JSON**, **Pretty JSON**, matching `--output text|json|pretty-json`. Rendered as shadcn `Tabs` (`muted` list, the selected trigger raised with a border).

Switching to a JSON mode:
- disables the template input (dimmed) and shows "Ignored in JSON modes. Switch to Text to use the template." as the card description;
- swaps the preview for a JSON sample of the current save (`schema_version` 1);
- changes the CLI line to `elden-watch --output json` / `--output pretty-json`.

Clicking a placeholder chip while in a JSON mode switches back to Text and appends it.

## Template card

- Single-line mono input, 40 px (`gpui-component` large size). Output is one line per change, so newlines are not accepted (pasted newlines become spaces).
- Default: `[slot {slot}] {name} | Lv {level} | Runes {runes} | {map} | {playtime}`.
- **Reset to default** restores it.
- Helper text: "Click a placeholder to append it. Unknown keys and stray braces are printed as-is."
- The template and the output mode are saved to settings on every change (debounced 500 ms; the workspace writes only the last edit).

## Placeholder card

The reference the user asked for: every key, grouped, with its current value.

- Header: "Placeholders" and "N keys · values from the active slot".
- Filter input: substring match on the key; groups with no match are hidden.
- Groups, in this order, from the text formatter's own key list (`output::text::PLACEHOLDER_GROUPS`, 52 keys today, so CLI and GUI cannot drift; the header count is computed from it):

| Group | Keys |
|---|---|
| Identity | `slot`, `name`, `level`, `version` |
| Progress | `runes`, `runes_memory`, `map`, `region`, `area`, `place`, `playtime` |
| Attributes | `vigor`, `mind`, `endurance`, `strength`, `dexterity`, `intelligence`, `faith`, `arcane` |
| Gauges | `hp`, `hp_max`, `hp_base_max`, `fp`, `fp_max`, `fp_base_max`, `stamina`, `stamina_max`, `stamina_base_max` |
| Status buildup | `buildup_poison`, `buildup_rot`, `buildup_bleed`, `buildup_death`, `buildup_frost`, `buildup_sleep`, `buildup_madness` |
| Character | `chr_type`, `body_type`, `archetype`, `voice_type`, `starting_gift` |
| Misc | `memory_stones`, `extra_talisman_slots`, `summon_spirit_level`, `total_summons`, `coop_successes`, `invasion_successes`, `invaders_killed`, `scadutree_blessing`, `revered_spirit_ash_blessing`, `great_rune_active`, `max_crimson_flasks`, `max_cerulean_flasks` |

- Each key is a small outline chip (h 24, radius 6, `input_bg` fill): `{key}` in `foreground` mono, then the live value in `muted_foreground`. Clicking appends `{key}` to the template. Tooltip: "Insert {key}".
- The list scrolls inside the card (max height ~640 px) so the page does not grow with it.
- No active character: values show "–" and the header says "no active character".

When new keys are added to the formatter, they appear here with no GUI change. Update the table above and [workflow.md](../workflow.md) together.

## Preview card

- Renders the template with the active slot, exactly as the formatter would: `output::text::template_segments` splits it into literal, resolved, and unknown parts, and `render_template` is built on the same function.
- Highlighting: literal text in `text`; resolved values in `link` blue on `primary` at 16%; unknown `{keys}` left as typed, in `destructive` text with a wavy underline.
- Meta in the header: "N placeholders · M unknown" (N counts known and unknown). When M > 0, a destructive `Alert` under the preview: "Unknown placeholder {foo}. It prints literally." (several: "Unknown placeholders {foo}, {bar}. They print literally.")
- Empty template: "(empty line)" in `ring` grey.
- No active character: shows `no active character`, the line the CLI prints in that case, and no meta.
- Control characters in values are shown as `?`, as on stdout.

## CLI line

Under a divider: "CLI" and the equivalent command (`elden-watch --format '<template>'` or `elden-watch --output json`), mono, single line with ellipsis, plus a Copy icon button. The template and path are PowerShell single-quoted literals: `$` and backticks stay literal, and `'` (plus the typographic single quotes PowerShell also treats as quotes) is doubled. An empty template stays `--format ''`. Known limit: Windows PowerShell 5.1 drops an empty argument and strips `"` inside an argument when calling a native program, so those two cases only round-trip in PowerShell 7.3+. When the GUI watches a file the CLI's own detection would not pick (a **Manual** path, or a pinned profile other than the most active one), the quoted save path is appended (`SaveSource::cli_save_path`): shown with the Steam ID masked, copied with the real path.
