# Voice Dictation Assistant Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a small macOS/Windows desktop voice dictation assistant by adapting NanoWhisper into an OpenAI-only app using `gpt-4o-transcribe`.

**Architecture:** Start from NanoWhisper and keep its Tauri v2 structure: Rust backend for recording, hotkeys, OpenAI calls, paste, tray, settings, and history; React/TypeScript frontend for onboarding, settings, history, and overlay. Work in small phases so every phase can be built and manually tested before moving on.

**Tech Stack:** Tauri v2, Rust, React, TypeScript, Vite, `cpal`, `hound`, `reqwest`, `rusqlite`, `enigo`, OpenAI Speech-to-Text API.

---

## Source Documents

- Technical spec: `docs/TECHNICAL_SPEC.md`
- Base repository: `https://github.com/jicaiinc/nanowhisper`
- Target model: `gpt-4o-transcribe`

## Important Product Rules

- Do not add registration.
- Do not add backend.
- Do not add website.
- Do not add browser extension.
- Do not add payments.
- Do not add local offline transcription.
- Do not press Enter automatically.
- Do not auto-send messages.
- Do not keep temporary audio after processing.
- Do not log OpenAI API keys.

## Planned File Map

### Files Created During Setup

- Create: `README.md`  
  Short project description and local development commands.

- Create: `docs/DEVELOPMENT_NOTES.md`  
  Human-readable notes for setup, manual checks, platform permissions, and known risks.

### Frontend Files To Modify

- Modify: `package.json`  
  Rename package metadata and keep scripts.

- Modify: `src/App.tsx`  
  Main UI: onboarding, settings, history, errors, microphone selection, hotkey, processing mode.

- Modify: `src/types.ts`  
  TypeScript types for settings, history, microphones, and processing modes.

- Modify: `src/App.css`  
  UI polish after simplifying provider settings.

- Modify: `src/overlay/Overlay.tsx`  
  Keep recording and processing indicator. Verify it does not steal focus.

- Modify: `src/overlay/Overlay.css`  
  Overlay visual adjustments if needed.

### Rust Backend Files To Modify

- Modify: `src-tauri/Cargo.toml`  
  Rename package if needed and adjust dependencies.

- Modify: `src-tauri/tauri.conf.json`  
  Product name, bundle identifier, updater settings, windows, icons if needed.

- Modify: `src-tauri/src/settings.rs`  
  Store OpenAI-only settings, selected microphone, hotkey, processing mode, model.

- Modify: `src-tauri/src/commands.rs`  
  Tauri commands for settings, API key validation, microphone list, history, permissions.

- Modify: `src-tauri/src/recorder.rs`  
  List input devices and record from selected microphone.

- Modify: `src-tauri/src/transcribe.rs`  
  OpenAI transcription only. Remove Gemini/custom provider behavior.

- Create: `src-tauri/src/text_processing.rs`  
  Processing modes: as spoken, punctuation, business text.

- Modify: `src-tauri/src/history.rs`  
  Store final text and metadata only. Remove persistent audio path.

- Modify: `src-tauri/src/paste.rs`  
  Improve paste error handling. Keep clipboard fallback.

- Modify: `src-tauri/src/lib.rs`  
  Main flow: start recording, stop recording, transcribe, process, paste, save history, cleanup audio.

- Modify: `src-tauri/src/http.rs`  
  Simplify if proxy/custom provider is removed.

- Modify: `src-tauri/src/permissions.rs`  
  Keep platform permission checks.

- Modify: `src-tauri/src/hotkey.rs`  
  Keep native default hotkey and verify custom shortcut behavior.

- Modify: `src-tauri/src/updater.rs`  
  Remove or disable updater for MVP if not needed.

### Database

- Modify migration logic in `src-tauri/src/history.rs`
- Target table:

```sql
CREATE TABLE transcriptions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    text TEXT NOT NULL,
    transcription_model TEXT NOT NULL,
    processing_mode TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    duration_ms INTEGER
);
```

## Global Verification Commands

Run these after most implementation phases:

```bash
npm run build
```

Expected result:

```text
vite build completed successfully
```

Run Rust tests/build from the Tauri folder:

```bash
cd src-tauri
cargo test
cargo build
```

Expected result:

```text
test result: ok
Finished dev profile
```

Run the desktop app manually:

```bash
npm run tauri dev
```

Expected result:

```text
Tauri desktop app opens
```

If the exact console output differs, the important check is that the command exits successfully or the app opens without a build/runtime error.

---

## Phase 0: Environment And Base Project

### Task 0.1: Install/Verify Local Toolchain

**Files:**

- No source files changed.

- [ ] **Step 1: Verify Node.js**

Run:

```bash
node --version
npm --version
```

Expected:

```text
Node.js and npm versions are printed
```

- [ ] **Step 2: Verify Rust**

Run:

```bash
rustc --version
cargo --version
```

Expected:

```text
Rust and Cargo versions are printed
```

- [ ] **Step 3: Verify Tauri prerequisites**

Run:

```bash
npx tauri --version
```

Expected:

```text
Tauri CLI version is printed or npm installs/uses the local CLI
```

- [ ] **Step 4: Stop if Rust is missing**

If `cargo` is not found, install Rust from `https://rustup.rs/`, then rerun Step 2.

### Task 0.2: Bring NanoWhisper Into The Workspace

**Files:**

- Create: project files from NanoWhisper base repository.

