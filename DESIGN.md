# LofiAnywhere Design Direction

## Visual Identity
Midnight Cassette: a matte, low-glare tabletop audio deck built for PC gaming sessions. Dark surfaces reduce screen glare in dim rooms while keeping hardware readouts clear at a glance.

## Dials
- **ENERGY: 2 (Balanced):** Tactile hardware presence with clear borders, stepped controls, and one focused accent per theme.
- **RHYTHM: 2 (Consistent with purposeful variation):** Each of the 4 tabs adapts its layout to its job (visualizer + transport on Play, horizontal stem strips on Mixer, vertical 5-band faders on Tone, compact sectioned panels on Settings).
- **MOTION: 2 (Purposeful transitions):** Crisp 140ms enter / 115ms exit overlay transitions and smooth tab/control state shifts. Zero endless decorative pulses or floating loops. Honors `prefers-reduced-motion`.

## Typography
- **UI & Labels:** `Plus Jakarta Sans` (bundled locally via `@fontsource/plus-jakarta-sans` for offline use).
- **Telemetry & Readouts:** `IBM Plex Mono` (bundled locally via `@fontsource/ibm-plex-mono`) for BPM, key, chord voicings, vibe seeds, sample rate, and buffer size.

## Color Themes (All WCAG AA Verified >= 5.48:1)
1. **Phosphor Amber (Default):** bg `#111214`, surface `#1C1E23`, raised `#252830`, border `#353944`, text `#F0ECE4`, muted `#A6A39D`, accent `#E89D48`, on-accent `#111214`
2. **Tokyo Vermilion:** bg `#131012`, surface `#201A1D`, raised `#2A2226`, border `#3D3137`, text `#F0ECE4`, muted `#AEA4A8`, accent `#F2635F`, on-accent `#131012`
3. **CRT Emerald:** bg `#0E1311`, surface `#17211D`, raised `#202E28`, border `#30423A`, text `#F0ECE4`, muted `#A2ADA7`, accent `#34D399`, on-accent `#0E1311`
4. **Midnight Cobalt:** bg `#0F1218`, surface `#191E29`, raised `#222938`, border `#333D52`, text `#F0ECE4`, muted `#A3AAB8`, accent `#5B9BFF`, on-accent `#0F1218`
5. **Cassette Violet:** bg `#121017`, surface `#1D1926`, raised `#272233`, border `#3A334A`, text `#F0ECE4`, muted `#AAA4B5`, accent `#B482FF`, on-accent `#121017`

## Purpose Notes (R-31)
- **Icons:** Minimal geometric 1.75px stroke inline SVGs sized to control hierarchy. App/tray icon is a minimal amber cassette-spool silhouette on matte charcoal.
- **Border Radius:** `10px` outer chassis, `8px` cards/panels, `6px` buttons/selects, `999px` reserved strictly for hardware switch thumbs and status dots marking live audio state.
- **Shadow & Glow:** Single crisp elevation shadow on the floating 360x520 deck over games; no glow stacks on cards or badges.
