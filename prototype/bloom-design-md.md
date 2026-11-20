# BLOOM — Design System for TETHYS

## Concept

TETHYS is the archive terminal of the **Black Shores**, a secret research organization from Wuthering Waves. The user "consults the Tethys" to read dossiers about Resonators, weapons, Echoes, enemies, factions, regions, and lore.

**Visual direction:** Clinical, silent, luxurious archive of a remote island research organization. Dark, cold, precise, with **lore in warm editorial typography** (contrast between cold and warm, like a printed dossier projected on a terminal). The feeling is *Awwwards editorial*: generous whitespace, strong hierarchy, fine details. No template UI, no flashy glow. **Dark theme only** plus high-contrast accessibility mode.

**Tagline:** "Observar. Registrar. Lembrar." (Observe. Record. Remember.)

---

## Color Tokens

### Surfaces (elevation by luminosity, NOT by shadow)
- `--bg-abyss: #06080A` — deepest background, behind everything
- `--bg-deep: #0A0E12` — main app background
- `--bg-panel: #0F151A` — panel/card background
- `--bg-raised: #151D24` — raised elements, hover states
- `--bg-overlay: #1B252D` — overlays, dropdowns, modals

### Lines
- `--line: #1A242C` — subtle dividers
- `--line-strong: #26343F` — visible borders
- `--line-focus: #33454F` — focus rings (non-accent)

### Text
- `--text: #ECEFF1` — primary text, high contrast
- `--text-dim: #93A1AB` — secondary text, descriptions
- `--text-faint: #5B6872` — tertiary, disabled text
- `--ink-bone: #E6E1D6` — warm bone/parchment color for lore text, editorial passages, dossier narratives

### Accent Colors (only two, with semantic rules)
- `--accent-tethys: #6FE3DC` — action, focus, selection, links, live data. Derived: fill at 12% opacity, border at 32% opacity, glow `rgba(111,227,220,0.18)`
- `--accent-lament: #D1465A` — alert, danger, Fractsidus, Tacet Discord, spoiler warnings. Derived: same opacity pattern.
- **RULE: Never use both accents in the same component, except in comparison views.**

### Data Visualization Layer (ONLY for data display, never for UI chrome)
- `--el-glacio: #7FD0F2` — Glacio element
- `--el-fusion: #F0784A` — Fusion element
- `--el-electro: #B286F2` — Electro element
- `--el-aero: #5EE0B0` — Aero element
- `--el-spectro: #F2DC72` — Spectro element
- `--el-havoc: #D4467E` — Havoc element
- `--rarity-5: #E3C27A` — 5-star rarity gold
- `--rarity-4: #A58BE8` — 4-star rarity purple

All data colors must pass WCAG AA contrast against `--bg-panel`.

---

## Typography

Three-font system creating contrast between cold terminal UI and warm archival documents:

### Cormorant Garamond (or EB Garamond as fallback)
**Role:** Dossier titles and lore passages — the "printed document" layer.
- Hero: 72px / line-height 0.95 / weight 500
- H1: 48px / line-height 1.1 / weight 500
- H2: 32px / line-height 1.2 / weight 500
- Lore body: 19px / line-height 1.7 / weight 500 / color `--ink-bone`

### Manrope
**Role:** All UI text — navigation, labels, body copy, descriptions.
- Body: 15px / line-height 1.65 / weight 400
- H3: 22px / line-height 1.3 / weight 600 (semibold)
- Small: 13px / line-height 1.5 / weight 400

### JetBrains Mono
**Role:** Data values, codes, technical labels, registry codes.
- Data: 11px / uppercase / letter-spacing 0.14em / tabular numbers
- Code: 13px / normal case / weight 400

---

## Spacing & Layout

- **Base unit:** 4px. All spacing is multiples of 4.
- **Grid:** 12 columns, max-width 1440px, centered.
- **Side rail:** 72px collapsed / 248px expanded.
- **AI drawer:** 420px wide, slides from right edge.
- **Common spacing values:** 4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96, 128.

---

## Shape & Borders

