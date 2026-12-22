# ETS2 Atölye Mod Updater — Design System & Craft Spec

> **Mode:** Operate & Read — Instrument / Dispatch Utility Console  
> **Methodology:** Impeccable Frontend Craft (zero decorative fluff, structural restraint, tabular precision, WCAG AA+ contrast)  
> **Dependencies:** Zero external fonts or CDNs; offline-ready system + monospace typography.

---

## 1. Aesthetic Direction & Principles

This interface is a **local dispatch instrument** for checking Euro Truck Simulator 2 Steam Workshop mod compatibility against the live game version and a local mod repository. Every pixel serves scannability and decision speed:

1. **Flat Structural Hierarchy:** Use deep neutral charcoal surfaces separated by crisp `1px` hairlines—never ambient glows, gradient accent bars, or drop-shadowed floating cards.
2. **Semantic Color Restraint:** Reserve chromatic color strictly for compatibility status (**Amber** = Outdated / Action Needed, **Emerald** = Up-to-date, **Red** = Error). Keep all chrome, buttons, and metadata in neutral steel/charcoal so status signals pop immediately on scan.
3. **One Control Per Job:** Eliminate duplicate filter controls, nested boxes-inside-boxes, and placeholder roadmap badges.
4. **Tabular Precision:** All versions (`1.53 → 1.54`), Workshop IDs, counts, and timestamps use `font-variant-numeric: tabular-nums` and monospace alignment.

---

## 2. Design Tokens (`ui/styles.css`)

Replace the `:root` block in `ui/styles.css` with these exact tokens. Every text token is verified at **≥ 4.5:1 (WCAG AA)** on `--bg-surface` (`#131518`) and `--bg-canvas` (`#0c0d0f`).

```css
:root {
  /* Neutral Instrument Surfaces */
  --bg-canvas: #0c0d0f;
  --bg-surface: #131518;
  --bg-elevated: #1a1d22;
  --bg-hover: #21252c;
  --bg-input: #0e1013;

  /* 1px Structural Hairlines */
  --border-subtle: #23272f;
  --border-strong: #343a46;
  --focus-ring: #f59e0b;

  /* Typography Hierarchy (WCAG AA+ on #131518) */
  --text-primary: #eef0f3;     /* ~15.4:1 */
  --text-secondary: #a8b0bd;   /* ~8.0:1  */
  --text-muted: #828b99;       /* ~5.1:1 — AA compliant at 11-12px */

  /* Semantic Status Signals (strictly for state/status) */
  --status-outdated: #fbbf24;
  --status-outdated-dot: #f59e0b;
  --status-outdated-bg: rgba(245, 158, 11, 0.10);
  --status-outdated-border: rgba(245, 158, 11, 0.30);

  --status-ok: #34d399;
  --status-ok-dot: #10b981;
  --status-ok-bg: rgba(16, 185, 129, 0.10);
  --status-ok-border: rgba(16, 185, 129, 0.28);

  --status-unknown: #9aa3b2;
  --status-unknown-bg: rgba(154, 163, 178, 0.09);
  --status-unknown-border: rgba(154, 163, 178, 0.24);

  --status-danger: #fca5a5;
  --status-danger-dot: #ef4444;
  --status-danger-bg: rgba(239, 68, 68, 0.10);
  --status-danger-border: rgba(239, 68, 68, 0.32);

  /* Primary Action (High-Contrast Amber Signal) */
  --accent-action: #f59e0b;
  --accent-action-hover: #fbbf24;
  --accent-action-ink: #0c0d0f;

  /* Typography Families */
  --font-sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  --font-mono: ui-monospace, SFMono-Regular, "Cascadia Code", Consolas, "Liberation Mono", Menlo, monospace;

  /* Type Scale */
  --text-xs: 11px;
  --text-sm: 12px;
  --text-base: 13.5px;
  --text-md: 15px;
  --text-lg: 17px;
  --text-metric: 22px;

  /* Geometry & Motion */
  --radius-sm: 4px;
  --radius-md: 6px;
  --shadow-drawer: -12px 0 36px rgba(0, 0, 0, 0.55);
  --transition-fast: 120ms ease-out;
  --transition-med: 200ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
```

