---
name: Ferrule
description: One local library of agent skills, read as a chart of elements across every harness.
colors:
  ground: "#f5f5f2"
  raised: "#ffffff"
  rule: "#d9d9d3"
  rule-strong: "#b4b4ad"
  ink: "#17191e"
  ink-hover: "#2c2f37"
  dim: "#5a5f69"
  problem: "#b42318"
  problem-soft: "#fbecea"
  el-cc: "#c2441e"
  el-cx: "#2f6fd0"
  el-oc: "#187a5a"
  el-ag: "#c2417f"
  el-pa: "#e0a82e"
  el-sh: "#5f6672"
  el-other: "#3b3f47"
  on-el: "#ffffff"
  on-pa: "#17191e"
typography:
  display:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, sans-serif"
    fontSize: "30px"
    fontWeight: 600
    lineHeight: 1
    fontFeature: "tnum"
  symbol:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, sans-serif"
    fontSize: "24px"
    fontWeight: 600
    lineHeight: 1
  headline:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, sans-serif"
    fontSize: "19px"
    fontWeight: 600
    letterSpacing: "-0.01em"
  title:
    fontFamily: "Segoe UI Variable Display, Segoe UI, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 600
  row-name:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
  caption:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: 1.25
  mono:
    fontFamily: "Cascadia Mono, Consolas, ui-monospace, monospace"
    fontSize: "12px"
    fontWeight: 400
rounded:
  none: "0px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  gutter: "32px"
components:
  button-secondary:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    rounded: "{rounded.none}"
    padding: "0 14px"
    height: "36px"
  button-secondary-active:
    backgroundColor: "{colors.ground}"
  button-primary:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.raised}"
    rounded: "{rounded.none}"
    padding: "0 14px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.ink-hover}"
  button-danger:
    backgroundColor: "{colors.problem}"
    textColor: "{colors.raised}"
    rounded: "{rounded.none}"
    padding: "0 14px"
    height: "36px"
  button-compact:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    rounded: "{rounded.none}"
    padding: "0 14px"
    height: "32px"
  field:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    rounded: "{rounded.none}"
    padding: "0 12px"
    height: "36px"
  field-mono:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.mono}"
    rounded: "{rounded.none}"
    padding: "0 12px"
    height: "36px"
  head-tile:
    backgroundColor: "{colors.el-cc}"
    textColor: "{colors.raised}"
    typography: "{typography.symbol}"
    rounded: "{rounded.none}"
    size: "44px"
  head-tile-paseo:
    backgroundColor: "{colors.el-pa}"
    textColor: "{colors.ink}"
    typography: "{typography.symbol}"
    size: "44px"
  head-tile-missing:
    textColor: "{colors.dim}"
    typography: "{typography.symbol}"
    size: "44px"
  column-head-pressed:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.ink}"
    typography: "{typography.caption}"
    width: "72px"
  chart-cell-on:
    backgroundColor: "{colors.el-cx}"
    textColor: "{colors.raised}"
    rounded: "{rounded.none}"
    size: "40px"
  chart-cell-off:
    textColor: "{colors.dim}"
    rounded: "{rounded.none}"
    size: "40px"
  chart-row-open:
    backgroundColor: "{colors.raised}"
    padding: "0 32px"
  problem-strip:
    backgroundColor: "{colors.problem-soft}"
    textColor: "{colors.problem}"
    padding: "12px 32px"
  top-bar:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.ink}"
    typography: "{typography.headline}"
    height: "56px"
    padding: "0 32px"
---

# Design System: Ferrule

## Overview

Creative North Star: "The Table of Skills"

The library is a wall chart of elements. Each harness is an element with a two-letter symbol and a family colour, and every skill is a row that reads across one fixed column per harness. A skill's state in a harness is a mark in a fixed cell: filled, filled with a notch, filled with a base bar, hollow, struck, or blank. The eye scans names down the left and presence across the right, and the whole library stays legible at 250 rows.

