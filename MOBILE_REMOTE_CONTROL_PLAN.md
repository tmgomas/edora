# Mobile Remote Control Plan — Custom Mobile App (Android & iOS) + Cloud Relay + Native PC `.exe`

## 1. Objective & System Overview

Enable editorial and production staff to **trigger Template Manager generation on any office PC from anywhere (4G/5G or Wi-Fi)** using a **Custom Mobile App (Android & iOS)** connected via a **Cloud Relay / Broker** to the **Pure Native Rust Desktop `.exe`**.

### Key Requirements
- **Works from Anywhere**: Works over Mobile Data (4G/5G) and Wi-Fi without office router port forwarding, static IP, or VPN.
- **Cross-Windows Compatibility**: The exact same single Native `.exe` runs seamlessly on **Windows 7 (SP1)**, **Windows 10**, and **Windows 11**.
- **Always Ready**: Runs quietly in the Windows System Tray (optional auto-start with Windows) so commands execute even when the desktop window is closed.
- **Real-Time Feedback**: Live progress and completion/missing-template reports stream back to the mobile phone.

---

## 2. High-Level Architecture

```text
┌────────────────────────────────────┐
│  Custom Mobile App (Flutter)       │
│  Android & iOS (4G / 5G / Wi-Fi)   │
└──────────────────┬─────────────────┘
                   │ HTTPS / WSS (TLS)
                   ▼
┌────────────────────────────────────┐
│  Cloud Relay / Broker              │
│  (Supabase Realtime + Postgres)    │
│  • devices (online/heartbeat)      │
│  • device_catalog_snapshot         │
│  • remote_jobs (command queue)     │
└──────────────────┬─────────────────┘
                   │ Outbound WSS / HTTPS (rustls)
                   ▼
┌────────────────────────────────────┐
│  Native PC .exe (Rust)             │
│  Windows 7 SP1 / Win 10 / Win 11   │
│  • System Tray Remote Agent        │
│  • Local SQLite DB                 │
│  • InDesign CS6/CC & DesignCraft   │
└────────────────────────────────────┘
```

### Why One `.exe` Works on Windows 7, 10, AND 11
- Windows maintains strong forward compatibility: a binary compiled with **Rust `1.75.0`** (or `win7-windows-msvc` target) + **static CRT (`+crt-static`)** runs natively on **Windows 7 SP1**, **Windows 10**, and **Windows 11** without needing any separate builds or Visual C++ runtimes.
- **TLS Compatibility (`rustls`)**: Instead of relying on Windows 7's outdated OS `Schannel` TLS stack, the `.exe` uses **`rustls`** (pure Rust TLS 1.2/1.3). This guarantees secure HTTPS/WSS connections to the Cloud Relay on Windows 7, 10, and 11 identically.
- **No External Tunnel Tools Needed**: Tools like Cloudflare Tunnel or Tailscale have dropped Windows 7 support; keeping the outbound `rustls` WebSocket client directly inside the Rust `.exe` avoids all OS-level tunnel issues.

---

## 3. Cloud Relay / Broker Selection

### Primary Recommendation: **Supabase (Postgres + Realtime WebSockets + Auth)**
| Feature | Why It Fits |
|---|---|
| **Realtime Push (WSS)** | Instant command delivery (< 1 second) to PC `.exe` and instant progress updates back to Flutter mobile app |
| **Structured Queue** | Persistent `remote_jobs` table — no lost commands if connection blinks |
| **Multi-PC Support** | Easily manage `PC-1 (Win 7)`, `PC-2 (Win 10)`, `PC-3 (Win 11)` from one mobile dashboard |
| **Security (RLS)** | Row Level Security + JWT/Device tokens ensure only authorized team members can trigger office PCs |
| **Cost** | Generous free tier easily covers thousands of daily editorial jobs |

*(Alternative backends if ever needed: **Firebase Firestore** or a **Self-Hosted Rust/MQTT Relay** on a small VPS — the PC agent will wrap relay communication behind a clean `RelayClient` trait so the backend can be swapped without rewriting core logic.)*

---

## 4. Cloud Relay Data Schema

### 1. `devices` (Registered Office Workstations)
| Column | Type | Description |
|---|---|---|
| `id` | `uuid` (PK) | Unique workstation ID |
| `machine_name` | `text` | Friendly name (e.g., `PC-1`, `Prepress-Win7`, `Desk-Win11`) |
| `os_info` | `text` | Auto-reported (`Windows 7 SP1 x64`, `Windows 11 x64`, etc.) |
| `app_version` | `text` | Installed `.exe` version |
| `status` | `text` | `ONLINE`, `BUSY`, `OFFLINE` |
| `last_heartbeat_at` | `timestamptz` | Updated every 30 seconds by PC `.exe` |
| `device_token_hash` | `text` | Secret token hash used by the PC `.exe` to authenticate |