- **Panels and cards:** border-radius 0px (sharp, clinical).
- **Inputs, chips, small interactive elements:** border-radius 2px.
- **Borders:** 1px solid, using `--line` or `--line-strong`.
- **Shadows:** ONLY on overlays (modals, dropdowns, command palette). Never on cards or panels. Elevation is communicated through luminosity differences, not shadows.

---

## Signature Motifs

These motifs are unique to Bloom and must appear consistently:

### 1. Bracket Corners
L-shaped marks at all 4 corners of each panel/card. 8px length at rest, growing to 14px on hover with tide easing. Color: `--line-strong`, brightening to `--accent-tethys` on hover/focus.

### 2. Sonar Rings
Thin concentric circles that pulse slowly. Used in: portrait area of dossiers, search input while active, loading/skeleton states. Color: `--accent-tethys` at 8-15% opacity. Animation: expanding outward, fading, 3-second cycle.

### 3. Registry Code
Every entity has a code like `ARQ-RES-0042`. Displayed in JetBrains Mono, large (48-72px), at 6% opacity behind the entity name in dossier headers. Creates a watermark/ghost effect.

### 4. Black Bloom
An original stylized flower SVG (NOT the official game emblem). 5-petal abstract form. Used as a subtle watermark at ~3% opacity in page backgrounds or section dividers.

### 5. Atmosphere
Radial color washes at the top of pages/sections using `--accent-tethys` at max 8% opacity. Subtle film grain overlay at 2-3% — the feeling of a CRT monitor or archival footage.

### 6. Custom Icons
24px grid, 1.5px stroke, straight/squared caps. Original glyphs for game elements (Glacio, Fusion, Electro, Aero, Spectro, Havoc) and weapon types (Broadblade, Sword, Pistols, Gauntlets, Rectifier). Do NOT copy game icons — create original geometric interpretations.

### 7. Data Bars
Thin horizontal bars (2px height) with ruler tick marks for stat visualization. Values displayed in JetBrains Mono at the right end. Fill color uses the relevant data color token.

---

## Motion

- **Easing:** Tide easing `cubic-bezier(0.22, 0.61, 0.36, 1)` for all transitions.
- **Durations:** 200ms (micro-interactions), 400ms (panel transitions), 600ms (page reveals).
- **Dossier entry:** Fade in + 8px upward displacement, staggered blocks at 40ms intervals.
- **Sonar pulse:** 3-second cycle, expanding + fading concentric rings.
- **Bracket corners:** Smooth grow from 8px to 14px on hover.
- **ALWAYS respect `prefers-reduced-motion: reduce`.** When active, all animations are instant or removed.

---

## Component List

All components must follow these principles:
- Use ONLY the color tokens above. No arbitrary colors.
- Show ALL states: default, hover, focus (visible ring), active/pressed, disabled, loading, error, empty.
- Bracket corner motif on all card-like containers.
- JetBrains Mono for all data/numeric values.
- Generous whitespace — this is an editorial archive, not a dense dashboard.

### Shell
- **Side Rail:** Collapsed (72px, icon-only with section codes ARQ-01, ARQ-02...) and expanded (248px, with section names). Active section highlighted with `--accent-tethys` left border.
- **Top Bar:** Minimal — breadcrumb, search trigger (Ctrl+K icon), sync status indicator, settings gear.
- **AI Drawer:** 420px panel sliding from right. Header "Consultar o Tethys", chat-style interface, citations with internal links.

### Cards
- **Dossier Card:** Sharp corners, bracket corner motifs, entity portrait/silhouette placeholder, name in Cormorant Garamond, element badge, rarity badge, registry code ghost watermark.

### Data Display
- **Data Table:** Clean rows, alternating subtle backgrounds (`--bg-panel` / `--bg-raised`), sortable column headers in JetBrains Mono uppercase, thin 1px row dividers.
- **Tabs:** Underline-style, `--accent-tethys` active indicator, Manrope semibold.
- **Chip/Tag:** 2px radius, `--bg-raised` background, `--line-strong` border, Manrope small.
- **Element Badge:** Small pill with element color background at 15% opacity, element icon, element name in that color.
- **Rarity Badge:** Star count with gold/purple color.
- **Data Bars:** 2px thin bars with ruler marks.