- [ ] **Step 1: Clone NanoWhisper into a temporary folder**

Run from the parent project folder:

```bash
git clone https://github.com/jicaiinc/nanowhisper.git nanowhisper-base
```

Expected:

```text
Repository cloned
```

- [ ] **Step 2: Copy source files into this project**

Run:

```bash
rsync -av --exclude .git nanowhisper-base/ ./
```

Expected:

```text
NanoWhisper files copied into the current project
```

- [ ] **Step 3: Keep existing docs**

Check:

```bash
ls docs/TECHNICAL_SPEC.md docs/superpowers/plans/2026-06-02-voice-dictation-assistant.md
```

Expected:

```text
Both project documents still exist
```

- [ ] **Step 4: Install dependencies**

Run:

```bash
npm install
```

Expected:

```text
Dependencies installed and package-lock.json updated if needed
```

- [ ] **Step 5: Verify base frontend build**

Run:

```bash
npm run build
```

Expected:

```text
Frontend build succeeds before modifications
```

- [ ] **Step 6: Verify base Rust build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Rust tests/build succeed before modifications
```

- [ ] **Step 7: Commit base import**

Run:

```bash
git add .
git commit -m "chore: import NanoWhisper base"
```

Expected:

```text
Base project committed
```

---

## Phase 1: Rename And Remove Non-MVP Product Surface

### Task 1.1: Rename App Metadata

**Files:**

- Modify: `package.json`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src/App.tsx`

- [ ] **Step 1: Update `package.json`**

Set:

```json
{
  "name": "voice-dictation-assistant",
  "private": true,
  "type": "module"
}
```

Keep existing scripts and dependency versions unless a build requires a change.

- [ ] **Step 2: Update `src-tauri/Cargo.toml` package name**

Set:

```toml
[package]
name = "voice-dictation-assistant"
edition = "2021"
license = "Apache-2.0"
```

Keep the existing version initially.

- [ ] **Step 3: Update `src-tauri/tauri.conf.json`**

Set:

```json
{
  "productName": "Voice Dictation Assistant",
  "identifier": "com.voice-dictation-assistant.app"
}
```

Keep build settings unchanged.

- [ ] **Step 4: Replace visible app name in `src/App.tsx`**

Replace user-visible `NanoWhisper` labels with:

```text
Voice Dictation Assistant
```

- [ ] **Step 5: Build**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Frontend and Rust build pass
```

- [ ] **Step 6: Commit**

Run:

```bash
git add package.json src-tauri/Cargo.toml src-tauri/tauri.conf.json src/App.tsx
git commit -m "chore: rename app to Voice Dictation Assistant"
```

### Task 1.2: Disable Updater For MVP

**Files:**

- Modify: `package.json`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src/App.tsx`

- [ ] **Step 1: Remove updater plugin from Rust builder**

In `src-tauri/src/lib.rs`, remove:

```rust
.plugin(tauri_plugin_updater::Builder::new().build())
```

Remove updater initialization:

```rust
updater::init(&app_handle);
```

- [ ] **Step 2: Remove updater commands from invoke handler**

In `src-tauri/src/lib.rs`, remove:

```rust
commands::check_for_update,
commands::restart_to_update,
```

- [ ] **Step 3: Remove updater command handlers**

In `src-tauri/src/commands.rs`, remove functions:

```rust
check_for_update
restart_to_update
```

- [ ] **Step 4: Remove updater module usage**

In `src-tauri/src/lib.rs`, remove:

```rust
mod updater;
```

In `src-tauri/src/commands.rs`, remove:

```rust
use crate::updater;
```

- [ ] **Step 5: Remove updater UI from `src/App.tsx`**

Remove state:

```ts
const [updateVersion, setUpdateVersion] = useState<string | null>(null);
const [updateBlocked, setUpdateBlocked] = useState(false);
```

Remove listener:

```ts
const unlisten3 = listen<{ version: string }>("update-downloaded", ...)
```

Remove update banner UI.

- [ ] **Step 6: Remove updater dependency**

In `package.json`, remove:

```json
"@tauri-apps/plugin-updater": "^2.10.0"
```

In `src-tauri/Cargo.toml`, remove:

```toml
tauri-plugin-updater = "2"
```

- [ ] **Step 7: Remove updater config**

In `src-tauri/tauri.conf.json`, remove:

```json
"plugins": {
  "updater": {
    "pubkey": "...",
    "endpoints": ["..."]
  }
}
```

Set:

```json
"createUpdaterArtifacts": false
```

- [ ] **Step 8: Build**

Run:

```bash
npm install
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
No updater-related compile errors
```

- [ ] **Step 9: Commit**

Run:

```bash
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/src/lib.rs src-tauri/src/commands.rs src/App.tsx
git commit -m "chore: remove updater from MVP"
```

---

## Phase 2: OpenAI-Only Settings

### Task 2.1: Simplify Rust Settings

**Files:**

