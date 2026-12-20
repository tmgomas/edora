# Native Liberty Get Page Importer Plan (Replacing AutoHotkey in Rust `.exe`)

## 1. Objective

Replace `AutoHotkey_2.0.27/Liberty Flow.ahk` and `liberty_bridge.json` with a **100% Native Rust Win32 Automation Module** built directly into the standalone **Template Manager Pro `.exe`** (compatible with **Windows 7 SP1, Windows 10, and Windows 11**).

### Goals
- **Zero AutoHotkey Dependency**: No `AutoHotkey.exe`, no `.ahk` scripts, no temporary bridge files.
- **Full Parity with `Liberty Flow.ahk`**: Supports all publications, Liberty HTTP page discovery (`192.168.11.45:81/82/83`), Daily News False Cover (`111` & `112`), Silumina section folders (`Sec i/ii/iii`), VRMMain + Senthuram chained import, `F4` global hotkey, and `ESC` instant emergency abort.
- **1-Click Full Pipeline**: Optionally chain **Template Generation (InDesign)** → **Liberty Get Page Import** automatically from the Desktop UI or Mobile Remote Control App.
- **Database-Driven Configuration**: Move hardcoded `PaperConfigs` out of script code into editable Paper Settings in SQLite.

---

## 2. Publication & Liberty Mapping (Ported from `Liberty Flow.ahk`)

| ID | Paper | Liberty Edition | Page Prefix | Base Path | File Prefix | Selection Format | Special Rules | Liberty Server |
|---|---|---|---|---|---|---|---|---|
| `1` | **Daily News** | `DNMain` | `CDN-Page-` | `K:\Dailynews\Pages\` | `cdn-` | `NumberAndPrefix` | `bwPagesFrom: 17`, False Cover `111/112` auto-detect | `192.168.11.45:83` (`DailyNews` / `DNM`) |
| `2` | **Dinamina** | `DMMain` | `DIN-Page-` | `K:\Dinamina\Pages\` | `din-` | `NumberAndPrefix` | — | `192.168.11.45:81` (`DinaMina` / `DMM`) |
| `3` | **Silumina** | `SILMain` | `SIL-Page-` | `K:\Silumina\6-Pages\` | `sil-` | `NumberAndPrefix` | `Sec i` (1–16), `Sec ii` (17–28), `Sec iii` (29+) | `192.168.11.45:81` (`SiluMina` / `SMM`) |
| `4` | **Thinakaran** | `TKNMain` | `DTKN-Page-` | `K:\Thinakaran\Pages\` | `tkn-` | `NumberAndPrefix` | — | `192.168.11.45:82` (`Thinakaran` / `CTY`) |
| `5` | **VRMMain (Vaaramanjary)** | `VRMMain` | `TVRM-Page-` | `K:\Vaaramanjary\Pages\` | `vrm-` | `PrefixOnly` | Chains Senthuram (1–16) after VRMMain | `192.168.11.45:82` (`Varamanjari` / `CWY`) |
| `6` | **Senthuram** | `Senthooram` | `~sen-page-` | `K:\Vaaramanjary\Pages\Senthooram Template\` | `van-` | `PrefixOnly` | Fixed template filenames (`van-Cover.indd`, `van-odd.indd`, `van-even.indd`, `van-Double Spred.indd`, `van-Back Cover.indd`), allows `~` prefix | `192.168.11.45:82` (`Varamanjari` / `SEN`) |

> **Storage**: Stored as a `libertyConfig` JSON field per paper in `PaperConfig` (with the defaults above pre-seeded), so new papers or path/port changes can be edited in Settings without recompiling `.exe`.

---

## 3. AHK → Native Rust Win32 API Mapping

All Windows automation uses the **`windows-sys`** crate (pure Win32 APIs present since Windows XP/7 — guaranteed identical behavior on **Windows 7 SP1, 10, and 11**):

| AutoHotkey Feature | Native Rust (`windows-sys`) Implementation |
|---|---|
| `WinHttp.WinHttpRequest.5.1` (`GetLibertyPages`) | `ureq` / `reqwest` HTTP GET to `http://192.168.11.45:{port}/pageStatus.php?editioncode={code}&pubdate={dd/MM/yyyy}&publication={pub}` (2s timeout) + HTML table `<tr>`/`<td>` parser |
| `WinExist("ahk_exe InDesign.exe")` & `WinActivate` | `EnumWindows` + `GetWindowThreadProcessId` + `QueryFullProcessImageNameW` (`InDesign.exe`) → `ShowWindow(SW_RESTORE)` + `SetForegroundWindow` (with `AttachThreadInput` fallback for focus reliability) |
| `WinWaitActive(title, timeout)` | Polling loop (50ms interval) checking `GetForegroundWindow()` + `GetWindowTextW()` against `"Liberty: Get Page"`, `"Getpage confirmation"`, `"Liberty: Pagination -Information"` |
| Open `Liberty6.0 → Get Page` menu | Primary: `SendInput` (`Alt`, `9× Right`, `Down`, `g`) — configurable menu offset per workstation. Optional enhancement: test triggering Liberty's InDesign `menuAction` directly via JSX/COM |
| `ControlGetItems` & `ControlChooseIndex` (Page ComboBox) | `EnumChildWindows` on `"Liberty: Get Page"` to find ComboBox / `GetFocus()` via `GetGUIThreadInfo` → `SendMessageW` (`CB_GETCOUNT`, `CB_GETLBTEXT`, `CB_SETCURSEL`) + `WM_COMMAND` (`CBN_SELCHANGE`) so Delphi registers the selection; fallback to `Ctrl+A`, `Delete`, `SendInput` Unicode text |
| `ControlClick("TLMDFileOpenEdit1")` + Paste path | `EnumChildWindows` matching class name `"TLMDFileOpenEdit"` → `SetFocus` / click + Win32 Clipboard backup/restore (`OpenClipboard`, `SetClipboardData(CF_UNICODETEXT)`) + `Ctrl+V` (or direct `WM_SETTEXT` if supported by Delphi control) |
| `F4` Global Hotkey | Dedicated lightweight Win32 message thread with `RegisterHotKey(HWND_NULL, id, 0, VK_F4)` → brings up the Liberty Importer modal/tab inside the native app |
| `ESC` Emergency Kill | `AtomicBool` cancel flag + `GetAsyncKeyState(VK_ESCAPE)` checked before every step in the import loop — cleanly aborts immediately without restarting the app |

