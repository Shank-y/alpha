# Phase 3 — responsive UI and design (Alpha v0.10)

This developer-preview milestone implements the five audited design areas on
the Core-based browser runtime. Alpha code controls all UI content, state,
actions, layout and style; generic Rust/Wasm validation and DOM adapter render
it. No per-app JavaScript, HTML or CSS is necessary.

Build examples/apps/tictactoe-styled.alpha or examples/apps/gallery.alpha with
the exact steps in [Phase 2](phase2-interactive-web.md). The previous game and
website compiler remain unchanged.

## Typed styles and responsive layout (F07, F08)

Add a style MAP to a view node. Use ordinary Alpha maps/functions to share
style/theme choices and derive styles from state. Compact overrides (up to
599px wide) and wide overrides (900px and above) apply after base styles.

```
Let tile_style is {"display":"grid","columns":3,"gap":12,"padding":16,"background":"#112233","color":"#FFFFFF","radius":12,"compact":{"columns":1,"padding":8}}
Return {"kind":"column","children":[],"style":tile_style}
```

Accepted properties: display, direction, wrap, align, justify, text_align,
columns (1–12), gap, padding, margin, margin_inline (auto), width/height and
min/max dimensions (bounded pixels or auto/100%/fit-content), background,
color, border_color, border_width, border_style, radius, shadow, opacity,
aspect_ratio, font_size, font_weight, font_family, overflow, transition_ms,
animation and animation_ms. No arbitrary CSS selectors, positioning scripts,
URLs or injected styles. Colors are six-digit hex or transparent. Font
families and shadows use explicit tokens. Widths are bounded and layouts may
wrap. Explicit opaque foreground/background pairs must meet 4.5:1 contrast;
inherited/transparent pairs still need design review.

## Semantic elements and accessibility (F09, F10)

* list -> item; table -> table_head/table_body -> table_row ->
  table_header/table_cell. Each item/cell contains normal view children.
* heading accepts optional level (1–6); buttons can have an accessible_label
  distinct from their visible text; optional Boolean expanded maps to aria-expanded for disclosure controls. Text remains literal, not HTML.
* anchor is native keyboard-accessible in-app navigation with a declared
  route and optional params. The Phase 2 link button stays compatible.
* image: MIME image/png, image/jpeg, image/webp or image/gif; base64 data and
  meaningful alt. Audio/video: approved mime, base64 data, label; browser
  native controls, no autoplay. Inline data is bounded to 160,000 characters;
  no remote assets, SVG, HTML, or arbitrary external URLs.
* dialog: key, label, action, optional payload, open BOOLEAN, children.
  One open dialog outside forms, native modal focus and Escape/Close invoke
  the Alpha action. Set open false in the action. Disabled/unrendered
  controls cannot dispatch.

Default controls have visible focus, label associations, status/alert output,
minimum tap height, keyboard operations and responsive wrapping. These are
bounded accessible primitives, not a guarantee of complete WCAG compliance
for arbitrary app designs.

## Motion (F13)

Style animation is none/fade/slide/pulse with animation_ms (0–3000);
transition_ms (0–2000) covers selected visual properties. Reduced-motion
browser preference suppresses motion.

A timer node has key, action, interval_ms (100–60000), optional repeat and
payload. At most eight active timer nodes; removed nodes cancel their timers.
One-shot timers fire once while their key remains, and can be restarted by
removing and recreating the node. These are browser scheduling events, not a
precise clock or background job runner. No host calls or network access.

## Acceptance

Typed style/contrast rejection, responsive grid layout, styled tic-tac-toe,
semantic image/list/table, route, dialog keyboard dismissal/focus return,
bounded timer, reduced motion, and regression tests for Core and Phase 2.
AI discovery: APP.DESIGN and RECIPE.STYLED_GAME / RECIPE.DESIGN_GALLERY.
Production-grade design-system completeness, large/remote assets, arbitrary
external URLs, server-side rendering, and advanced animation/graphics are
deliberate later scope.