### 2. `device_catalog_snapshot` (Synced Metadata for Mobile UI)
Because the master papers/layouts live in the PC's SQLite DB, the PC `.exe` pushes a lightweight JSON snapshot whenever papers, layouts, or active setups change:
| Column | Type | Description |
|---|---|---|
| `device_id` | `uuid` (PK, FK) | Linked workstation |
| `papers_json` | `jsonb` | List of papers (`id`, `name`, `prefix`, `volumeConfig`, `skipDates`, `layouts[]`) |
| `active_setups_json` | `jsonb` | Today, Tomorrow & Upcoming Sunday setups |
| `updated_at` | `timestamptz` | Last sync timestamp |

### 3. `remote_jobs` (Command Queue & Live Progress)
| Column | Type | Description |
|---|---|---|
| `id` | `uuid` (PK) | Unique job ID |
| `target_device_id` | `uuid` (FK) | Which PC should execute the job |
| `requested_by` | `text` | User name / mobile device label |
| `command_type` | `text` | `GENERATE_LAYOUT`, `GENERATE_SETUP`, `VERIFY_TEMPLATES`, `PING` |
| `payload` | `jsonb` | `{ paperCode, date, layoutName, pagesConfig?, volumeNo?, issueNo?, targetApp: "AUTO" \| "CC" \| "CS6" \| "DESIGNCRAFT" }` |
| `status` | `text` | `PENDING`, `CLAIMED`, `RUNNING`, `COMPLETED`, `FAILED`, `EXPIRED` |
| `progress_pct` | `int` | `0` – `100` |
| `progress_msg` | `text` | Live status (e.g., `Generating Pg 08 of 24...`) |
| `result_json` | `jsonb` | `{ created, outputDir, missing: [], errors: [], durationMs }` |
| `expires_at` | `timestamptz` | Optional expiry (e.g., 15 mins) so stale jobs don't run unexpectedly hours later |
| `created_at` / `updated_at` | `timestamptz` | Timestamps |

---

## 5. PC Native `.exe` — Remote Agent Module