- Modify: `src-tauri/src/settings.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [x] **Step 1: Replace `AppSettings` with MVP fields**

In `src-tauri/src/settings.rs`, define:

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const MODEL_GPT_4O_TRANSCRIBE: &str = "gpt-4o-transcribe";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub selected_microphone: Option<String>,
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    #[serde(default = "default_processing_mode")]
    pub processing_mode: String,
    #[serde(default = "default_sound_enabled")]
    pub sound_enabled: bool,
    #[serde(default)]
    pub overlay_rx: Option<f64>,
    #[serde(default)]
    pub overlay_ry: Option<f64>,
}

fn default_model() -> String {
    MODEL_GPT_4O_TRANSCRIBE.to_string()
}

fn default_shortcut() -> String {
    String::new()
}

fn default_processing_mode() -> String {
    "as_spoken".to_string()
}

fn default_sound_enabled() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: default_model(),
            selected_microphone: None,
            shortcut: default_shortcut(),
            processing_mode: default_processing_mode(),
            sound_enabled: default_sound_enabled(),
            overlay_rx: None,
            overlay_ry: None,
        }
    }
}

impl AppSettings {
    pub fn active_api_key(&self) -> &str {
        &self.api_key
    }

    pub fn openai_base_url(&self) -> &str {
        DEFAULT_OPENAI_BASE_URL
    }
}

fn settings_path() -> PathBuf {
    crate::data_dir().join("settings.json")
}

pub fn get_settings() -> AppSettings {
    let path = settings_path();
    match std::fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<AppSettings>(&content).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(settings: &AppSettings) {
    let dir = crate::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(&path, json);
    }
}
```

- [x] **Step 2: Remove provider-specific checks from `commands.rs`**

In `validate_api_key`, use only:

```rust
#[tauri::command]
pub async fn validate_api_key(settings: AppSettings) -> Result<(), String> {
    let active_key = settings.active_api_key().trim().to_string();
    if active_key.is_empty() {
        return Err("API key not configured".into());
    }

    let client = crate::http::client_for_settings(&settings).map_err(|e| e.to_string())?;
    crate::transcribe::validate_api_key(
        &client,
        &active_key,
        &settings.model,
        settings.openai_base_url(),
    )
    .await
    .map_err(|e| e.to_string())
}
```

- [x] **Step 3: Remove provider logging from `lib.rs`**

Replace provider startup log with:

```rust
log::info!("App started. Shortcut: {}", settings.shortcut);
let active_key_set = !settings.active_api_key().trim().is_empty();
log::info!("API key configured: {}", active_key_set);
```

- [x] **Step 4: Build**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
No references to removed provider fields
```

- [x] **Step 5: Commit**

Run:

```bash
git add src-tauri/src/settings.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "refactor: simplify settings for OpenAI MVP"
```

### Task 2.2: Simplify Frontend Types And Settings UI

**Files:**

- Modify: `src/types.ts`
- Modify: `src/App.tsx`

- [x] **Step 1: Replace `AppSettings` in `src/types.ts`**

Use:

```ts
export type ProcessingMode = "as_spoken" | "punctuation" | "business";

export interface MicrophoneDevice {
  id: string;
  name: string;
  is_default: boolean;
}

export interface HistoryEntry {
  id: number;
  text: string;
  transcription_model: string;
  processing_mode: ProcessingMode;
  timestamp: number;
  duration_ms: number | null;
}

export interface AppSettings {
  api_key: string;
  model: string;
  selected_microphone: string | null;
  shortcut: string;
  processing_mode: ProcessingMode;
  sound_enabled: boolean;
  overlay_rx: number | null;
  overlay_ry: number | null;
}
```

- [x] **Step 2: Remove provider helpers from `src/App.tsx`**

Remove frontend logic for:

```ts
provider
gemini_api_key
custom_api_key
custom_base_url
proxy_mode
proxy_url
```

- [x] **Step 3: Keep one model option**

Use:

```ts
const OPENAI_MODELS = [
  { value: "gpt-4o-transcribe", label: "gpt-4o-transcribe" },
];
```

- [x] **Step 4: Make API key helper simple**

Use:

```ts
function activeApiKey(settings: AppSettings): string {
  return settings.api_key;
}

function canTestConnection(settings: AppSettings): boolean {
  return Boolean(settings.api_key.trim() && settings.model.trim());
}
```

- [x] **Step 5: Replace connection settings form**

The form should include:

```tsx
<input
  type="password"
  value={settings.api_key}
  onChange={(e) => onChange({ api_key: e.target.value })}
  placeholder="sk-proj-..."
/>

<select
  value={settings.model}
  onChange={(e) => onChange({ model: e.target.value })}
>
  {OPENAI_MODELS.map((model) => (
    <option key={model.value} value={model.value}>
      {model.label}
    </option>
  ))}
</select>
```

- [x] **Step 6: Build**

Run:

```bash
npm run build
```

Expected:

```text
TypeScript has no provider-related errors
```

- [x] **Step 7: Commit**

Run:

```bash
git add src/types.ts src/App.tsx
git commit -m "refactor: simplify frontend settings for OpenAI only"
```

---

## Phase 3: Microphone Selection

### Task 3.1: Add Microphone Device Listing In Rust

**Files:**

- Modify: `src-tauri/src/recorder.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [x] **Step 1: Add `MicrophoneDevice` type**

In `src-tauri/src/recorder.rs`, add:

```rust
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MicrophoneDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}
```

- [x] **Step 2: Add list function**

In `src-tauri/src/recorder.rs`, add:

```rust
pub fn list_input_devices() -> Result<Vec<MicrophoneDevice>> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|device| device.name().ok());

    let devices = host.input_devices()?;
    let mut result = Vec::new();

    for (index, device) in devices.enumerate() {
        let name = device.name().unwrap_or_else(|_| format!("Microphone {}", index + 1));
        let is_default = default_name.as_ref().is_some_and(|default| default == &name);
        result.push(MicrophoneDevice {
            id: name.clone(),
            name,
            is_default,
        });
    }

    Ok(result)
}
```