The material is chart paper. A warm off-white ground, white for anything raised or selected, one-pixel rules, near-black ink and a single dim grey carry everything that is not a harness. Colour belongs to the harnesses and to problems; nothing else is tinted. There are no corners, no shadows and no boxes around groups. Sections are separated by a rule above them, and status is coloured text.

Dark mode is the same chart at night: warm graphite paper, raised surfaces a step lighter than the ground, and the same family hues lifted so each still reads as a solid mark. It follows the Windows app setting unless Settings > Appearance picks Light or Dark. The system refuses the developer dashboard in either theme: neon accent, glow, tracked monospace capitals, metric cards and boxed panels. Monospace appears only where the content is literally a path or folder name.

Key Characteristics:
- Chart paper ground, white raised surfaces, one-pixel rules, three neutral text values.
- One family colour per harness, used for its symbol tile and its filled cells.
- Square everything: zero radius on every control, tile and cell.
- Flat: depth comes from a raised surface against the ground and from a heavy ink rule. There are no shadows.
- Status is a coloured word, and every colour mark also has a shape or a word.
- Segoe UI Variable throughout, with the Display optical size for symbols, numbers and headings.

## Colors

A quiet paper-and-ink neutral set carrying a row of saturated element colours that only appear inside the chart.

### Primary
- Chart Ink (ink): all primary text, the one primary button per screen, the 2px rule under the column head, the global focus ring and the pressed outline on a harness column. Ink hover (ink-hover) is the primary button's hover fill only.

### Secondary
- The element family. Claude Code Rust (el-cc), Codex Blue (el-cx), OpenCode Green (el-oc), Antigravity Magenta (el-ag), Paseo Yellow (el-pa), Shared Slate (el-sh), and Unknown Graphite (el-other) for any harness Ferrule has no colour for. Each fills its column's head tile and its on cells, with white text, except Paseo Yellow, which always takes ink text.

### Tertiary
- Problem Red (problem): duplicate flags and counts, drift labels, field errors, old-folder placements and the danger button. Problem Wash (problem-soft) is the background of the problem strip and the drift section.

### Neutral
- Chart Paper (ground): the window background, the top bar and the sticky column head.
- Raised White (raised): buttons, fields, an open row and its detail, a hovered or pressed column head, the update notice, and the notch inside a copy cell.
- Hairline (rule): every one-pixel rule, control border and off-cell outline.
- Strong Hairline (rule-strong): hovered field borders, the resting underline on summary filter toggles, and the scrollbar thumb.
- Dim Grey (dim): descriptions, secondary words in the summary line, column names, placeholders and the Invisible flag.

### Dark
The dark palette overrides every token above except the two text-on-fill colours. Ground #181816, raised #22221f, rule #34342f, rule-strong #57574f, ink #ecebe5, ink-hover #d3d2cb, dim #a6a59c, problem #f2806e, problem-soft #371d18. The family keeps its hues, lifted where the light value would sink into the ground: el-cc #d9572f, el-cx #4a82dc, el-oc #2f9a74, el-ag #cf5590, el-pa #e0a82e, el-sh #7b8290, el-other #6b707b. Because ink and raised swap in the dark palette, a family fill never takes them for its text. It takes On Fill (on-el), white in both themes, or On Paseo (on-pa), ink in both themes. palette.test.mjs checks every text and fill pairing in both palettes.

### Named Rules
The Element Rule. A family colour appears only in its own harness column, as its head tile and its filled cells, and in the sample marks of the chart key. It never marks a button, a heading or a status word, so a block of colour always means "this skill is in this harness".

The Paseo Rule. Paseo Yellow fails contrast as text on the light ground, so it is only ever a fill with On Paseo text on it. Every head symbol keeps a filled tile for the same reason.

The Shape Too Rule. No state is colour alone. On, copy, own folder, off and old folder differ in fill, notch, base bar, outline and strike, and flags are words.

## Typography

Display Font: Segoe UI Variable Display (with Segoe UI, system-ui)
Body Font: Segoe UI Variable Text (with Segoe UI, system-ui)
Mono Font: Cascadia Mono (with Consolas), for paths and folder names only

Character: the native Windows 11 face at two optical sizes. Display carries the chart's symbols and counts with tight, heavy letterforms; Text carries reading at 14px.