---

## 3. Typography & Tabular Rules

| Role | Font | Size / Weight | Line-Height | Tracking / Features |
| :--- | :--- | :--- | :--- | :--- |
| App Title (`h1`) | `--font-sans` | `15px` / `600` | `1.2` | `-0.015em` |
| Summary Metric Value | `--font-mono` | `22px` / `700` | `1.1` | `tabular-nums` |
| Summary Metric Label | `--font-sans` | `11px` / `600` | `1.2` | `0.05em`, uppercase |
| Table Header (`th`) | `--font-sans` | `11px` / `600` | `1.2` | `0.06em`, uppercase, `--text-muted` |
| Table Cell / Mod Title | `--font-sans` | `13.5px` / `500` | `1.35` | `--text-primary` |
| Version Flow (`1.53 → 1.54`) | `--font-mono` | `12.5px` / `600` | `1.2` | `tabular-nums` |
| Workshop ID / Repo Path | `--font-mono` | `12px` / `400` | `1.3` | `tabular-nums` |
| Timestamps & Counts | `--font-mono` | `12px` / `400` | `1.3` | `tabular-nums` |
| Drawer Title (`h2`) | `--font-sans` | `17px` / `600` | `1.3` | `-0.01em` |
| Drawer Section Heading | `--font-sans` | `11px` / `600` | `1.2` | `0.06em`, uppercase, `--text-muted` |

**Mandatory `tabular-nums` targets:** `.version-pill-main`, `.version-pill-sub`, `.summary-value`, `.result-counter`, `.id-pill`, `.version-flow`, `.date-main`, `.drawer-kv-value`, `#lastSyncInfo`.

---

## 4. Layout Architecture

Keep `.app-shell` max-width `1380px`, `padding: 0 20px 24px`, with tight vertical rhythm (`gap: 12px`) so the data table starts well above the fold.

### 4.1 Compact Top Bar & Control Strip (`<header class="top-header">`)
- **No outer rounded card, no gradient top stripe, no floating emblem box.**
- **Row 1 (Identity & Telemetry — ~48px tall):** Full-width bottom `1px solid var(--border-subtle)`.
  - Left: Minimal `18px` inline truck SVG (no box) + `<h1>ETS2 Atölye Mod Updater</h1>` (remove `.stage-tag` and `.brand-subtitle`).
  - Right: Compact inline ETS2 game version readout (`#gameVersionPill`): status dot (`7px`) + `ETS2 1.54` (`--font-mono`, `700`) + muted separator `·` + raw build/source (`1.54.1.0s · API`). Subtle `1px` border, `border-radius: var(--radius-sm)`, no pill glow.
- **Row 2 (Inline Control Strip — ~48px tall):** Single compact horizontal row with bottom `1px solid var(--border-subtle)`, `padding: 10px 0`.
  - Use concise inline/compact labels or compact top labels (`11px`, uppercase, `--text-muted`, no decorative SVG icons inside labels).
  - Fields: `Steam Kullanıcı` (`200px`–`240px`), `Yerel Repo Yolu (opsiyonel)` (`1fr`, with inline `Varsayılan` and `×` buttons), and `Kontrol Et` primary button (`height: 34px`, with subtle `<kbd>R</kbd>` hint).