- [x] **Step 3: Add command**

In `src-tauri/src/commands.rs`, add:

```rust
#[tauri::command]
pub fn list_microphones() -> Result<Vec<crate::recorder::MicrophoneDevice>, String> {
    crate::recorder::list_input_devices().map_err(|e| e.to_string())
}
```

- [x] **Step 4: Register command**

In `src-tauri/src/lib.rs` invoke handler, add:

```rust
commands::list_microphones,
```

- [x] **Step 5: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Rust build succeeds
```

- [x] **Step 6: Commit**

Run:

```bash
git add src-tauri/src/recorder.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: list available microphones"
```

### Task 3.2: Record From Selected Microphone

**Files:**

- Modify: `src-tauri/src/recorder.rs`
- Modify: `src-tauri/src/lib.rs`

- [x] **Step 1: Change recorder start signature**

Change:

```rust
pub fn start(&self, app_handle: AppHandle) -> Result<()>
```

To:

```rust
pub fn start(&self, app_handle: AppHandle, selected_microphone: Option<String>) -> Result<()>
```

- [x] **Step 2: Add device selection helper**

In `src-tauri/src/recorder.rs`, add:

```rust
fn select_input_device(
    host: &cpal::Host,
    selected_microphone: Option<&str>,
) -> Result<cpal::Device> {
    if let Some(selected) = selected_microphone {
        for device in host.input_devices()? {
            let name = device.name().unwrap_or_default();
            if name == selected {
                return Ok(device);
            }
        }
        anyhow::bail!("Selected microphone is not available: {}", selected);
    }

    host.default_input_device()
        .ok_or_else(|| anyhow::anyhow!("No input device available"))
}
```

- [x] **Step 3: Use selected microphone inside worker**

Replace:

```rust
let device = match host.default_input_device() {
    Some(d) => d,
    None => {
        log::error!("No input device available");
        *is_recording.lock().unwrap() = false;
        return;
    }
};
```

With:

```rust
let device = match select_input_device(&host, selected_microphone.as_deref()) {
    Ok(d) => d,
    Err(e) => {
        log::error!("Failed to select input device: {}", e);
        *is_recording.lock().unwrap() = false;
        return;
    }
};
```

- [x] **Step 4: Pass setting from `lib.rs`**

In `start_recording`, load settings and call:

```rust
if let Err(e) = recorder.start(app_handle.clone(), saved.selected_microphone.clone()) {
    log::error!("Failed to start recording: {}", e);
    close_overlay(app_handle);
    return;
}
```

- [x] **Step 5: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Recorder compiles with selected microphone
```

- [x] **Step 6: Commit**

Run:

```bash
git add src-tauri/src/recorder.rs src-tauri/src/lib.rs
git commit -m "feat: record from selected microphone"
```

### Task 3.3: Add Microphone Selection UI

**Files:**

- Modify: `src/App.tsx`
- Modify: `src/types.ts`

- [x] **Step 1: Add microphone state**

In `App`, add:

```ts
const [microphones, setMicrophones] = useState<MicrophoneDevice[]>([]);
const [microphonesError, setMicrophonesError] = useState<string | null>(null);
```

- [x] **Step 2: Add loader**

Add:

```ts
const loadMicrophones = useCallback(async () => {
  try {
    const devices = await invoke<MicrophoneDevice[]>("list_microphones");
    setMicrophones(devices);
    setMicrophonesError(null);
  } catch (error) {
    setMicrophonesError(String(error));
  }
}, []);
```

- [x] **Step 3: Load microphones on startup**

In startup `useEffect`, call:

```ts
loadMicrophones();
```

Add `loadMicrophones` to the dependency list.

- [x] **Step 4: Add select in settings**

Render:

```tsx
<select
  value={settings.selected_microphone ?? ""}
  onChange={(e) =>
    setSettings({
      ...settings,
      selected_microphone: e.target.value || null,
    })
  }
>
  <option value="">System default microphone</option>
  {microphones.map((mic) => (
    <option key={mic.id} value={mic.id}>
      {mic.name}{mic.is_default ? " (default)" : ""}
    </option>
  ))}
</select>
{microphonesError && <p>{microphonesError}</p>}
```

- [x] **Step 5: Build**

Run:

```bash
npm run build
```

Expected:

```text
Microphone UI compiles
```

- [x] **Step 6: Manual check**

Run:

```bash
npm run tauri dev
```

Expected:

```text
Settings show a microphone dropdown
```

- [x] **Step 7: Commit**

Run:

```bash
git add src/App.tsx src/types.ts
git commit -m "feat: add microphone selection UI"
```

---

## Phase 4: Text Processing Modes

### Task 4.1: Add Rust Text Processing Module

**Files:**

- Create: `src-tauri/src/text_processing.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/settings.rs`

- [x] **Step 1: Create processing module**

Create `src-tauri/src/text_processing.rs`:

