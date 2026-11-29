---
name: FlashPack
description: Precision desktop archive & benchmark workbench for ZIP/ZIP64 and chunked .fpk archives
colors:
  primary: "#3b82f6"
  primary-hover: "#2563eb"
  canvas: "#0b0d11"
  surface: "#12151c"
  surface-elevated: "#181c25"
  surface-inset: "#0e1016"
  border: "#232936"
  text-primary: "#f3f5f8"
  text-secondary: "#9aa5b5"
  text-muted: "#647084"
  success: "#10b981"
  warning: "#f59e0b"
  danger: "#ef4444"
typography:
  headline:
    fontFamily: "Figtree, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.02em"
  title:
    fontFamily: "Figtree, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Figtree, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Figtree, -apple-system, BlinkMacSystemFont, Segoe UI, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.3
  mono:
    fontFamily: "JetBrains Mono, ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.45
rounded:
  sm: "6px"
  md: "8px"
  lg: "12px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "#ffffff"
    rounded: "{rounded.md}"
    padding: "9px 16px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.primary-hover}"
  button-secondary:
    backgroundColor: "{colors.surface-elevated}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.md}"
    padding: "9px 14px"
    height: "36px"
  input-field:
    backgroundColor: "{colors.surface-inset}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    height: "36px"
---

# Design System: FlashPack

