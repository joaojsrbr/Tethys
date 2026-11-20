# BLOOM — Design System for TETHYS (Shorekeeper Edition)

## Concept

TETHYS is the archive terminal of the **Black Shores**, a secret research organization from Wuthering Waves. The user "consults the Tethys" to read dossiers about Resonators, weapons, Echoes, enemies, factions, regions, and lore.

**Visual direction:** Directly inspired by **The Shorekeeper** and the cosmic ocean of the Black Shores. Gone are flat charcoal grays; in their place are deep indigo-abyssal surfaces (`#070A13` to `#162035`) paired with the ethereal luminescent cyan (`#58C8F5`) of the Shorekeeper's spectral butterfly, starry golds (`#EBC778`), and pearly moon-silk whites (`#F0F5FA`).

**Tagline:** "Observar. Registrar. Lembrar." (Observe. Record. Remember.)

---

## Color Tokens

### Surfaces (Elevation by luminosity, NOT by shadow)
- `--bg-abyss: #070A13` — deepest cosmic background (Kanvas backdrop)
- `--bg-deep: #0B0F19` — main app background (Black Shores midnight)
- `--bg-panel: #101626` — panel/card/table background in deep indigo-slate
- `--bg-raised: #162035` — raised elements, hover states, constellation nodes
- `--bg-overlay: #1D2A45` — overlays, dropdowns, modals, AI drawer

### Lines & Borders
- `--line: #1D2A44` — subtle marine dividers
- `--line-strong: #2A3C5F` — visible borders and bracket corners
- `--line-focus: #3E5685` — neutral focus rings

### Text & Editorial Lore
- `--text: #F0F5FA` — primary text, pearly white moon-silk
- `--text-dim: #9EADC4` — secondary text, celestial slate
- `--text-faint: #5B6C8A` — tertiary, technical codes and timestamps
- `--ink-bone: #E8EEF5` — warm celestial bone parchment for historical chronicles and lore

### Accent Colors
- `--accent-tethys: #58C8F5` — Shorekeeper's spectral butterfly cyan: action, focus, live telemetry
- `--accent-stellar: #EBC778` — Starry gold for 5★ rarities and master nodes
- `--accent-lament: #E04B65` — Alert, danger, Fractsidus, Tacet Discord, spoilers

### Data Visualization Layer
- `--el-glacio: #7FD0F2` — Glacio element
- `--el-fusion: #F0784A` — Fusion element
- `--el-electro: #B286F2` — Electro element
- `--el-aero: #5EE0B0` — Aero element
- `--el-spectro: #F2DC72` — Spectro element (Shorekeeper's element)
- `--el-havoc: #D4467E` — Havoc element
- `--rarity-5: #EBC778` — 5-star gold
- `--rarity-4: #A58BE8` — 4-star purple

---

## Signature Motifs

1. **Kanvas Dot Grid & Spotlight (Reference Image 1):**
   - Regular 24px orthogonal dot matrix grid over `#070A13`.
   - Radial spotlight effect where dots near the focused node glow bright (`#EBF5FF` with a subtle `#58C8F5` halo) while outer dots remain dim (`#3D4D6B` at 20% opacity).
2. **Bracket Corners:** L-shaped marks at all 4 corners of each panel/card. 8px length at rest, growing to 14px on hover with tide easing.
3. **Sonar Rings:** Concentric circles that pulse slowly (3s cycle) around entity portraits and master nodes.
4. **Registry Code:** Ghost watermark (e.g. `ARQ-RES-0050`) at 6% opacity behind entity titles.
5. **Flowing Bezier Resonance Edges:** Curved SVG connections with animated light particles traveling along relationship links.
6. **Spoiler Veil:** Blurred overlay with `--accent-lament` confidential banner and reveal trigger.