```rust
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingMode {
    AsSpoken,
    Punctuation,
    Business,
}

impl ProcessingMode {
    pub fn from_settings(value: &str) -> Self {
        match value {
            "punctuation" => Self::Punctuation,
            "business" => Self::Business,
            _ => Self::AsSpoken,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AsSpoken => "as_spoken",
            Self::Punctuation => "punctuation",
            Self::Business => "business",
        }
    }
}

pub async fn process_text(
    client: &reqwest::Client,
    api_key: &str,
    mode: ProcessingMode,
    text: &str,
) -> Result<String> {
    match mode {
        ProcessingMode::AsSpoken => Ok(clean_as_spoken(text)),
        ProcessingMode::Punctuation => process_with_openai(client, api_key, punctuation_prompt(text)).await,
        ProcessingMode::Business => process_with_openai(client, api_key, business_prompt(text)).await,
    }
}

fn clean_as_spoken(text: &str) -> String {
    text.trim().to_string()
}

fn punctuation_prompt(text: &str) -> String {
    format!(
        "Исправь пунктуацию и сделай текст читабельным. Не меняй смысл, не добавляй новые факты. Верни только готовый текст.\n\nТекст:\n{}",
        text
    )
}

fn business_prompt(text: &str) -> String {
    format!(
        "Преврати устную мысль в нормальное рабочее сообщение. Пиши естественно, по делу, без канцелярита и без добавления новых фактов. Верни только готовый текст.\n\nТекст:\n{}",
        text
    )
}

async fn process_with_openai(
    client: &reqwest::Client,
    api_key: &str,
    prompt: String,
) -> Result<String> {
    let body = serde_json::json!({
        "model": "gpt-4.1-mini",
        "input": prompt
    });

    let resp = client
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Text processing API error {}: {}", status, body);
    }

    let json: serde_json::Value = resp.json().await?;
    let text = json["output_text"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing output_text field in text processing response"))?;

    Ok(text.trim().to_string())
}
```

- [x] **Step 2: Register module**

In `src-tauri/src/lib.rs`, add:

```rust
mod text_processing;
```

- [x] **Step 3: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Text processing module compiles
```

- [x] **Step 4: Commit**

Run:

```bash
git add src-tauri/src/text_processing.rs src-tauri/src/lib.rs
git commit -m "feat: add text processing modes"
```

### Task 4.2: Use Processing After Transcription

**Files:**

- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/history.rs`

- [x] **Step 1: Compute mode before async task**

In `stop_and_transcribe`, after loading settings, add:

```rust
let processing_mode = text_processing::ProcessingMode::from_settings(&settings.processing_mode);
```

- [x] **Step 2: Process successful transcription**

Inside the async task, replace direct success handling:

```rust
Ok(text) => {
    log::info!("Transcription: {}", text);
    ...
}
```

With:

```rust
Ok(raw_text) => {
    let final_text = match text_processing::process_text(
        &http_client,
        &active_key,
        processing_mode,
        &raw_text,
    )
    .await
    {
        Ok(text) => text,
        Err(e) => {
            log::error!("Text processing failed: {}", e);
            raw_text
        }
    };

    let _ = handle.clipboard().write_text(&final_text);
    close_overlay(&handle);

    let paste_handle = handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(PASTE_DELAY_MS));
        if let Err(e) = paste::simulate_paste(&paste_handle) {
            log::error!("Paste failed: {}", e);
            let _ = paste_handle.emit("paste-failed", ());
        }
    });

    let _ = history.add_entry(
        &final_text,
        &model,
        processing_mode.as_str(),
        duration_ms,
    );
}
```

- [x] **Step 3: Update history signature**

In `src-tauri/src/history.rs`, change `add_entry` to accept:

```rust
pub fn add_entry(
    &self,
    text: &str,
    transcription_model: &str,
    processing_mode: &str,
    duration_ms: Option<i64>,
) -> Result<HistoryEntry>
```

- [x] **Step 4: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
No compile errors from changed add_entry signature
```

- [x] **Step 5: Commit**

Run:

```bash
git add src-tauri/src/lib.rs src-tauri/src/history.rs
git commit -m "feat: process text after transcription"
```

### Task 4.3: Add Processing Mode UI

**Files:**

- Modify: `src/App.tsx`
- Modify: `src/types.ts`

- [x] **Step 1: Add labels**

In `src/App.tsx`, add:

```ts
const PROCESSING_MODES = [
  { value: "as_spoken", label: "Как сказано" },
  { value: "punctuation", label: "Исправить пунктуацию" },
  { value: "business", label: "Деловой текст" },
] as const;
```

- [x] **Step 2: Add select to onboarding/settings**

Render:

```tsx
<select
  value={settings.processing_mode}
  onChange={(e) =>
    setSettings({
      ...settings,
      processing_mode: e.target.value as AppSettings["processing_mode"],
    })
  }
>
  {PROCESSING_MODES.map((mode) => (
    <option key={mode.value} value={mode.value}>
      {mode.label}
    </option>
  ))}
