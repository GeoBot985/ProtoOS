# ProtoOS GUI-00 — Themes and Visual Styling

**Status:** Prototype data model; design proposal only.

## Separation

Widget behavior and geometry are owned by toolkit state. `Theme` provides appearance data and does not install executable code or callbacks. The same window, button and label drawing functions consume either appearance configuration. Changing theme preserves window and application state; the caller invalidates the desktop to redraw.

## Prototype themes

- **ProtoOS Classic:** flat controls, restrained blue/gray palette, compact title bars, square edges and a warm focus marker.
- **ProtoOS Blue:** brighter blue desktop/title/taskbar palette, softer visual separation by color, larger spacing and title metrics.

The palettes and tiny 5×7 bitmap glyph table are original. No Microsoft assets, wallpaper, icons, fonts or copied theme definitions are included.

Themeable fields in the prototype include desktop/window/frame/title/taskbar/button/focus/text colors and title height, border width and spacing. The style lookup covers normal, hovered, pressed, disabled and focused controls. The catalogue for future work includes close/minimize/maximize buttons, menus, text input, lists, scrollbars, font families, icons, corner radius, selected state and accessibility indicators.

## Representation choice

For the first no-filesystem prototype, compile-time Rust theme structs are the smallest typed and auditable representation. JSON/TOML parsing would add dependencies and runtime validation without user-installed themes or storage. A future theme-file format remains open; a data-only schema should validate bounds, required contrast/fallback values and asset ownership before use.

## Switching and fallback

`ThemeId::Classic` and `ThemeId::Blue` resolve to built-in values. A missing style value falls back to the theme's base button/label value; unsupported theme IDs cannot be loaded from external data in this prototype. To switch, update the selected ID and invalidate the window/screen. Widget state and geometry stay application-owned and unchanged. A safe fallback can always select ProtoOS Classic.

## Future path — not implemented

Theme package installation, live preview, accent colors, user editor, inheritance/overrides, external-font licensing, per-display scaling, contrast/accessibility checks and adaptive reduction of expensive effects require a later owner-approved scope. No executable theme plugin mechanism is proposed.