### Interactive
- **Button Primary:** `--accent-tethys` background, dark text, sharp corners (0px radius).
- **Button Secondary:** Transparent with `--line-strong` border, `--text` color.
- **Button Ghost:** No border, `--text-dim` color, hover reveals `--bg-raised`.
- **Button Icon:** 40x40px, same ghost style, icon centered.
- **Input:** `--bg-deep` background, `--line-strong` border, 2px radius, focus ring with `--accent-tethys`.
- **Select:** Same as input with dropdown indicator.
- **Switch:** Small toggle, `--accent-tethys` when active.
- **Slider:** Thin track, `--accent-tethys` fill and thumb.

### Feedback
- **Toast:** Slides from bottom-right, `--bg-overlay` background, left accent bar (tethys for info, lament for error).
- **Modal:** Centered, `--bg-panel` background, backdrop at 60% black, bracket corners.
- **Tooltip:** Small, `--bg-overlay`, Manrope small, 4px offset, appears on hover/focus.
- **Skeleton:** Pulsing shapes with sonar ring animation pattern.
- **Empty State:** Centered, Black Bloom watermark, Manrope text "Nenhum dado disponível", subdued.
- **Error State:** `--accent-lament` icon, error message in Manrope, "Tentar novamente" button.

### Navigation
- **Command Palette (Ctrl+K):** Centered overlay, search input at top, results grouped by section (Resonators, Armas, Echoes...), keyboard navigable, `--accent-tethys` highlight on selected result.
- **Spoiler Veil:** Blurred overlay over spoiler content, "Revelar conteúdo" button, uses `--accent-lament` accent.

### Specialized
- **Comparator:** 2-3 columns side by side, shared row labels, differential highlighting.
- **Relationship Graph:** Nodes and edges, entity nodes with portrait + name, edge labels for relationship type.
- **Timeline:** Vertical or horizontal, nodes at version points, connecting line.
- **Sync Progress Bar:** Full-width thin bar, `--accent-tethys` fill, percentage + source name in JetBrains Mono.
- **Source/Version Indicator:** Small badge showing data version and last-verified date in JetBrains Mono.

---

## Page Compositions

### Home Page
- Large centered search bar with sonar ring animation
- "Dados da versão X · verificados em DD/MM/AAAA · fonte" indicator below search
- Section shortcuts as a grid of minimal cards with section codes
- Recently viewed dossiers row
- Atmospheric radial wash at top, Black Bloom watermark

### Section List (e.g., Resonators)
- Filter bar at top (element, rarity, weapon type — only fields that exist in data)
- Sort dropdown
- Toggle between grid view (cards) and table view
- Cards with bracket corners, element badge, rarity badge
- Pagination or infinite scroll indicator

### Dossier Page
- Full-width header with:
  - Portrait area with sonar rings
  - Registry code as large ghost watermark (6% opacity)
  - Entity name in Cormorant Garamond H1
  - Element badge + rarity badge + weapon type
  - "Perguntar ao Tethys sobre isto" button
- Tabs: Visão geral, Habilidades, Materiais, Lore, Relações, Fontes
- Lore tab uses `--ink-bone` color and Cormorant Garamond for text passages
- Sources tab shows provenance per field

---

## Placeholder Content Rules

**CRITICAL:** All content in generated screens must use ONLY generic labeled placeholders:
- Entity names: "ENTIDADE EXEMPLO", "RESONATOR EXEMPLO"
- Numbers: "000", "00.0%", "0000"
- Descriptions: "Texto de exemplo para visualização do layout"
- Registry codes: "ARQ-RES-0000", "ARQ-WPN-0000"
- Dates: "DD/MM/AAAA"
- Versions: "X.X"

Structural vocabulary (element names: Glacio/Fusion/Electro/Aero/Spectro/Havoc, weapon types: Broadblade/Sword/Pistols/Gauntlets/Rectifier, rarity 3★/4★/5★, Echo costs 1/3/4) may appear as component labels.

**Never invent character names, stats, lore text, or any game-specific data.**