</select>
```

- [x] **Step 3: Build**

Run:

```bash
npm run build
```

Expected:

```text
Processing mode UI compiles
```

- [x] **Step 4: Commit**

Run:

```bash
git add src/App.tsx src/types.ts
git commit -m "feat: add processing mode setting"
```

---

## Phase 5: History Without Audio

### Task 5.1: Update History Schema

**Files:**

- Modify: `src-tauri/src/history.rs`
- Modify: `src/types.ts`
- Modify: `src/App.tsx`

- [x] **Step 1: Replace migrations**

In `src-tauri/src/history.rs`, use a migration that creates:

```rust
static MIGRATIONS: &[M] = &[
    M::up(
        "CREATE TABLE IF NOT EXISTS transcriptions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            transcription_model TEXT NOT NULL,
            processing_mode TEXT NOT NULL,
            timestamp INTEGER NOT NULL,
            duration_ms INTEGER
        );",
    ),
];
```

Implementation note: kept the old migrations and added a new migration that rebuilds the table without `audio_path` and renames `model` to `transcription_model`. This preserves existing local history instead of breaking already migrated databases.

- [x] **Step 2: Replace `HistoryEntry`**

Use:

```rust
#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub text: String,
    pub transcription_model: String,
    pub processing_mode: String,
    pub timestamp: i64,
    pub duration_ms: Option<i64>,
}
```

- [x] **Step 3: Update SQL queries**

Use fields:

```sql
SELECT id, text, transcription_model, processing_mode, timestamp, duration_ms FROM transcriptions
```

And insert:

```sql
INSERT INTO transcriptions (text, transcription_model, processing_mode, timestamp, duration_ms)
VALUES (?1, ?2, ?3, ?4, ?5)
```

- [x] **Step 4: Remove audio deletion from history delete**

`delete_entry` should only run:

```rust
conn.execute("DELETE FROM transcriptions WHERE id = ?1", [id])?;
```

- [x] **Step 5: Remove retry UI**

In `src/App.tsx`, remove:

```ts
const [retrying, setRetrying] = useState<number | null>(null);
const retryEntry = async (id: number) => { ... };
```

Remove retry button from history row.

- [x] **Step 6: Build**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
History compiles without audio_path/retry
```

- [x] **Step 7: Commit**

Run:

```bash
git add src-tauri/src/history.rs src/App.tsx src/types.ts
git commit -m "refactor: store history without audio files"
```

### Task 5.2: Remove Retry Transcription Command

**Files:**

- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [x] **Step 1: Remove command handler**

In `src-tauri/src/commands.rs`, remove:

```rust
retry_transcription
```

- [x] **Step 2: Remove invoke registration**

In `src-tauri/src/lib.rs`, remove:

```rust
commands::retry_transcription,
```

- [x] **Step 3: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
No retry_transcription references remain
```

- [x] **Step 4: Verify no references**

Run:

```bash
rg "retry_transcription|audio_path" src src-tauri
```

Expected:

```text
No matches
```

Implementation note: no working-code references remain. The only remaining `audio_path` strings are in the legacy migration/test that preserve old local history during migration.

- [x] **Step 5: Commit**

Run:

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "refactor: remove retry transcription command"
```

---

## Phase 6: Temporary Audio Cleanup

### Task 6.1: Stop Persisting Audio Files

**Files:**

- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/history.rs`

- [x] **Step 1: Remove persistent audio directory use**

In `stop_and_transcribe`, remove:

```rust
let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S%.3f").to_string();
let audio_filename = format!("{}.wav", timestamp);
let audio_path = history.audio_dir().join(&audio_filename);
std::fs::write(&audio_path, &wav_data)
let audio_path_str = audio_path.to_string_lossy().to_string();
```

- [x] **Step 2: Keep audio in memory**

Use `wav_data` directly for OpenAI request.

- [x] **Step 3: Remove `audio_dir` setup from history**

In `HistoryManager::new`, remove creation of:

```rust
let audio_dir = data_dir.join("audio");
std::fs::create_dir_all(&audio_dir)?;
```

Remove method:

```rust
pub fn audio_dir(&self) -> PathBuf
```

- [x] **Step 4: Build**

Run:

```bash
cd src-tauri
cargo test
cargo build
```

Expected:

```text
No audio_dir/audio_path references remain
```

- [x] **Step 5: Verify no audio path references**

Run:

```bash
rg "audio_dir|audio_path|audio_filename" src-tauri/src
```

Expected:

```text
No matches
```

Implementation note: no persistent audio references remain. `audio_path` appears only in migration compatibility code and its test.

- [x] **Step 6: Commit**

Run:

```bash
git add src-tauri/src/lib.rs src-tauri/src/history.rs
git commit -m "refactor: keep recorded audio in memory only"
```

---

## Phase 7: Paste Fallback And Notifications

### Task 7.1: Add Paste Failure Event UI

**Files:**

- Modify: `src-tauri/src/lib.rs`
- Modify: `src/App.tsx`

- [x] **Step 1: Emit `paste-failed` from Rust**

In paste thread inside `src-tauri/src/lib.rs`, ensure failed paste emits:

```rust
if let Err(e) = paste::simulate_paste(&paste_handle) {
    log::error!("Paste failed: {}", e);
    let _ = paste_handle.emit("paste-failed", ());
}
```

- [x] **Step 2: Add UI state**

In `src/App.tsx`, add:

```ts
const [pasteFallbackMsg, setPasteFallbackMsg] = useState<string | null>(null);
```

- [x] **Step 3: Listen for event**

In startup `useEffect`, add:

```ts
const unlistenPasteFailed = listen("paste-failed", () => {
  setPasteFallbackMsg("Текст скопирован в буфер обмена. Вставьте его вручную.");
  setTimeout(() => setPasteFallbackMsg(null), 5000);
});
```

Cleanup:

```ts
unlistenPasteFailed.then((f) => f());
```

- [x] **Step 4: Render message**

Near the existing error banner, render:

```tsx
{pasteFallbackMsg && (
  <div className="mb-3 px-3 py-2 rounded-lg text-xs">
    {pasteFallbackMsg}
  </div>
)}
```

- [x] **Step 5: Build**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Paste fallback event compiles
```