Added directly inside the Rust Native `.exe` (see [NATIVE_TEMPLATE_MANAGER_PLAN.md](file:///d:/tharindu/editorial-production-hub/NATIVE_TEMPLATE_MANAGER_PLAN.md)):

1. **System Tray Mode (`tray-icon`)**:
   - Closing the main window minimizes to System Tray instead of quitting (with tray menu: `Open Template Manager`, `Remote Agent: Connected ●`, `Quit`).
   - Optional **"Start with Windows"** toggle (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
2. **Background Async Worker (`tokio` + `rustls`)**:
   - **Heartbeat Loop**: Updates `devices.last_heartbeat_at` and `status` every 30 seconds.
   - **Realtime Subscription + Polling Fallback**: Listens on WSS for `INSERT` on `remote_jobs` where `target_device_id = self.id`, plus a 5-second fallback poll in case of temporary network drops.
   - **Atomic Job Claim**: Updates job from `PENDING` → `CLAIMED` atomically before execution to prevent duplicate runs.
   - **Silent Execution**: Runs InDesign CS6/CC (`UTF-16LE JSX` + `VBS COM` with `SILENT = true`) or DesignCraft Portable without blocking modal alerts on the PC screen.
   - **Progress Streaming**: Updates `progress_pct` and `progress_msg` per page (or phase) and writes final `result_json` (`COMPLETED` / `FAILED`).
3. **Catalog Auto-Sync**:
   - On startup and whenever a paper, layout, or setup is saved/deleted in the PC app, syncs `papers_json` and `active_setups_json` to `device_catalog_snapshot`.
4. **Settings → Mobile Remote Control Tab**:
   - Enable/Disable Remote Control toggle.
   - Machine Name input (e.g., `PC-1`).
   - Live connection badge (`Connected to Relay` / `Reconnecting...`).
   - **Pair Mobile App QR Code**: Displays a scannable QR code containing `{ relayUrl, deviceId, pairingCode }` for one-scan setup on the phone.
   - Recent Remote Jobs log viewer.

---

## 6. Custom Mobile App Plan (Flutter — Android & iOS)

### Tech Stack
- **Framework**: **Flutter** (single codebase compiles to native Android APK / Play Store and iOS IPA / App Store).
- **Theme**: Matching Pro Dark UI (`#0E0F13` background, `#181A20` cards, `#3BB7D9` cyan, `#E2478B` magenta, `#10B981` emerald).
- **Packages**: `supabase_flutter`, `mobile_scanner` (QR pairing), `shared_preferences` / `flutter_secure_storage`, `firebase_messaging` (optional push alerts when job finishes).

### Mobile App Screens

1. **Splash & Authentication / QR Pairing Screen**
   - Sign in (Team Email/PIN) or scan the QR code shown in the PC `.exe` Settings to link workstations.
2. **Workstations Dashboard (Home)**
   - Live status cards for all office PCs:
     - `PC-1 (Windows 7)` — 🟢 Online (Last seen 10s ago)
     - `PC-2 (Windows 11)` — 🟡 Busy (`Generating CDN 24 pgs... 60%`)
     - `PC-3 (Windows 10)` — ⚫ Offline
   - Recent Remote Jobs list with status badges (`✅ 24 pgs`, `⚠️ 2 missing`, `❌ Failed`).
3. **Create Templates (Command Builder)**
   - **Target PC Selector**: Pick any online workstation (warns if offline).
   - **Paper Selector**: Loaded from `device_catalog_snapshot.papers_json`.
   - **Date Picker**: Quick chips (`Today`, `Tomorrow`, `Next Sunday`) + full calendar.
   - **Auto Volume & Issue Preview**: Calculated client-side using the synced `volumeConfig` & `skipDates` (with holiday skip warning + manual override).
   - **Layout / Setup Selector**: Choose a Standard Layout preset (e.g., `Standard 24 Pages`) or an already-saved Active Setup.
   - **Target App Selector**: `Auto` (DesignCraft for TKN/VRM, CC for others), `InDesign CC`, `InDesign CS6`, or `DesignCraft`.
   - **Action Button**: `⚡ Run on PC-1` → dispatches `remote_jobs` record.
4. **Live Job Monitor Modal / Screen**
   - Realtime progress bar (`Queued` → `Claimed` → `Processing` → `Completed`).
   - Final summary card: Created pages count, Output folder path, expandable **Missing Templates** & **Errors** lists, plus **"Re-run"** button.
5. **Active Setups Browser**
   - View Today / Tomorrow / Upcoming Sunday setups synced from the PC and trigger generation with one tap.
6. **App Settings**
   - Manage paired PCs, default workstation, notification preferences, and sign out.

---

## 7. Security & Reliability Safeguards

1. **Authentication & Authorization**:
   - Mobile users authenticate via Supabase Auth (or Team PIN/JWT); PC `.exe` authenticates with its per-device secret token.
   - Row Level Security (RLS) restricts users to only their organization's registered PCs.
2. **Stale Command Protection**:
   - Jobs default to a 15-minute `expires_at` window (configurable) so if a PC is turned off overnight, old commands don't suddenly launch InDesign the next morning.
3. **Single-Execution Lock on PC**:
   - The PC `.exe` runs one InDesign/DesignCraft job at a time via a mutex queue (`status = BUSY`) to prevent COM collisions if two commands arrive back-to-back.
4. **Graceful Reconnection**:
   - Automatic exponential backoff reconnect (`2s → 5s → 10s → 30s`) when office internet flickers.

---

## 8. Phased Implementation Roadmap

### Phase 1 — Cloud Relay Setup
- Create Supabase project and apply SQL schema (`devices`, `device_catalog_snapshot`, `remote_jobs`) + RLS policies + Realtime publication.

### Phase 2 — PC `.exe` Remote Agent (Windows 7 / 10 / 11)
- Add `remote_agent` module to the Rust Native `.exe` (`tokio`, `reqwest`/`tungstenite` with `rustls`, `tray-icon`, QR code generator).
- Implement Heartbeat, Catalog Sync, Atomic Job Claim, Silent InDesign/DesignCraft execution, and Live Progress updates.
- Verify on **Windows 7 SP1**, **Windows 10**, and **Windows 11**.

### Phase 3 — Flutter Mobile App (Android & iOS)
- Build QR Pairing / Auth, Workstations Dashboard, Command Builder (Paper/Date/Vol-Issue/Layout/App), and Live Job Monitor.
- Test end-to-end over **4G/5G Mobile Data** → **Cloud Relay** → **Windows 7 & Windows 11 PCs**.

### Phase 4 — Polish & Distribution
- Add optional push notifications (FCM/APNs) for background job completion.
- Build signed Android APK (direct sideload for staff phones) and iOS build.