### 4.2 Hairline-Separated Summary Strip (Replaces `.kpi-grid` + `.filter-chips`)
- **Replaces both the 4 boxed `.kpi-card` elements AND the redundant `.filter-chips` row.**
- Single horizontal 4-column bar (`display: grid; grid-template-columns: repeat(4, 1fr)`), bounded by `border-bottom: 1px solid var(--border-subtle)` with `1px solid var(--border-subtle)` vertical dividers between segments (no outer card gaps, no rounded boxes, no icon tiles, no verbose subtitles).
- Each segment is a `<button type="button" class="summary-segment" data-filter="..." aria-pressed="...">` (`padding: 10px 16px`):
  - Top line: Uppercase `11px` label (`TOPLAM MOD`, `GÜNCEL`, `GÜNCELLEME GEREKLİ`, `BİLİNMİYOR`) + optional tiny `6px` semantic dot for status segments.
  - Bottom line: `22px` tabular monospace count (`#kpiTotal`, `#kpiUpToDate`, `#kpiOutdated`, `#kpiUnknown`) + short inline secondary tag only on Total (e.g. `penu01`).
  - Active filter indicator: Crisp `2px solid` bottom bar (`--text-primary` for All, `--status-ok-dot` for Up-to-date, `--status-outdated-dot` for Outdated, `--status-unknown` for Unknown) + subtle `background: var(--bg-surface)`. No `translateY` bounce.

### 4.3 Streamlined Toolbar (`<section class="toolbar">`)
- Single compact horizontal row (`gap: 10px`):
  - Left: Search input (`max-width: 340px`, `height: 34px`) with leading search icon, inline `<kbd>/</kbd>` hint (hidden while focused or non-empty), and `×` clear button.
  - Right: Tabular result counter (`12 / 18 mod`), segmented View Toggle (`Tablo` / `Kart`, `height: 32px`), and `JSON İndir` secondary button (`height: 34px`).

### 4.4 Primary View: Sticky-Header Data Table
- Container: `border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-surface); overflow: auto; max-height: calc(100vh - 260px);` (falls back gracefully on short/mobile viewports).
- **Sticky Header:** `.mod-table thead th` has `position: sticky; top: 0; z-index: 2; background: var(--bg-elevated); border-bottom: 1px solid var(--border-strong); padding: 9px 12px;`.
- **Row Density:** `tbody td { padding: 10px 12px; }`. Hover background `var(--bg-hover)`.
- **Keyboard-Accessible Rows:** Every `<tr data-mod-id="...">` has `tabindex="0"` and opens the detail drawer on `Enter` or `Space`.
- **De-cluttered Cell Styling:**
  - **Workshop ID (`.id-pill`):** Quiet borderless/hairline monospace button (`--text-secondary`, hover `--text-primary` + subtle background), copy icon fades in on hover/focus.
  - **Version Flow (`.version-flow`):** Flat inline monospace readout (`1.53 → 1.54`) with NO outer pill box. Color only `.vf-supported` (`--status-outdated` when outdated, `--status-ok` when up-to-date, `--text-muted` when unknown); arrow in `--text-muted`, target in `--text-primary`.
  - **Local Repo (`.local-badge`):** Quiet neutral monospace text (`--text-secondary`) with `13px` folder icon when matched (NO sky-blue pill box); `—` in `--text-muted` when unmatched.
  - **Status Badge (`.status-badge`):** The **single** colored pill per row (`padding: 3px 9px`, `11.5px`, `6px` dot + label).
  - **Row Actions:** Subtle ghost/hairline buttons (`height: 28px`, `Detay`, `Atölye ↗`) that sharpen on row hover/focus.

### 4.5 Secondary View: Compact Flat Cards
- Remove the nested `.card-details-grid` inset box.
- Use a flat `1px` top hairline separating the title/status header from a clean 2-column inline metadata row (`Yerel Repo`, `Son Güncelleme`) and footer actions.
- Keep the `2px` left status edge (`--status-outdated-dot`, `--status-ok-dot`, `--status-unknown`), remove `transform: translateY(-2px)` on hover (use border/background shift only), and add `tabindex="0"` for keyboard access.