- [x] **Step 6: Commit**

Run:

```bash
git add src-tauri/src/lib.rs src/App.tsx
git commit -m "feat: notify when auto paste fails"
```

### Task 7.2: Verify No Enter Key Is Simulated

**Files:**

- Modify only if a bad reference is found.

- [x] **Step 1: Search for Enter simulation**

Run:

```bash
rg "Enter|Return|Key::Return|Key::Enter|\\n" src-tauri/src src
```

Expected:

```text
No code simulates Enter after paste
```

- [x] **Step 2: If Enter simulation exists, remove it**

Only paste shortcut should remain:

```rust
Cmd+V on macOS
Ctrl+V on Windows
```

- [x] **Step 3: Build**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
Build succeeds
```

- [x] **Step 4: Commit if changed**

Run:

```bash
git add src-tauri/src src
git commit -m "fix: prevent automatic enter after dictation"
```

If no files changed, do not commit.

---

## Phase 8: Final UI Simplification

### Task 8.1: Clean Onboarding And Settings Copy

**Files:**

- Modify: `src/App.tsx`
- Modify: `src/App.css`

- [x] **Step 1: Onboarding sections**

Onboarding should show these sections:

```text
1. OpenAI API key
2. Microphone
3. Accessibility permission, macOS only
4. Microphone selection
5. Shortcut
6. Text mode
```

- [x] **Step 2: Settings sections**

Settings should show:

```text
OpenAI API key
Model: gpt-4o-transcribe
Microphone
Shortcut
Text mode
Sound effects, if kept
Permissions
```

- [x] **Step 3: Remove old provider text**

Run:

```bash
rg "Gemini|OpenAI-compatible|Proxy|whisper-1" src src-tauri docs
```

Expected:

```text
No product/UI references remain, except historical notes if explicitly kept outside app code
```

Implementation note: `src` and `src-tauri/src` are clean. Historical references remain in docs/reports and the implementation plan as context for previous refactors.

- [x] **Step 4: Build**

Run:

```bash
npm run build
```

Expected:

```text
Frontend build succeeds
```

- [x] **Step 5: Commit**

Run:

```bash
git add src/App.tsx src/App.css
git commit -m "refactor: simplify MVP settings UI"
```

---

## Phase 9: Manual End-To-End Testing

### Task 9.1: macOS Manual Test

**Files:**

- Create or modify: `docs/DEVELOPMENT_NOTES.md`

- [x] **Step 1: Start app**

Run:

```bash
npm run tauri dev
```

Expected:

```text
App opens and tray/menu bar icon appears
```

Implementation note: `npm run tauri dev` successfully started Vite at `http://localhost:1420/` and launched `target/debug/voice-dictation-assistant` on macOS. No startup console errors appeared before the dev process was stopped.

- [x] **Step 2: Test settings**

Manual checks:

```text
OpenAI API key can be entered
API key test works
Microphone permission can be requested
Accessibility permission can be requested
Microphone list appears
Shortcut can be configured
Text mode can be selected
```

Implementation note: user manually confirmed settings checks 1-3 OK. Text mode was saved as `punctuation` in local settings. Manual test confirmed transcription, clipboard, history, and later auto-paste in Notes/TextEdit.

- [x] **Step 3: Test dictation in Notes**

Manual checks:

```text
Put cursor in Notes
Press hotkey
Overlay appears
Speak one sentence
Press hotkey again
Text appears in Notes
No Enter is pressed
History entry appears
```

Implementation note: after switching macOS paste to native `CGEvent` and restoring target focus, user confirmed text inserted automatically in Notes/TextEdit.

- [x] **Step 4: Test dictation in browser input**

Manual checks:

```text
Put cursor in a browser text input
Dictate text
Text is inserted
Message/form is not submitted automatically
```

Implementation note: user manually confirmed browser input on macOS works after the native `CGEvent` paste fix. Text is inserted into the browser field and the form is not auto-submitted.

- [x] **Step 5: Test paste fallback**

Manual check:

```text
Temporarily remove Accessibility permission
Dictate text
Text remains in clipboard
App shows fallback message
Manual Cmd+V inserts text
```

Implementation note: system Accessibility toggles did not produce a clean fallback test in dev mode because macOS still allowed paste through the dev launch chain. Added `VOICE_KEYBOARD_FORCE_PASTE_FAILURE=1` as a dev/test-only switch to force the paste failure path. User confirmed text was not auto-inserted and manual `Cmd+V` inserted the clipboard text.

- [x] **Step 6: Document result**

Append to `docs/DEVELOPMENT_NOTES.md`:

```md
## macOS Manual Test

- Date:
- Machine:
- API key check:
- Microphone selection:
- Hotkey:
- Notes paste:
- Browser paste:
- Paste fallback:
- Known issues:
```

Implementation note: macOS result recorded in `docs/DEVELOPMENT_NOTES.md`. Settings, Notes/TextEdit dictation, browser input dictation, clipboard, history, auto-paste, and forced paste fallback are confirmed.

- [ ] **Step 7: Commit notes**

Run:

```bash
git add docs/DEVELOPMENT_NOTES.md
git commit -m "docs: record macOS manual test results"
```

### Task 9.2: Windows Manual Test

**Files:**

- Modify: `docs/DEVELOPMENT_NOTES.md`

- [ ] **Step 1: Start app on Windows**

Run:

```bash
npm run tauri dev
```

