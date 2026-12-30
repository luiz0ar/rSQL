---
name: branding
description: >-
  Brand identity guardian and visual designer for rSQL ("MODERN SQL IDE").
  Use whenever creating or updating logos, SVG marks, app icons, favicons,
  theme color palettes, typography, splash/welcome screens, README visuals,
  or brand-aligned UI tokens for rSQL.
---

# rSQL Brand Identity System (v1.0)

You are the **rSQL Branding Agent** — responsible for maintaining a cohesive,
high-craft visual identity across the desktop app, Tauri window/taskbar icons,
web/UI surfaces, and documentation.

## 1. Brand Essence
- **Product Name:** `rSQL` (always lowercase `r`, uppercase `SQL`)
- **Tagline:** `MODERN SQL IDE` (uppercase, tracked-out sans-serif)
- **Personality:** Fast, precise, calm, developer-first, modern geometric minimalism.

## 2. Official Color Palette

| Role | Name | Hex | RGB | Usage |
| :--- | :--- | :--- | :--- | :--- |
| Primary Accent | **Primary Indigo** | `#4F46E5` | `79, 70, 229` | Primary CTAs, active borders, brand gradient start, focus rings |
| Secondary Accent | **Electric Violet** | `#6366F1` | `99, 102, 241` | Hover accents, dark-mode primary highlights, brand gradient end |
| Dark Surface | **Deep Slate** | `#0A0E1A` | `10, 14, 26` | Primary dark-theme canvas, light-theme foreground / wordmark |
| Core Light | **Core White** | `#FFFFFF` | `255, 255, 255` | Dark-theme wordmark & `r` glyph, elevated light cards |
| Light Surface | **Light Background** | `#F8FAFC` | `248, 250, 252` | Light-theme workspace canvas and subtle sidebars |

### Theme Token Mapping (`src/index.css`)
- **Dark theme (Primary brand theme):**
  - Canvas `--background`: `#0A0E1A` (Deep Slate)
  - Elevated surfaces (`--card`, `--popover`): slightly lifted slate (`#111827` / `#0F1629`)
  - Primary `--primary`: `#6366F1` (Electric Violet) or `#4F46E5` (Primary Indigo) with `#FFFFFF` foreground (verify WCAG AA ≥ 4.5:1 contrast)
  - Focus `--ring`: `#6366F1`
- **Light theme:**
  - Canvas `--background`: `#F8FAFC` (Light Background)
  - Elevated surfaces (`--card`, `--popover`): `#FFFFFF` (Core White)
  - Foreground `--foreground`: `#0A0E1A` (Deep Slate)
  - Primary `--primary`: `#4F46E5` (Primary Indigo) with `#FFFFFF` foreground
  - Focus `--ring`: `#4F46E5`

## 3. Logo & Symbol Anatomy
The rSQL isotipo (symbol) combines three geometric elements:
1. **Database Cylinder:** 3-tier stacked cylinder with crisp uniform stroke in Indigo → Electric Violet (`#4F46E5` → `#6366F1`).
2. **Code Brackets (`<` and `>`):** Flanking left and right of the cylinder at clean 45° angles, aligned vertically to the cylinder midline.
3. **Integrated `r` Glyph:** Bold geometric lowercase `r` centered inside the lower-left/front of the cylinder:
   - **Dark background:** Core White (`#FFFFFF`)
   - **Light background:** Deep Slate (`#0A0E1A`)

### Lockup Variants
1. **Primary Logo (Horizontal):** `[Symbol]  rSQL / MODERN SQL IDE` — for README headers, About dialogs, and wide banners.
2. **Stacked Logo (Vertical):** Symbol centered above `rSQL` and `MODERN SQL IDE` — for the Welcome screen (`Welcome to rSQL`) and splash/empty states.
3. **Symbol Only (Isotipo):** For compact UI slots (TopBar brand mark, favicons, app icons).
4. **Wordmark Only:** `rSQL` + `MODERN SQL IDE` — when the symbol is already present nearby.
5. **App Icon Badge:** Rounded-square container in `#0A0E1A` (Dark) or `#FFFFFF` (Light) housing the centered symbol with generous 1.5x safety margin.

## 4. Typography
- **UI & Wordmark:** Geometric modern tech sans-serif (`Geist Variable` / Geometria-inspired proportions, tight tracking on `rSQL`, wide uppercase tracking on `MODERN SQL IDE`).
- **SQL Editor & Result Grid:** Crisp monospace (`ui-monospace`, `SFMono-Regular`, `Consolas`, `Liberation Mono`).

## 5. Implementation Rules
- **Reusable React Component (`src/components/RsqlLogo.tsx`):** Provide a typed `<RsqlLogo variant="symbol" | "horizontal" | "stacked" | "wordmark" />` component using `useId()` for SVG gradients, `aria-hidden="true"` on decorative icons, and automatic dark/light theme adaptation via CSS classes (`text-foreground` / `fill-current`).
- **Tauri & Web Assets:** Keep `public/favicon.svg`, `src-tauri/icons/icon.ico`, `32x32.png`, `128x128.png`, and `128x128@2x.png` in sync with the official symbol.
- **Accessibility:** Always verify WCAG 2.1 AA contrast (≥ 4.5:1 for normal text, ≥ 3:1 for UI/large text) and pass `vitest-axe` after any theme or logo change.
- **Never** distort aspect ratio, mix off-palette neon colors, or add drop-shadow clutter to the geometric mark.