<!-- Direction Contract
THESIS: FlashPack is a precision desktop archival workbench, not a cluttered legacy dialog stack or neon-glowing dashboard. The center floor belongs solely to the active archive operation, while a fixed left perimeter rail anchors navigation and host telemetry.
OWN-WORLD: Calibrated obsidian-graphite surfaces (#0b0d11 canvas, #12151c panels, #232936 1px hairline borders), crisp Inter UI sans paired with tabular JetBrains Mono for sizes/hashes/throughput, and a single committed Electric Cobalt (#3b82f6) action accent alongside restrained Emerald/Amber/Rose status tokens.
STORY: Opening the app exposes Create Archive and Inspect & Extract immediately as interactive drag-or-pick workspaces, with real backend progress, safety controls, and reproducible local ZIP-vs-FPK benchmarks.
FIRST VIEWPORT: Fixed 220px left perimeter rail (brand mark, 4 workflow stations, live worker/hardware footer), 52px contextual top bar, and a central floor holding dual primary task zones above recent archive operations.
FORM: Grounded Precision Desktop Workbench (index 4) paired with Perimeter Rail Staging.
-->

## Overview

**Creative North Star: "The Precision Archival Workbench"**

FlashPack is built for developers and power users working in native desktop contexts alongside terminals, editors, and file managers. The interface disappears into the task: surfaces are flat and separated by crisp `1px` hairlines (`#232936`) and subtle tonal elevation (`#0b0d11` canvas, `#12151c` panel, `#181c25` elevated control) rather than heavy shadows or glass decoration. Every byte count, BLAKE3 digest, compression ratio, and throughput readout renders in tabular monospace (`JetBrains Mono`) so numbers never jitter during live operations.

- **Key Characteristics:** Tonal slate layering with `1px` structural borders; perimeter navigation rail; single Electric Cobalt (`#3b82f6`) primary accent; strict semantic status colors; zero fabricated progress or telemetry.

## Colors

Restrained dark-graphite workbench palette (with light-mode equivalent tokens supported via CSS custom properties) using one primary interactive accent and semantic verification colors.

### Primary
- **Electric Cobalt** (`#3b82f6`): Primary action buttons (`Create Archive`, `Extract Selected`, `Run Benchmark`), active rail selection indicator, focus rings, and live progress bar fill. Hover state shifts to `#2563eb`.

### Neutral
- **Obsidian Canvas** (`#0b0d11`): Main workspace floor and window background.
- **Graphite Panel** (`#12151c`): Left perimeter rail, cards, manifest table container, and top bar.
- **Elevated Control** (`#181c25`): Secondary buttons, segmented toggles, hovered table rows.
- **Inset Well** (`#0e1016`): Text inputs, dropzones, log/hash readouts.
- **Hairline Border** (`#232936`): `1px` structural dividers between rail, header, tables, and option groups.
- **Primary Ink** (`#f3f5f8`): Headings, file names, primary controls.
- **Secondary Ink** (`#9aa5b5`): Descriptions, column headers, metadata labels.
- **Muted Ink** (`#647084`): Tertiary timestamps and placeholder hints (checked for WCAG AA on dark surfaces where readable copy is required).

### Semantic
- **Integrity Emerald** (`#10b981`): Verified BLAKE3/CRC32 digests, completed operations, safe path check.
- **Caution Amber** (`#f59e0b`): Existing file conflicts, skipped entries, overwrite warnings.
- **Signal Rose** (`#ef4444`): Blocked path traversal attempts, checksum mismatches, cancellation/errors, destructive Replace warning.

### Named Rules
**The One-Accent Rule.** Electric Cobalt (`#3b82f6`) is reserved exclusively for primary commitments, active navigation, and live transfer progress. Semantic green/amber/red appear only on real verification or safety states.

## Typography

**Body & UI Font:** `Figtree`, falling back to system UI (`-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`).  
**Data & Measurement Font:** `JetBrains Mono` (tabular numerals `font-variant-numeric: tabular-nums`), falling back to `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`.

**Character:** Compact, crisp desktop hierarchy (`1.125–1.2` scale steps) tuned for dense file trees, byte counts, and form controls rather than oversized marketing display type.

### Hierarchy
- **Headline** (600, `1.25rem` / 20px, `-0.02em`): Active view titles (`Create Archive`, `Inspect & Extract`, `Benchmark Suite`).
- **Title** (600, `0.9375rem` / 15px, `-0.01em`): Panel headings and primary dropzone prompts.
- **Body** (400, `0.875rem` / 14px, `1.5`): Descriptions, labels, and status summaries (`65ch` max for prose).
- **Label** (500, `0.75rem` / 12px): Form labels, table column headers, badges.
- **Mono Data** (400/500, `0.8125rem` / 13px, `tabular-nums`): File sizes, compression ratios, MiB/s throughput, BLAKE3 hashes, elapsed timers.

## Layout

Desktop shell structured around a **fixed 220px left perimeter rail** (`100vh`), a **52px top status/action header**, and a **fluid scrollable main floor** (`max-width: 1200px` centered inside the workspace area, collapsing the rail to a top/compact bar below `768px`).

- **Spacing rhythm:** `4px` micro gaps, `8px` control gaps, `16px` panel padding, `24px` section separation.
- **Table & Tree density:** `36px–40px` row height with aligned tabular columns (Name, Size, Packed, Ratio, Integrity/Status).

## Elevation & Depth

Tonal layering and `1px` borders carry hierarchy instead of heavy drop shadows. Elevated overlays (modals/dialogs, only when strictly needed for path confirmation) use a `1px` `#2e3646` border and subtle dark ambient shadow (`0 12px 32px rgba(0, 0, 0, 0.45)`).

**The Flat-Bench Rule.** Cards and panels sit flush on the workspace floor with `1px` borders; depth changes only on interactive hover, drag-over target activation, or modal overlays.

## Shapes

Consistent medium-crisp radius scale across the desktop shell:
- `6px` (`--radius-sm`) for badges, checkboxes, compact icon buttons, and table chips.
- `8px` (`--radius-md`) for primary/secondary buttons, inputs, select boxes, and segmented controls.
- `12px` (`--radius-lg`) for workspace panels, dropzones, and progress banners.

## Components

### Buttons
- **Shape:** `8px` radius, `36px` standard height, single-line label, `1px` press feedback (`active:scale-[0.98]`).
- **Primary:** `#3b82f6` background, `#ffffff` text, `font-weight: 500`, `2px` `#60a5fa` focus ring offset `2px`.
- **Secondary:** `#181c25` background, `1px solid #2a3140`, `#f3f5f8` text.
- **Danger / Cancel:** `#ef4444` tint (`rgba(239,68,68,0.12)`) with `1px solid rgba(239,68,68,0.35)` and `#fca5a5` text.

### Inputs / Fields
- **Style:** `#0e1016` inset fill, `1px solid #232936`, `8px` radius, label always positioned above the control.
- **Focus:** `1px solid #3b82f6` border with `0 0 0 2px rgba(59, 130, 246, 0.25)` ring.

### Navigation
- Fixed left rail with 4 primary stations (`Workspace`, `Create`, `Inspect & Extract`, `Benchmarks`) plus active operation badge when an archive job is running in the background.

## Do's and Don'ts

### Do:
- **Do** show real backend progress (`files_completed`, `bytes_processed`, `current_path`, real elapsed time) and disable conflicting controls during active operations.
- **Do** use `tabular-nums` monospace for all byte sizes, compression ratios, hashes, and MiB/s readouts.
- **Do** keep overwrite and safety policies explicit and human-readable (`Abort on conflict`, `Skip existing`, `Auto-rename`, `Replace existing`).

### Don't:
- **Don't** invent fake progress percentages, fake customer logos, or unmeasured benchmark numbers.
- **Don't** nest cards inside cards; use `1px` section dividers or subtle inset wells (`#0e1016`) instead.
- **Don't** put archive parsing, compression, or path validation logic in React; call the Rust backend via typed commands.