### Hierarchy
- Display (600, 30px, line-height 1, tabular numerals): the four counts in the summary line. The word after each count is body text in dim.
- Symbol (600, 24px in the head tile; 14px in a cell; 11px in the key): harness symbols.
- Headline (600, 19px, -0.01em): the Ferrule wordmark in the top bar, followed by " / Screen" in regular dim on other screens.
- Title (600, 17px): section headings on settings, install, auto and update screens.
- Row name (600, 15px): skill names in the chart, truncated to one line.
- Body (400, 14px, 1.45): descriptions, detail text, buttons and fields. Long descriptions cap at 72ch.
- Label (600, 12px): flags (Changed, Duplicate, Invisible), status words, drift labels and the chart key.
- Caption (400, 11px, tight leading): harness names and counts under the head tiles, wrapping and balanced at narrow widths.
- Mono (400, 12px, also inside fields and text areas): paths, folder ids and skipped entries.

### Named Rules
The Sentence Case Rule. Every label, flag, button and heading is sentence case with normal tracking. The only letter-spacing in the system is the wordmark's slight negative tracking.

The Counts Line Up Rule. Every number that can change (counts, scan time, progress) uses tabular numerals.

## Layout

The window is a column: a 56px top bar with a one-pixel rule under it, then one scrolling main area. Every full-width band (top bar, summary line, key, problem strips, column head, rows, detail) shares a 32px side gutter, so content edges align down the whole screen.

The library reads top to bottom: the summary line (counts as large numerals, duplicate groups and invisible as underlined toggle filters, scan time at the right), then the chart key with the active filters named beside it, then any drift and skipped entries, then the chart. The chart is a grid of a flexible name column followed by one fixed column per harness, 72px wide, narrowing to 64px below 960px window width. Column names wrap rather than truncate. The column head is sticky at the top of the scroll area. Rows are 64px at rest, set by the 40px cell with 12px above and below. Opening a row inserts a white detail band under it, its content capped at 880px.

Secondary screens (settings, install, auto) centre a single column at 880px maximum with 32px padding. Sections stack with a rule above each and 24px above and below. Lists inside sections are rule-separated rows on small fixed column grids; the settings harness list collapses to one column below 768px.

Spacing steps are 4, 8, 12, 16, 24 and 32px. Controls in the top bar sit 8px apart; summary items sit 28px apart.

## Elevation & Depth

The system is flat. There are no shadows anywhere. Depth is conveyed by tone and rule weight alone: raised surfaces sit on the paper ground (white in light, a lighter graphite in dark), the sticky column head is separated from the rows by a 2px ink rule, and rows are separated by one-pixel hairlines.

### Named Rules
The Paper Rule. Raising something means turning it Raised: white in light, a step lighter in dark. Hover, an open row and a pressed column all use Raised White on Chart Paper, never a shadow or a coloured tint. Text selection is a light ink tint.

## Shapes

Every corner is square: buttons, fields, tiles, cells, strips and the focus ring. Borders are one pixel in Hairline, darkening to ink on hover for controls and cells. Groups are never enclosed; a rule above a section or between list rows is the only structure. Recurring geometry is the square: the 44px head tile, the 40px cell, the 20px key swatch, and the small square notch in a copy cell.

### Named Rules
The No Box Rule. Nothing sits in a box inside another box. Sections get a rule above, lists get rules between rows, problems get a tinted full-width strip.

## Components

### Buttons
Plain rectangles, quiet until hovered.
- Shape: square corners (0px), one-pixel border, 36px tall, 14px horizontal padding, medium weight body text.
- Secondary: white fill, Hairline border, ink text. Hover darkens the border to ink; pressed fills with Chart Paper.
- Primary: ink fill and border with white text, hover to Ink hover. One per screen (Install skill in the top bar, Save or Install on panels).
- Danger: Problem Red fill with white text. It appears only as the armed second click of an overwrite or discard, replacing the secondary button in place.
- Compact: the same button at 32px, used inside list rows, problem strips and drift items.
- Text action: dim underlined text that turns ink on hover, for small actions such as "Use default" and "Clear filters" (which is ink).
- Disabled: 45% opacity with a not-allowed cursor. Colour transitions take 150ms.
- Focus: the global 2px ink outline, offset 2px.