### 4.6 Uncluttered Slide-Over Detail Drawer
- Width `min(520px, 100vw)`, background `var(--bg-surface)`, left hairline `1px solid var(--border-strong)`, subtle backdrop `rgba(0, 0, 0, 0.65)` (no heavy blur).
- **Header:** Remove `MOD TELEMETRİ DETAYI` amber eyebrow fluff; lead directly with the mod title (`h2`), status badge, copyable Workshop ID, and inline version flow. Close button includes `Esc` tooltip.
- **Body (Flatten Nested Boxes):**
  - Comparison result: Clean left-accented callout (`border-left: 2px solid ...`, `background: var(--bg-elevated)`, no outer 4-sided colored box).
  - Workshop & Local Repo details: Flat 2-column **hairline-separated definition grid** (`<dl class="drawer-dl">`) with `border-bottom: 1px solid var(--border-subtle)` rows—**NO individual `.drawer-kv-card` boxes**.
  - Description: Plain scrollable prose block (`border-top: 1px solid var(--border-subtle)`, `padding-top: 10px`, no nested box).
- **Footer:** Remove `.roadmap-badge` completely. Show only real actions: a quiet `ID Kopyala` button on the left and `Steam Atölye ↗` primary link on the right.

---

## 5. Interaction, Keyboard & Accessibility Rules

1. **Keyboard Shortcuts (ignored when focus is in `INPUT` / `TEXTAREA` / `SELECT` or with Ctrl/Meta/Alt):**
   - `/` — Focus and select `#searchInput`.
   - `r` (lowercase/uppercase) — Trigger `fetchReport()` refresh.
   - `Escape` — Close the detail drawer (or clear `#searchInput` if focused and non-empty).
   - `Enter` / `Space` on focused table row or mod card — Open detail drawer.
2. **Visible Focus Rings:** Global `:focus-visible` rule across all interactive elements (`button`, `a`, `input`, `[tabindex="0"]`):
   ```css
   :focus-visible {
     outline: 2px solid var(--focus-ring);
     outline-offset: 2px;
   }
   ```
   Remove `outline: none` from inputs unless paired with an equally visible `:focus-visible` ring.
3. **Drawer Focus Management:** Move focus to `#drawerCloseBtn` on open; store `document.activeElement` before opening and restore focus to it on `closeDrawer()`.
4. **Reduced Motion:** Add a global `@media (prefers-reduced-motion: reduce)` block disabling `animation` (`pulseDot`, `spin`, `shimmer`, `toastIn`) and `transition` durations (`0.01ms`).
5. **No Hover Jumps:** Never use `transform: translateY(-1px)` or `translateY(-2px)` on buttons, summary segments, or cards.

---

## 6. Anti-Patterns to Remove (Checklist)

- [ ] Remove `body` radial amber glow and linear top gradient.
- [ ] Remove `.top-header::before` 2px rainbow gradient stripe and outer header card rounding.
- [ ] Remove `.brand-emblem` 44×44 glowing icon box, `.brand-subtitle`, and `.stage-tag` (`Aşama 1 • Takip`).
- [ ] Remove `.kpi-grid` boxed cards, `.kpi-icon` floating icon tiles, and verbose `.kpi-sub` sentences.
- [ ] Remove duplicate `.filter-chips` from `.toolbar` (summary strip is the single filter control).
- [ ] Remove sky-blue `--info` pills from `.local-badge.is-matched` (keep neutral monospace).
- [ ] Remove bordered pill wrapper from `.version-flow` (flat inline monospace with tabular-nums).
- [ ] Remove `.card-details-grid` nested inset box inside `.mod-card`.
- [ ] Remove `.drawer-kv-card` nested boxes, `.drawer-eyebrow`, and `.roadmap-badge` (`2. Aşama...`) from the detail drawer.
- [ ] Remove `box-shadow` glow and `translateY` hover lifts on `.btn-primary`, `.kpi-card`, and `.mod-card`.
- [ ] Remove `.empty-state-icon` 48×48 floating icon box (use a clean, minimal typographic empty state).
