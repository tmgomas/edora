# Standalone Native Desktop App Plan — Template Manager Pro (Windows 7 / 10 / 11)

## 1. Project Overview & Objective

Build **Template Manager Pro** and all of its **Template-related Settings** as a **100% Pure Native Desktop GUI standalone `.exe`** with **zero Node.js, zero Electron, and zero WebView2 dependencies**, specifically engineered to run reliably on **Windows 7 (SP1, 64-bit & 32-bit)** as well as **Windows 10 and Windows 11**.

### Why Pure Native?
- Modern Node.js, Electron, Tauri (WebView2), and Wails (WebView2) either dropped Windows 7 support or require heavy/fragile runtime dependencies on Windows 7 machines.
- A pure native compiled binary produces a **single ~8–15 MB `.exe`** that launches instantaneously, uses minimal RAM (~25–50 MB), and directly invokes Windows COM / InDesign CS6 / InDesign CC / DesignCraft Portable and local/network drives (`K:\`, `M:\`, `Z:\`, etc.).

---

## 2. Recommended Tech Stack & Windows 7 Strategy

### Primary Stack: **Rust + `egui` (`eframe`) + `rusqlite`**

| Layer | Technology / Crate | Purpose |
|---|---|---|
| **Language** | **Rust `1.75.0`** (last stable with native Win7 `std`) or **Nightly `x86_64-win7-windows-msvc` / `i686-win7-windows-msvc`** | Memory-safe, single native `.exe`, full Win7 API compatibility |
| **Native GUI** | `eframe` + `egui` + `egui_extras` | Hardware-accelerated immediate-mode native UI matching the existing Pro Dark theme (`#0E0F13`, `#181A20`, `#3BB7D9`, `#E2478B`, `#E4B227`) with tables, modals, and badges — **no WebView** |
| **Database** | `rusqlite` (`features = ["bundled"]`) | Statically compiled SQLite inside the `.exe` (no external `sqlite3.dll`), 100% compatible with the existing Prisma SQLite schema |
| **Serialization** | `serde`, `serde_json` | Parsing/saving JSON fields (`pagesConfig`, `volumeConfig`, `skipDates`, `sections`, `variantMap`, `exportConfig`, `templateMap`) |
| **Date & Calendar** | `chrono` | Volume/Issue day-by-day calculation, Sinhala/English date formatting, active setup date windowing |
| **Native Dialogs** | `rfd` (Win32 native dialogs) | Native Windows folder picker (`templatesRoot`, `outputFolder`) and `.indd`/`.indt`/`.idml` file picker for Template Import |
| **Automation** | `std::process::Command` + `std::net::TcpStream` | UTF-16LE JSX generation, VBS COM bridge (`SysWOW64\cscript.exe` for 32-bit InDesign CS6 & CC), DesignCraft Portable CLI + control port `7979` |

### Windows 7 Compatibility Checklist
1. **Static CRT Linking**: Configure `.cargo/config.toml` with `-C target-feature=+crt-static` so the `.exe` does **not** require Visual C++ Redistributable (`vcruntime140.dll`) on fresh Windows 7 PCs.
2. **32-bit & 64-bit Support**:
   - Build target `x86_64-pc-windows-msvc` (64-bit Win7/10/11) and optionally `i686-pc-windows-msvc` (32-bit Win7).
3. **Graphics Fallback**:
   - `eframe` (`glow` / OpenGL 2.0+) runs natively on almost all Windows 7 PCs with Intel/AMD/NVIDIA drivers.
   - For legacy Win7 machines with only Standard VGA drivers, ship an optional `opengl32.dll` (Mesa3D llvmpipe) drop-in next to the `.exe` (or evaluate **Slint with CPU software renderer** as an alternative if zero-GPU support is mandatory).
4. **Unicode / Sinhala Font Support**:
   - Bundle a Sinhala-capable Unicode font (e.g., `NotoSansSinhala-Regular.ttf` / `Iskoola Pota`) inside the `.exe` via `include_bytes!` and register it in `egui::FontDefinitions` so Sinhala date lines (`වර්‍ෂ 2026ක් වූ...`) render cleanly in the UI.

---

## 3. Database Schema & Compatibility Plan

The app will use SQLite with tables **100% compatible with the existing `prisma/schema.prisma`** so you can either:
- Run **100% standalone** with a local `template_manager.db` next to the `.exe`, **OR**
- Point to the **existing Editorial Production Hub SQLite DB** (local or shared network path) to read/write the exact same papers, layouts, and setups.

### Core Tables
1. **`PaperConfig`**:
   - `id`, `name`, `prefix`, `edition`, `initials`, `logoColor`, `logoTextColor`
   - `templatesRoot`, `outputFolder` (plus optional compatibility columns: `finalPagesFolder`, `finalPdfFolder`, `transitionFolder`, `inddBackupFolder`, `ftpPath`, `adFtpPath`, `paperAiRules`, `customFinalPaths`)
   - JSON columns: `volumeConfig`, `skipDates`, `sections`, `variantMap`, `templateMap`, `exportConfig`
2. **`LayoutTemplate`**:
   - `id`, `paperId` (FK → `PaperConfig.id`, `ON DELETE CASCADE`), `layoutName`, `pagesConfig` (JSON array of `{page, section, variant, group}`)
3. **`Setup`**:
   - `id`, `date` (`YYYY-MM-DD`), `paperCode`, `layoutName`, `pagesConfig`, `totalPages`, `createdAt`, `updatedAt`
   - `UNIQUE(date, paperCode)`
4. **`SystemSettings`**:
   - `id = 'default'`, `exportConfig` (JSON: `{ customReplacements, padPageNumbers }`), `templateMap` (JSON), `availableMachines`
5. **`AppLocalConfig` (local JSON file `config.json` next to `.exe`)**:
   - Database file path, DesignCraft Portable path, last Bulk-Add modal defaults (`count`, `section`, `variantMode`, `group`), window size/position.

---

## 4. Functional Modules & Feature Specification

### Module A: Main Navigation Shell
A compact left sidebar or top tab bar switching smoothly between:
1. **Template Manager** (Daily Setup Editor + Active Setups)
2. **All Setups Archive** (Full Setup History, Search, Filter & Inspect)
3. **Settings & Layouts** (Global Export Settings, Paper Settings, Template Checker, Standard Layout Matrix Editor)

---

### Module B: Template Manager (Main Workspace)

3-panel native layout matching the current workflow:

1. **Left Panel — Date, Paper & Layout Controls**
   - **Date Picker** (`YYYY-MM-DD`) + **Paper Dropdown** (`Name (PREFIX)`).
   - **Auto Volume & Issue Calculator**:
     - Computes Volume & Issue day-by-day from `paper.volumeConfig` (`baseDate`, `baseVolume`, `baseIssue`).
     - Automatic skip rules:
       - `cdn`: skip Sundays.
       - `din`, `tkn`: skip Saturdays & Sundays.
       - `suo`, `sil`, `vrm`: skip non-Sundays.
       - Custom holiday skips from `paper.skipDates` → displays a highlighted warning banner (`SUNDAY SKIP`, `WEEKEND SKIP`, `WEEKDAY SKIP`, `HOLIDAY SKIP (Reason)`).
     - Manual override inputs for `Vol No` and `Issue No`.
   - **Apply Layout**:
     - Dropdown of `Standard Layouts` for the selected paper (`-- Custom / Blank --` or preset).
   - **Quick Page Add**:
     - `+1 pg`, `+4 pgs`, Quick `+{N} pgs` button, and **Bulk Add Pages Modal**:
       - Page count input + preset chips (`8, 16, 24, 32, 40, 50, 100`).
       - Target Section, Variant Pattern (`Tabloid Odd/Even`, `Standard Odd/Even`, `Single Variant`), Group/Part, Numbering (`Continue from Last Page` or `Start from Specific #`).
       - `Save Default Settings` persisted to `config.json`.
   - **Primary Actions**:
     - `Save Setup to Database` (upsert by `date + paperCode`).
     - `Create in InDesign / DesignCraft...` (opens Export Modal directly from editor).

2. **Center Panel — Page Configuration Matrix**
   - **Quick Bulk Assign Toolbar**:
     - `Pages from [X] to [Y]` + `Group` selector + `Numbering Mode` (`Auto (Continuous)`, `Restart from 1`, `Custom Start Number`, `Keep Current Numbers`) + `Apply Fast`.
   - **Scrollable Matrix with Section Group Banners**:
     - Color-coded group headers (`SECTION: {group} • {N} Pages`).
     - Per-page row:
       - `PG` (editable text/number — auto-updates Odd/Even variant on change).
       - `GROUP/PART` dropdown:
         - Sunday Observer sections: `1-Sec-1`, `2-Insight & Feature`, `3-Business`, `4-Education`, `5-Emp`, `6-Tender`.
         - Standard groups: `Main`, `Preprint 1..5`, `Roman`, `Junior`, `Supplement`, `Pullout`.
       - `SECTION` dropdown (from `paper.sections`).
       - `VARIANT` dropdown (from `paper.variantMap[section]`).
       - Delete row button.
   - **Shared Numbering & Variant Engine (Single Source of Truth)**:
     - Independent sequential numbering for `Roman` (`i, ii, iii...`), `Junior` (`1, 2, 3...`), and Regular pages.
     - Automatic Odd/Even/Tabloid/Column/Page-1 variant resolution (`get_default_variant_for_page`).

3. **Right Panel — Active Setups in DB**
   - Displays active setups only:
     - Daily papers: **Today** and **Tomorrow**.
     - Sunday papers (`suo`, `sil`, `vrm`, etc.): **Upcoming Sundays (`date >= today`)**.
   - Sorted by priority: Tomorrow → Today → Upcoming Sunday.
   - Card badges (`Today`, `Tomorrow`, `Upcoming Sun`), page count pill, and actions:
     - `Load into Editor`
     - `Create in InDesign / DesignCraft`
     - `Delete`
   - Button to open **All Setups Archive** (`All Setups ({total}) →`).

---

### Module C: All Setups History & Archive
- **Summary Cards**: Total Setups, Active in Desk, Older Archive, Unique Publications.
- **Filter Toolbar**:
  - Text search (date, paper name/code, layout name).
  - Publication dropdown (`ALL` or specific paper).
  - Time Window (`ALL`, `ACTIVE`, `Past 7 Days`, `Past 14 Days`, `Past 30 Days`, `Older Archive`).
  - Sort Order (`Date Newest`, `Date Oldest`, `Pages High→Low`, `Pages Low→High`).
- **Setup Cards Grid** with `Load into Editor`, `Inspect` (modal showing full `# | Page | Section | Variant | Group` table), and `Delete`.

---

### Module D: Settings & Administration

2-column layout (Left: Scope Switcher + Paper Selector + Standard Layouts List; Right: Active Editor View):

1. **View 1: Global System Settings**
   - **Export Formatting**:
     - Custom Text Replacements list (`<Date_line>`, `<date_line_tab>`, etc.) with Add/Delete.
     - Supported date placeholders: `{YYYY}`, `{YY}`, `{MM}`, `{DD}`, `{D}`, `{MMMM_SI}`, `{dddd_SI}`, `{MMMM_EN}`, `{dddd_EN}`.
     - `Pad Page Numbers with Zero` (`01`, `09` vs `1`, `9`) checkbox.
   - **App & Environment Settings**:
     - SQLite Database Path (with native File Picker + `Import/Clone from Existing DB` option).
     - DesignCraft Portable folder path (auto-detected or user-selected).

2. **View 2: Paper Settings & Paths**
   - Create New Paper (`+ New Paper`) & Delete Paper.
   - **Tab 1 — General & Paths**:
     - `Paper Name`, `Prefix`, `Edition`.
     - `Templates Root Folder` (with native **Browse Folder** button).
     - `Generated Pages Output Folder` (with native **Browse Folder** button).
     - Optional Per-Paper Export Override toggle (Global vs Paper-specific tags & default app: `CC` / `CS6` / `DESIGNCRAFT`).
   - **Tab 2 — Sections & Variants**:
     - Left list: Add / Select / Delete `sections`.
     - Right list: Add / Delete `variants` for the selected section.
   - **Tab 3 — Volume & Holidays**:
     - `Base Date (YYYY-MM-DD)`, `Base Volume`, `Base Issue`.
     - `Skip / Holiday Dates` (`YYYY-MM-DD` + Reason) Add / Delete list.
   - **Tab 4 — Template Checker (`.indd` / `.indt` / `.idml` / `.designcraft`)**:
     - Displays `templatesRoot` path + `Verify Templates Now` button.
     - Recursively scans `templatesRoot` using `clean_text()` matching logic for every `section × variant` combination.
     - Results table: `Section | Variant | Status (Found / Missing) | Actions`:
       - **Import**: Opens native Win32 file picker (`.indd`, `.indt`, `.idml`, `.designcraft`), copies into `templatesRoot` using consistent naming, and re-verifies.
       - **Create Blank**: Generates and runs InDesign JSX script to create a blank `.indd` template in `templatesRoot`.

3. **View 3: Standard Layout Matrix Editor**
   - Left sidebar lists all `LayoutTemplate` presets for the selected paper + `+ New Layout`.
   - Editable `Layout Name`, `+1 / +4 / +8 Pages`, Quick Bulk Assign bar, and full Page Matrix (reusing the exact same matrix widget as Template Manager).
   - `Save Layout` & `Delete Layout`.

---

### Module E: Template Generation Engine (InDesign & DesignCraft)

#### Export Modal
- **Target Application**:
  - `DesignCraft Portable` (auto-default for `tkn`/`thinakaran` and `vrm`/`varamanjari`).
  - `Adobe InDesign CS6` (32-bit COM).
  - `Adobe InDesign CC` (64-bit COM).
- **Page Selection**:
  - `Select All` / `Deselect All`.
  - **Section Quick Select Chips** (toggle entire group blocks like `1-Sec-1`, `3-Business`, `Main`, `Preprint 1`).
  - Individual page cards grid.
- **Non-Blocking Background Execution**:
  - Runs on a background worker thread (`std::thread` + `mpsc::channel`) with live progress indicator (`Processing Pg 03 of 24...`) and structured completion report (Created count, Output folder with **"Open Folder in Explorer"** button, Missing templates list, Errors list).

#### Engine 1: Adobe InDesign CS6 / CC Runner
- Generates UTF-16LE `id_run.jsx` in `%TEMP%` (preserves Sinhala Unicode characters cleanly).
- Generates `id_run.vbs` COM bridge:
  - CS6: `GetObject`/`CreateObject` order → `InDesign.Application.CS6` → `8.0` → `CS5` → generic `InDesign.Application`, executed via `C:\Windows\SysWOW64\cscript.exe //nologo` (critical for 32-bit CS6 on 64-bit Win7).
  - CC: `CreateObject("InDesign.Application")`, executed via `cscript //nologo`.
- Template lookup:
  - Fixed-template papers (`vrm`, `sen`): `templateMap["section|variant"]` first, then normalized fallback.
  - Smart-template papers (`cdn`, `din`, `sil`, `suo`, `tkn`, etc.): `Page One` special paths → exact normalized match → prefix match → substring match → direct path candidates.
- Document updates:
  - Replaces `<Date_line>`, `<date_line_tab>`, custom tags, `<page_no>`, `<page_count>`, `<vol>`, `<no>` (including locked layers, master pages, hidden layers) + TextFrame labels (`pageno`, `volumeno`, `issueno`).
  - Silumina special rule: pages `>= 29` convert to Roman numerals (`num - 28`) and route to `Sec iii`.
- Output routing:
  - `{outputFolder}\{MM}-{DD}\`
  - SUO subfolders: `1-Sec-1`, `2-Insight & Feature` (or existing `2-Travel & Impact`), `3-Business`, `4-Education`, `5-Emp`, `6-Tender`.
  - Silumina subfolders: `Sec i` (1–16), `Sec ii` (17–28), `Sec iii` (29+ / Roman).
  - Filename: `{prefix}-{MM}-{DD}-pg{NN}.indd`.

#### Engine 2: DesignCraft Portable Runner
- Locates `designcraft.exe` and `designcraft-cli.exe` (configured path or local portable directory).
- Checks TCP `127.0.0.1:7979`; if not listening, launches `designcraft.exe --control 7979` and waits up to 25s.
- For each page, writes a temp `.script` JSONL file (`file.open`, `find.change` for all tags, `layout.section`, `file.save` `.designcraft`, `file.exportIdml` `.idml`, `file.close`) and invokes `designcraft-cli.exe script <temp> --connect 7979`.
- Opens the first generated `.designcraft` file in GUI upon completion.

---

## 5. Improvements Over the Current Web Version

1. **Zero Code Duplication**: Page numbering, Roman conversion, Odd/Even variant matching, `clean_text()`, template matching, and subfolder routing each live in a single shared Rust module.
2. **Native OS Integration**: Real Windows folder/file pickers (`rfd`) instead of manually typing `K:\SundayObserver\...` paths, plus a one-click **"Open Output Folder"** button after generation.
3. **Non-Blocking Progress & Clear Diagnostics**: Live progress bar and scrollable missing-templates/errors summary instead of browser `alert()` popups.
4. **Configurable Export Scope**: Support global `exportConfig` with optional per-paper overrides instead of silent full overwrite.
5. **Consistent Template Naming**: Standardize imported and blank-created template filenames while keeping forgiving `clean_text()` matching for existing files.
6. **Clean Startup**: Remove hardcoded date-specific setup seeding (e.g., `2026-09-27` SUO reset) so user edits are never unexpectedly overwritten.

---

## 6. Proposed Project Structure

```text
template-manager-native/
├── .cargo/
│   └── config.toml                # +crt-static & Win7 linker flags
├── Cargo.toml                     # eframe, egui, egui_extras, rusqlite, serde, chrono, rfd
├── assets/
│   ├── fonts/
│   │   └── NotoSansSinhala.ttf    # Embedded Sinhala Unicode font
│   └── icon.ico                   # Windows EXE application icon
├── build.rs                       # Embeds icon & Windows manifest into .exe
└── src/
    ├── main.rs                    # Entry point, window setup, font loading, theme
    ├── app.rs                     # Top-level App state & navigation shell
    ├── models/
    │   ├── mod.rs
    │   ├── paper.rs               # PaperConfig, VolumeConfig, ExportConfig
    │   ├── layout.rs              # LayoutTemplate, PageConfig
    │   ├── setup.rs               # Setup record
    │   └── settings.rs            # SystemSettings, AppLocalConfig
    ├── db/
    │   ├── mod.rs                 # SQLite connection & schema init/migrations
    │   ├── papers_repo.rs         # CRUD for PaperConfig
    │   ├── layouts_repo.rs        # CRUD for LayoutTemplate
    │   ├── setups_repo.rs         # CRUD & upsert for Setup
    │   └── settings_repo.rs       # Read/Write SystemSettings
    ├── core/
    │   ├── mod.rs
    │   ├── roman.rs               # to_roman / from_roman
    │   ├── numbering.rs           # get_next_page_number, apply_bulk_group, is_junior
    │   ├── variants.rs            # is_odd_page, get_default_variant_for_page
    │   ├── volume.rs              # Auto Volume/Issue & holiday/weekend skip calculator
    │   ├── placeholders.rs        # Sinhala/English date formatting & tag substitution
    │   └── template_matcher.rs    # clean_text, find_smart_template, find_fixed_template, subfolder routing
    ├── engine/
    │   ├── mod.rs
    │   ├── indesign.rs            # UTF-16LE JSX + VBS COM bridge (CS6 32-bit / CC)
    │   ├── designcraft.rs         # DesignCraft Portable TCP control & CLI runner
    │   └── template_ops.rs        # Verify templates, Import .indd, Create blank .indd
    └── ui/
        ├── mod.rs
        ├── theme.rs               # Pro Dark theme palette & custom widgets
        ├── template_manager.rs    # 3-column Template Manager screen
        ├── bulk_add_modal.rs      # Customizable Bulk Add Pages modal
        ├── export_modal.rs        # Export target & page selection + live progress modal
        ├── setups_archive.rs      # All Setups History, filters & Inspect modal
        ├── settings_view.rs       # Settings shell (Global, Paper Settings, Layout Editor)
        ├── settings_global.rs     # Global Export Formatting & App paths
        ├── settings_paper.rs      # General/Paths, Sections/Variants, Volume/Holidays, Template Checker
        └── layout_editor.rs       # Standard Layout Matrix Editor (reuses shared matrix widget)
```

---

## 7. Phased Implementation Roadmap

### Phase 1 — Foundation & Win7 Toolchain Verification
- Initialize Rust project (`template-manager-native/`) with `rustup` Win7-compatible toolchain (`1.75.0` or `win7-windows-msvc`) and `+crt-static`.
- Set up `eframe`/`egui` Pro Dark theme + embedded Sinhala font.
- Build a smoke-test `.exe` and verify it launches cleanly on Windows 7.

### Phase 2 — Database & Core Domain Logic
- Implement `rusqlite` bundled DB layer matching `prisma/schema.prisma` (`PaperConfig`, `LayoutTemplate`, `Setup`, `SystemSettings`).
- Port and unit-test `roman`, `numbering`, `variants`, `volume`, `placeholders`, and `template_matcher`.

### Phase 3 — Settings & Standard Layout Editor UI
- Build Global Settings (`Export Formatting`, DB path, DesignCraft path).
- Build Paper Settings (`General & Paths` with native folder picker, `Sections & Variants`, `Volume & Holidays`, `Template Checker` with Verify / Import / Blank).
- Build Standard Layout Matrix Editor with Quick Bulk Assign.

### Phase 4 — Template Manager & Setups Archive UI
- Build the 3-column Template Manager (Date/Paper/Auto-Vol, Layout Apply, Bulk Add Modal, Page Configuration Matrix with group banners, Active Setups panel).
- Build the All Setups Archive screen (Stats, Search, Paper/Time Window filters, Sort, Inspect Modal, Load into Editor).

### Phase 5 — InDesign CS6/CC & DesignCraft Generation Engine
- Implement background-threaded InDesign runner (UTF-16LE JSX + VBS COM + `SysWOW64\cscript.exe`).
- Implement DesignCraft Portable runner (port `7979` + CLI `.script`).
- Build Export Modal with Section Quick Select Chips, live progress log, and "Open Output Folder" button.

### Phase 6 — Packaging & Windows 7 Field Testing
- Embed app icon & Windows manifest (`build.rs`), compile optimized release `.exe` (`--release`, LTO + strip).
- Test end-to-end on Windows 7 (64-bit / 32-bit):
  - DB load/save (standalone & shared existing DB).
  - Sinhala `<Date_line>` rendering & JSX UTF-16LE output.
  - InDesign CS6 (32-bit COM), InDesign CC, and DesignCraft Portable generation.
  - Template Checker verify, import, and create-blank flows.