### Inputs / Fields
- Style: 36px tall, white fill, Hairline border, 12px padding, dim placeholder. Path fields and text areas switch to 12px mono.
- Hover: border to Strong Hairline. Focus uses the global ink ring.
- Error: border turns Problem Red, with a Problem Red sentence under the field. Disabled fields drop to 60% opacity.
- Checkboxes and radios use ink as their accent colour.

### Navigation
The top bar is the only navigation: the wordmark at left, search across the middle (up to 520px), then Rescan, Auto and Settings as secondary buttons and Install skill as the primary at the right. Other screens replace the search and actions with the screen name after the wordmark and their own Back or Close action.

### Summary filters
Counts that also filter are buttons styled as underlined text: a 1px Strong Hairline underline at rest, the current colour on hover, and a 2px current-colour underline when pressed. Duplicate groups are Problem Red; invisible is dim with an ink count. A filter with a zero count loses its underline and disables. When any filter is on, a "Showing N of M" line names each active filter as an underlined ink word that removes it on click, followed by Clear filters.

### Column head
Each harness column head is a button that filters the chart to that harness. It stacks the 44px symbol tile, the harness name in caption dim, and the count (or "No folder", "Not found", "Can't read" in dim or Problem Red). Hover turns it white. Pressed turns it white with a one-pixel ink outline and the name in semibold ink. A missing harness shows its symbol as bare dim letters with no tile, so it cannot be mistaken for an off cell.

### Chart cell (signature)
A 40px square button centred in its column, showing the harness symbol at 14px Display semibold.
- Linked: filled with the family colour.
- Copy: filled, with a 7px white square in the top right corner.
- Own folder: filled, with a 2px base bar in the text colour; it cannot be switched off.
- Off: hollow, Hairline outline and dim symbol; hover darkens outline and symbol to ink.
- Old folder: dim symbol struck through, no outline until hover.
- Unavailable: blank, with no control.
A cell being changed pulses (motion-safe only) while every other cell drops to 60% and disables. The chart key under the summary repeats these marks at 20px in Shared Slate.

### Chart rows and detail
The name column holds the row name, flags after it in 12px semibold words (Changed in ink, Duplicate in Problem Red, Invisible in dim), and a one-line dim description. Rows hover to a translucent white and turn fully white when open. The detail lists placements first under "Where it is" as rule-separated rows (harness, how it is placed, mono path, and a compact convert button), then the full description, the folder id, and any duplicates. The whole chart is one tab stop; arrow keys move between names and cells, Home and End go to the row ends, and Ctrl with Home or End goes to the chart corners.

### Problem strip
A full-width Problem Wash band with the title in semibold Problem Red and the message in ink, with an optional compact Dismiss button at the right. The drift section uses the same wash with Problem Red rules at 20% between items.

## Do's and Don'ts

### Do:
- Do keep every corner at 0px and every rule at one pixel, with the single 2px ink rule under the column head.
- Do give each harness one fixed column (72px, 64px below 960px) and keep its colour inside that column.
- Do pair every colour state with a shape or a word, following the cell vocabulary of fill, notch, base bar, outline and strike.
- Do put On Paseo text on Paseo Yellow and On Fill text on every other family fill, in both themes.
- Do raise things by turning them white on the paper ground.
- Do write status as 12px semibold coloured words.
- Do use mono only for paths and folder names.
- Do keep a 32px side gutter on every full-width band.

### Don't:
- Don't add shadows, rounded corners or gradients.
- Don't box groups or nest boxes; use a rule above or between instead.
- Don't use a family colour on buttons, headings, status words or focus.
- Don't draw a coloured inset or side bar to mark a row; the changed marker is the word Changed.
- Don't use tracked capitals, monospace labels, glow, or a near-black canvas with a neon accent.
- Don't put Paseo Yellow on the ground as text.
- Don't add a second primary button to a screen.