---

## 4. Step-by-Step Native Import Flow (Per Page)

1. **Pre-Flight Check**:
   - Verify `InDesign.exe` is running and obtain its `HWND`.
   - Fetch live page list from Liberty HTTP (`192.168.11.45:{port}/pageStatus.php`).
   - If paper is **Daily News** (`cdn`): auto-detect False Cover via `K:\Dailynews\Pages\{MM}-{DD}\cdn-{MM}-{DD}-pg111.indd` OR presence of page `111` in Liberty response.
   - Build ordered `pages_to_import` list (prepending `111, 112` if False Cover is active and `start_page == 1`).
   - Pre-check which `.indd` files actually exist on disk and warn/show status before starting.
2. **Per-Page Loop** (runs on a background worker thread, streaming live progress to UI & Mobile Relay):
   - Check `cancel_flag` or `VK_ESCAPE` → abort cleanly if triggered.
   - Activate `InDesign.exe` window.
   - Trigger `Liberty → Get Page` menu; wait up to 5s for `"Liberty: Get Page"`.
   - Fill **Date** (`dd/MM/yyyy`) → `Tab`.
   - Fill **Edition** (`editionStr`) → `Tab`.
   - Select **Page** in ComboBox:
     - Regex match `^(?:\d+:\s*)?{escapedPrefix}{page}(?:-BW)?$` (skipping `~` entries unless `pagePrefix` starts with `~`).
     - Select via `CB_SETCURSEL` + verify text via `WM_GETTEXT`; fallback to `SendInput` Unicode string (`GetPageSelectionString`).
   - Focus **`TLMDFileOpenEdit1`**, paste computed `.indd` path (preserving user's original clipboard).
   - Submit **OK** (`Tab` → `Space`).
   - Wait up to 5s for `"Getpage confirmation"` → `Tab` → `Enter` (if timeout, record page in `failed_pages`, press `Esc`, continue to next page).
   - Wait up to 15s for `"Liberty: Pagination -Information"` containing `"Page is successfully imported."` → press `Space`.
   - Sleep configurable cooldown (default `1000ms`, tunable in Settings).
3. **Completion Summary**:
   - Report `Imported: X / Total`, list of `Failed Pages` with a **"Retry Failed Pages Only"** button.
   - If triggered from **VRMMain** with chain enabled, automatically run **Senthuram (Pages 1–16)** right after.

---

## 5. Desktop UI & Settings Integration

### A. Liberty Importer Panel / Modal (Accessible via Sidebar Tab or `F4` Hotkey)
- **Publication Selector** (synced from `PaperConfig` with Liberty settings).
- **Publication Date** (defaults to Tomorrow, `dd/MM/yyyy` display).
- **Page Range** (`Start Page` – `End Page`) + **False Cover (`111 & 112`)** auto-detected checkbox (for Daily News).
- **Live Liberty Status Preview**: Optional "Fetch Liberty List" button showing which pages exist on `192.168.11.45` and whether local `.indd` files exist on `K:\`.
- **Live Progress Console**: Real-time row-by-row log (`Pg 01 ✅ Imported`, `Pg 02 ⏳ Importing...`, `ESC to Abort`).
- **One-Click Retry Failed**: Re-runs only pages that timed out or failed.

### B. 1-Click Chained Pipeline in Template Manager
Inside the Template Manager **Export Modal**, add a checkbox:
- `[x] Auto-run Liberty Get Page after InDesign finishes`
- Automatically passes the exact `date`, `paper`, `page range`, and `False Cover` flag directly into the native Liberty runner once JSX generation completes.

### C. Settings → Paper Settings → Liberty Tab
Editable per paper:
- `Liberty Enabled` toggle
- `Edition String` (e.g., `DNMain`), `Page Prefix` (e.g., `CDN-Page-`), `Selection Format` (`NumberAndPrefix` / `PrefixOnly`)
- `Liberty Server IP & Port` (`192.168.11.45` : `81`/`82`/`83`), `Publication`, `Edition Code`
- `BW Pages From` (e.g., `17` for Daily News)
- `Use Section Folders` (Silumina) / `Senthuram Template Mode` / `Menu Right-Arrow Count` (default `9`, editable if InDesign plugin menu position shifts on a PC)

### D. Mobile Remote Control Integration
Extends [MOBILE_REMOTE_CONTROL_PLAN.md](file:///d:/tharindu/editorial-production-hub/MOBILE_REMOTE_CONTROL_PLAN.md) with two new `remote_jobs.command_type` values:
- `LIBERTY_IMPORT` — Run Liberty Get Page for `{ paperCode, date, startPage, endPage, falseCover }`.
- `CREATE_AND_LIBERTY_IMPORT` — Full end-to-end pipeline: generate InDesign templates, wait for completion, then import all created pages into Liberty and stream live progress (`Importing Pg 08 / 24...`) back to the mobile app.

---

## 6. Rust Module Structure

```text
template-manager-native/src/
└── liberty/
    ├── mod.rs                # Public runner API & state/progress events
    ├── config.rs             # LibertyPaperConfig struct & default seeds
    ├── http_client.rs        # Fetch & parse 192.168.11.45:{port}/pageStatus.php
    ├── win32_auto.rs         # FindWindow, SetForegroundWindow, SendInput, ComboBox CB_*, Clipboard, ESC check
    ├── hotkey.rs             # Background Win32 RegisterHotKey (F4) listener
    └── runner.rs             # Core DoLibertyImport loop, False Cover & Senthuram path logic, Retry Failed
```

---

## 7. Implementation Roadmap

1. **Step 1 — Win32 Automation Primitives (`win32_auto.rs`)**: Implement & test `InDesign.exe` focus, `SendInput`, Delphi ComboBox `CB_GETLBTEXT`/`CB_SETCURSEL`, `TLMDFileOpenEdit1` paste, and `VK_ESCAPE` abort on Windows 7 & Windows 10/11.
2. **Step 2 — Liberty HTTP & Path Resolver (`http_client.rs`, `runner.rs`)**: Port `GetLibertyPages`, `DetectDailyNewsFalseCover`, Silumina `Sec i/ii/iii`, Senthuram fixed templates, and `VRMMain + Senthuram` chaining.
3. **Step 3 — Native UI & `F4` Hotkey**: Add Liberty Importer tab/modal, live progress log, "Retry Failed" button, and Settings → Liberty config tab.
4. **Step 4 — Template Manager & Mobile Chaining**: Wire `[x] Auto-run Liberty Get Page` into Export Modal and add `LIBERTY_IMPORT` / `CREATE_AND_LIBERTY_IMPORT` handlers to the Mobile Remote Agent.
