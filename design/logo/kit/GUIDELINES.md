# Ferrule logo guidelines

## 1. The logo

The mark is two jigsaw halves, one ink and one brass, joined by a single seam into one square. It stands for skills from separate tools fitting together and staying in step. The brass half refers to the name: a ferrule is the metal band that joins a handle to its tool.

Versions: horizontal (primary), stacked, symbol only, wordmark only. Each comes in full colour, reversed (for dark backgrounds), black, white and brass.

The masters are `ferrule-*.svg` in this folder. Rebuild them with `python build.py`. The PNGs in `png/` are renders for screens and slides. The files in `web/` are for browser tabs and sites. The files in `tauri-icons/` are for the desktop app. They are copied into `src-tauri/icons`, and a test fails if the two drift apart.

## 2. Clear space

Keep a clear zone of one tab head (a quarter of the symbol's width) on every side of the logo. The zone grows and shrinks with the logo, so never use a fixed distance.

## 3. Minimum size

| Version | Screen |
| --- | --- |
| Horizontal | 96 px wide |
| Stacked | 64 px wide |
| Symbol | 16 px, and use `ferrule-symbol-small.svg` at 32 px and below |
| App icon | 16 px, and use `ferrule-app-icon-small.svg` at 32 px and below |

The small-size cut has a wider seam and larger tabs so the seam stays open when the mark is tiny. At 16 px the two tabs shrink to a few pixels, so expect a split square with a notch. That is the intended reading.

## 4. Colour

| Name | HEX | RGB | CMYK (rough) |
| --- | --- | --- | --- |
| Ink | `#15181D` | 21, 24, 29 | 28, 17, 0, 89 |
| Brass | `#C9801E` | 201, 128, 30 | 0, 36, 85, 21 |
| White | `#FFFFFF` | 255, 255, 255 | 0, 0, 0, 0 |

The CMYK values come from a plain formula, not from a print proof. Have a printer proof them before a print run. No Pantone match has been chosen.

Contrast, measured: ink on white 17.8 to 1, white on ink 17.8 to 1, brass on ink 5.6 to 1, brass on white 3.2 to 1. Brass on white passes for graphics such as the mark but is too weak for body text, so never set text in brass on white.

Approved pairings:

- Full colour on white or a light grey.
- Reversed (white and brass) on ink or any dark background. The full-colour mark loses its ink half on dark, so always switch to the reversed files there.
- The app icon (white and brass on an ink tile) anywhere, since it carries its own background.
- One colour: black on light, white on dark, and white on brass. Brass on brass is not allowed.

On photos, use the black or white version on a calm area, or put the app icon tile behind the mark.

## 5. Typography

The wordmark is drawn as shapes: a monoline letter set with round ends, 20 units thick on a 104-unit cap height. It is not a font, so do not retype it. Use the files.

For text next to the logo, use any plain sans. Nothing in the kit depends on a particular font, and there are no font licences to track.

## 6. Don'ts

- Don't stretch, squash or rotate the mark.
- Don't recolour outside the palette, or swap which half is brass.
- Don't add shadows, outlines, gradients or glows.
- Don't pull a lockup apart or resize its parts.
- Don't put the full-colour mark on a dark or brass background.
- Don't put the mark on a busy background without a tile.
- Don't retype the wordmark.

## 7. What is not done

- No trademark or reverse-image search has been run. Do one before wide use. Jigsaw marks are common.
- The wordmark is original geometry, but it has had no type-designer review.
- The `.ico` and `.icns` icons are built from renders, and the tile icon has only been checked as images, not inside the installed app.
- The mockups on the board were made by the board tool. Their placeholder text, such as the terminal lines, is not real Ferrule output.