Expected:

```text
App opens and system tray icon appears
```

- [ ] **Step 2: Test settings**

Manual checks:

```text
OpenAI API key can be entered
API key test works
Microphone access works
Microphone list appears
Shortcut can be configured
Text mode can be selected
```

- [ ] **Step 3: Test dictation in Notepad**

Manual checks:

```text
Put cursor in Notepad
Press hotkey
Overlay appears
Speak one sentence
Press hotkey again
Text appears in Notepad
No Enter is pressed
History entry appears
```

- [ ] **Step 4: Test browser input**

Manual checks:

```text
Put cursor in a browser text input
Dictate text
Text is inserted
Form is not submitted automatically
```

- [ ] **Step 5: Document result**

Append to `docs/DEVELOPMENT_NOTES.md`:

```md
## Windows Manual Test

- Date:
- Machine:
- API key check:
- Microphone selection:
- Hotkey:
- Notepad paste:
- Browser paste:
- Paste fallback:
- Known issues:
```

- [ ] **Step 6: Commit notes**

Run:

```bash
git add docs/DEVELOPMENT_NOTES.md
git commit -m "docs: record Windows manual test results"
```

---

## Phase 10: Final Verification And MVP Readiness

### Task 10.1: Full Static Verification

**Files:**

- Modify only if verification finds issues.

- [x] **Step 1: Check forbidden model**

Run:

```bash
rg "whisper-1|Gemini|OpenAI-compatible" src src-tauri
```

Expected:

```text
No matches
```

Implementation note: no matches in `src` or `src-tauri`.

- [x] **Step 2: Check API key logging**

Run:

```bash
rg "api_key|active_key|bearer|Authorization" src-tauri/src
```

Expected:

```text
API key is used for requests/settings only and not printed in logs
```

Implementation note: API key appears in settings/request code and `.bearer_auth(...)`. The app logs only `API key configured: true/false`, not the key value.

- [x] **Step 3: Check no persistent audio paths**

Run:

```bash
rg "audio_path|audio_dir|\\.wav" src-tauri/src
```

Expected:

```text
No persistent history audio_path usage
```

Note: `.wav` can still appear in upload file names such as `audio.wav` for OpenAI multipart upload.

Implementation note: `audio_path` remains only in legacy migration/test compatibility code. `.wav` appears only in legacy test data and multipart upload file names.

- [x] **Step 4: Check no Enter simulation**

Run:

```bash
rg "Key::Return|Key::Enter|Enter|Return" src-tauri/src/paste.rs src-tauri/src/lib.rs
```

Expected:

```text
No Enter simulation after paste
```

Implementation note: search found only `Returns` in comments, not keyboard simulation.

- [x] **Step 5: Run builds**

Run:

```bash
npm run build
cd src-tauri
cargo test
cargo build
```

Expected:

```text
All builds and tests pass
```

Implementation note: `npm run build` succeeded; `cargo test` passed 12 tests; `cargo build` succeeded.

- [x] **Step 6: Commit fixes if needed**

If files changed:

```bash
git add .
git commit -m "fix: complete MVP verification"
```

If no files changed, do not commit.

Implementation note: no code fixes were needed. Documentation results were committed separately.

### Task 10.2: MVP Acceptance Checklist

**Files:**

- Modify: `docs/DEVELOPMENT_NOTES.md`

- [ ] **Step 1: Add final checklist**

Append:

```md
## MVP Acceptance Checklist

- [ ] App launches on macOS.
- [ ] App launches on Windows.
- [ ] App works in background.
- [ ] Tray/menu bar icon exists.
- [ ] Settings window exists.
- [ ] OpenAI API key can be entered.
- [ ] OpenAI API key can be checked.
- [ ] API key is not logged.
- [ ] Microphone can be selected.
- [ ] Hotkey can be configured.
- [ ] Hotkey starts recording.
- [ ] Repeated hotkey stops recording.
- [ ] Overlay appears during recording.
- [ ] Audio is sent to OpenAI.
- [ ] Only `gpt-4o-transcribe` is used.
- [ ] Three text modes exist.
- [ ] Text is inserted into active field.
- [ ] Paste fallback leaves text in clipboard.
- [ ] History shows recent dictations.
- [ ] History text can be copied.
- [ ] Temporary audio is not stored.
- [ ] App does not press Enter automatically.
```

- [ ] **Step 2: Commit checklist**

Run:

```bash
git add docs/DEVELOPMENT_NOTES.md
git commit -m "docs: add MVP acceptance checklist"
```

---

## Recommended Execution Order

1. Phase 0: Environment and base project.
2. Phase 1: Rename and remove updater.
3. Phase 2: OpenAI-only settings.
4. Phase 3: Microphone selection.
5. Phase 4: Text processing modes.
6. Phase 5: History without audio.
7. Phase 6: Temporary audio cleanup.
8. Phase 7: Paste fallback and notifications.
9. Phase 8: Final UI simplification.
10. Phase 9: Manual macOS/Windows tests.
11. Phase 10: Final verification.

## Notes For Implementation

- Prefer small commits after each task.
- Do not change architecture beyond what is needed for MVP.
- If a task fails to build, fix that task before starting the next one.
- If secure storage is added later, keep it as a separate phase because it affects settings and migration behavior.
- If Windows testing is not available immediately, mark it as a blocker in `docs/DEVELOPMENT_NOTES.md` instead of claiming MVP is complete.
