---
version: 1
slug: "src-app-tsx"
primary_target: "src/App.tsx"
related_targets: ["src/components/SkillRow.tsx","src/components/SettingsPanel.tsx"]
---

# Library and app shell

Scope: the whole Ferrule app shell, led by the library screen, plus settings, install, auto, sharpen and drift panels in the same world. Mode: Operate.

Audience and task: a developer with about 250 skills across five harnesses, opening Ferrule to see what they have, then toggling, converting or cleaning up. Must show every skill's name, description, duplicate and invisible state, and its state in every harness at once. Must stay keyboard operable.

Constraints from the user: no hacker-terminal look (mono everywhere, glow, all-caps labels), no boxes inside boxes. Brand colour left open.

## Direction contract

THESIS: The library is a chart of elements. Each harness is an element with a symbol and a family colour, and every skill row reads across aligned harness columns. Refuses the dark dev-tool dashboard: near-black, neon accent, tracked mono labels, metric cards, boxed panels.

OWN-WORLD: Chart-paper ground #F5F5F2, white for raised and selected, one-pixel rules #D9D9D3, ink #17191E, dim #5A5F69. Family fills: Cc #C2441E, Cx #2F6FD0, Oc #187A5A, Ag #C2417F, Pa #E0A82E (ink text), Sh #5F6672. Problems #B42318. Segoe UI Variable, symbols in Display semibold, tabular numerals. No radius, no shadows on rows, no tracked caps.

STORY: The visitor sees the size of the library in one line, scans names down the left and harness presence across the right, filters by clicking a harness symbol, flags or search, toggles a cell, and opens a row for deployment detail and link conversion.

FIRST VIEWPORT: 56px top bar: wordmark, search across the middle, Rescan, Auto, Settings, then Install as the one dark button. Summary line under it: skill count large, harness count, duplicate groups and invisible as toggle filters, scan time at right. Then the column head: "Skill" left, one 72px column per harness with symbol at 24px, name and count beneath, a 2px ink rule under the head. Rows 64px: name semibold, flag text, one-line description; cells 40px filled, hollow, struck or blank.

FORM: Periodic table wall chart, candidate 7 of 7 on my ordered list, assigned by the roll. seed:f2de093837ad94df. Raises: state is a mark in a fixed cell (timetable slide rack); one-pixel rules, no radius, three neutral values (centre-rail reference); a changed row keeps a marker until the next scan (gate board).

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

BUILD NOTE: The head symbols are 24px letters in a filled 44px tile, not bare coloured letters as in the sketch. Paseo's yellow #E0A82E as text on the ground is about 2:1 and fails 3:1, so every head keeps a filled tile. A harness that is missing shows bare dim letters, so it cannot be read as an Off cell. The changed-row marker is a text flag (Changed) because a coloured inset bar is banned.
