# Windows MVP Design

## Goal

Prepare the existing Tauri desktop app for a first unsigned Windows MVP release.

The target result is a Windows build that can be installed and manually tested in a Windows VM or on a Windows PC. Code signing is out of scope for this step.

## Current Context

The app is already built with Tauri v2, Rust, React, TypeScript, and Vite. The macOS MVP is already published as an unsigned `.dmg`.

Windows support is partially present in the code:

- native hotkey monitor uses Right Ctrl on Windows;
- paste uses Ctrl+V on Windows;
- Tauri tray icon is enabled;
- Windows icon assets are already present;
- the technical spec already lists Windows as an MVP platform.

The missing part is release readiness: unsigned Windows bundling, clear build instructions, and a manual test checklist.

## Recommended Approach

Use a fast unsigned Windows MVP.

This means:

- do not add a Windows code signing certificate yet;
- remove or disable any Windows signing command that blocks local unsigned builds;
- build the installer inside Windows VM;
- manually test core behavior before publishing the Windows artifact.

This is the simplest safe path because SmartScreen/code-signing work can be done later without changing the core app behavior.

## Files

- `src-tauri/tauri.conf.json` - Windows bundle settings.
- `README.md` - user/developer instructions for Windows build and install.
- `docs/DEVELOPMENT_NOTES.md` - project notes about the Windows MVP decision and checks.
- `docs/TECHNICAL_SPEC.md` - only if the unsigned Windows release decision needs to be recorded in the main spec.

## Manual Windows Test Checklist

Run these checks in Windows VM or on a Windows PC:

1. App launches.
2. System tray icon appears.
3. Main window opens from tray.
4. OpenAI API key can be entered and validated.
5. Microphone list loads.
6. Default microphone records audio.
7. Right Ctrl starts recording.
8. Right Ctrl stops recording.
9. Overlay appears during recording.
10. Transcription completes.
11. Text is copied to clipboard.
12. Text is pasted into Notepad with Ctrl+V automation.
13. Text can be pasted manually if auto-paste fails.
14. History records the dictation.
15. App exits from tray menu.

## Out Of Scope

- Windows code signing certificate.
- Removing Windows SmartScreen warnings.
- GitHub Actions Windows release automation.
- Secure storage migration to Windows Credential Manager.
- Major UI redesign.

## Future Version

After the unsigned Windows MVP works, the next scalable version should add:

- GitHub Actions Windows build;
- signed Windows installer;
- safer API key storage through Windows Credential Manager;
- release notes for Windows users.
