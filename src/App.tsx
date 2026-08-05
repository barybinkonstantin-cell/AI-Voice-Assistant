import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { AppSettings, HistoryEntry, MicrophoneDevice, WhisperModelStatus } from "./types";
import logoUrl from "./assets/logo.png";
import { ProviderSelector } from "./components/ProviderSelector";
import { WhisperModelSettings } from "./components/WhisperModelSettings";

type View = "onboarding" | "history" | "settings";
type OnboardingPath = "local" | "openai";

const APP_NAME = "Голосовая клавиатура";
const isMac = navigator.userAgent.includes("Mac");
const modKey = isMac ? "⌘" : "Ctrl";

const defaultHotkey = isMac ? "Правый ⌘" : "Правый Ctrl";

const OPENAI_MODELS = [
  { value: "gpt-4o-transcribe", label: "gpt-4o-transcribe ($0.006 / мин)" },
  { value: "gpt-4o-mini-transcribe", label: "gpt-4o-mini-transcribe ($0.003 / мин)" },
];

const PROCESSING_MODES = [
  { value: "as_spoken", label: "Как сказано" },
  { value: "punctuation", label: "Исправить пунктуацию" },
  { value: "business", label: "Деловой текст" },
] as const;

const fieldStyle = {
  background: "var(--card)",
  border: "1px solid var(--border)",
  color: "var(--text)",
};

function activeApiKey(settings: AppSettings): string {
  return settings.api_key;
}

function canTestConnection(settings: AppSettings): boolean {
  return Boolean(settings.api_key.trim() && settings.model.trim());
}

function ConnectionSettings({
  settings,
  onChange,
  onTest,
  apiKeyStatus,
  apiKeyError,
  primaryTestButton,
}: {
  settings: AppSettings;
  onChange: (patch: Partial<AppSettings>) => void;
  onTest: () => void;
  apiKeyStatus: "untested" | "testing" | "ok" | "error";
  apiKeyError: string | null;
  primaryTestButton?: boolean;
}) {
  const key = activeApiKey(settings);
  const testable = canTestConnection(settings);

  return (
    <div className="space-y-3">
      <div>
        <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Ключ OpenAI API</label>
        <input
          type="password"
          value={key}
          onChange={(e) => onChange({ api_key: e.target.value })}
          placeholder="sk-proj-..."
          className="w-full px-3 py-2 rounded-lg text-sm outline-none"
          style={fieldStyle}
        />
      </div>

      <div>
        <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Модель</label>
        <select
          value={settings.model}
          onChange={(e) => onChange({ model: e.target.value })}
          className="w-full px-3 py-2 rounded-lg text-sm outline-none"
          style={fieldStyle}
        >
          {OPENAI_MODELS.map((model) => (
            <option key={model.value} value={model.value}>
              {model.label}
            </option>
          ))}
        </select>
      </div>

      <button
        onClick={onTest}
        disabled={!testable || apiKeyStatus === "testing"}
        className={`w-full px-3 rounded-lg font-medium ${primaryTestButton ? "py-2 text-sm" : "py-1.5 text-xs"}`}
        style={{
          background: apiKeyStatus === "ok" ? "#34c75920" : primaryTestButton ? "var(--accent)" : "var(--border)",
          color: apiKeyStatus === "ok" ? "#34c759" : primaryTestButton ? "white" : "var(--text)",
          cursor: !testable || apiKeyStatus === "testing" ? "not-allowed" : "pointer",
          opacity: !testable || apiKeyStatus === "testing" ? 0.5 : 1,
        }}
      >
        {apiKeyStatus === "testing" ? "Проверяем..." : apiKeyStatus === "ok" ? "Подключено" : "Проверить подключение"}
      </button>
      {apiKeyStatus === "error" && apiKeyError && (
        <p className="text-xs" style={{ color: "#ff453a" }}>{apiKeyError}</p>
      )}
    </div>
  );
}

function ProcessingModeSelect({
  settings,
  onChange,
  disabled = false,
}: {
  settings: AppSettings;
  onChange: (processingMode: AppSettings["processing_mode"]) => void;
  disabled?: boolean;
}) {
  const localMode = disabled;
  return (
    <div>
      <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Режим текста</label>
      <select
        value={localMode ? "as_spoken" : settings.processing_mode}
        onChange={(e) => onChange(e.target.value as AppSettings["processing_mode"])}
        disabled={disabled}
        className="w-full px-3 py-2 rounded-lg text-sm outline-none"
        style={{ ...fieldStyle, opacity: disabled ? 0.6 : 1, cursor: disabled ? "not-allowed" : "pointer" }}
      >
        {PROCESSING_MODES.map((mode) => (
          <option key={mode.value} value={mode.value}>
            {mode.label}
          </option>
        ))}
      </select>
      {localMode && <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>Расширенная обработка доступна только при распознавании через API.</p>}
    </div>
  );
}

function MicrophoneSelect({
  settings,
  microphones,
  microphonesError,
  onChange,
}: {
  settings: AppSettings;
  microphones: MicrophoneDevice[];
  microphonesError: string | null;
  onChange: (selectedMicrophone: string | null) => void;
}) {
  return (
    <div>
      <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Микрофон</label>
      <select
        value={settings.selected_microphone ?? ""}
        onChange={(e) => onChange(e.target.value || null)}
        className="w-full px-3 py-2 rounded-lg text-sm outline-none"
        style={fieldStyle}
      >
        <option value="">Системный микрофон по умолчанию</option>
        {microphones.map((mic) => (
          <option key={mic.id} value={mic.id}>
            {mic.name}{mic.is_default ? " (по умолчанию)" : ""}
          </option>
        ))}
      </select>
      {microphonesError && (
        <p className="text-xs mt-1" style={{ color: "#ff453a" }}>{microphonesError}</p>
      )}
    </div>
  );
}

function displayShortcut(s: string): string {
  if (!s) return defaultHotkey;
  const labels: Record<string, string> = {
    CmdOrCtrl: modKey,
    Cmd: "⌘",
    Ctrl: "Ctrl",
    Shift: "⇧",
    Alt: isMac ? "⌥" : "Alt",
    Space: "Пробел",
    Tab: "Tab",
    Enter: "Ввод",
    Escape: "Esc",
    Backspace: "Backspace",
    Delete: "Удалить",
    Up: "↑",
    Down: "↓",
    Left: "←",
    Right: "→",
    Home: "Home",
    End: "End",
    PageUp: "Page Up",
    PageDown: "Page Down",
  };
  return s.split("+").map((part) => labels[part] ?? part).join(" ");
}

/** Map KeyboardEvent.code to Tauri shortcut key name */
function codeToTauriKey(code: string): string | null {
  if (code.startsWith("Key") && code.length === 4) return code.charAt(3);
  if (code.startsWith("Digit") && code.length === 6) return code.charAt(5);
  if (/^F\d{1,2}$/.test(code)) return code;
  const map: Record<string, string> = {
    Space: "Space", Tab: "Tab", Enter: "Enter", Escape: "Escape",
    Backspace: "Backspace", Delete: "Delete",
    ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
    Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
    Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]",
    Backslash: "\\", Semicolon: ";", Quote: "'",
    Comma: ",", Period: ".", Slash: "/", Backquote: "`",
  };
  return map[code] ?? null;
}

function ShortcutInput({ shortcut, onCapture }: { shortcut: string; onCapture: (s: string) => void }) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pausedRef = useRef(false);

  useEffect(() => {
    return () => {
      if (pausedRef.current) {
        invoke("resume_shortcut");
        pausedRef.current = false;
      }
    };
  }, []);

  const handleClick = async () => {
    if (recording) return;
    if (!pausedRef.current) {
      pausedRef.current = true;
      await invoke("pause_shortcut");
    }
    setRecording(true);
    setError(null);
  };

  const handleBlur = async () => {
    setRecording(false);
    if (pausedRef.current) {
      pausedRef.current = false;
      await invoke("resume_shortcut");
    }
  };

  const handleKeyDown = async (e: React.KeyboardEvent) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
    if (!e.metaKey && !e.ctrlKey && !e.altKey) {
      setError("Сочетание должно включать Cmd, Ctrl или Alt");
      return;
    }
    const mainKey = codeToTauriKey(e.code);
    if (!mainKey) return;
    const parts: string[] = [];
    if (e.metaKey || e.ctrlKey) parts.push("CmdOrCtrl");
    if (e.shiftKey) parts.push("Shift");
    if (e.altKey) parts.push("Alt");
    parts.push(mainKey);
    setError(null);
    setRecording(false);
    onCapture(parts.join("+"));
    if (pausedRef.current) {
      pausedRef.current = false;
      await invoke("resume_shortcut");
    }
  };

  return (
    <div>
      <div
        tabIndex={0}
        className="w-full px-3 py-2 rounded-lg text-sm outline-none text-center"
        style={{
          background: "var(--card)",
          border: recording ? "1px solid var(--accent)" : error ? "1px solid #ff453a" : "1px solid var(--border)",
          color: "var(--text)",
          cursor: "pointer",
        }}
        onClick={handleClick}
        onBlur={handleBlur}
        onKeyDown={handleKeyDown}
      >
        {recording ? (
          <span style={{ color: "var(--accent)" }}>Нажмите сочетание клавиш...</span>
        ) : (
          displayShortcut(shortcut)
        )}
      </div>
      {error && (
        <p className="text-xs mt-1" style={{ color: "#ff453a" }}>{error}</p>
      )}
    </div>
  );
}

function App() {
  const [view, setView] = useState<View>("history");
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [expandedId, setExpandedId] = useState<number | null>(null);
  const [copied, setCopied] = useState<number | null>(null);
  const [microphoneOk, setMicrophoneOk] = useState(false);
  const [microphones, setMicrophones] = useState<MicrophoneDevice[]>([]);
  const [microphonesError, setMicrophonesError] = useState<string | null>(null);
  const [accessibilityOk, setAccessibilityOk] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [pasteFallbackMsg, setPasteFallbackMsg] = useState<string | null>(null);
  const [fallbackMsg, setFallbackMsg] = useState<string | null>(null);
  const [retryingId, setRetryingId] = useState<number | null>(null);
  const fallbackTimerRef = useRef<number | null>(null);
  const [apiKeyStatus, setApiKeyStatus] = useState<"untested" | "testing" | "ok" | "error">("untested");
  const [apiKeyError, setApiKeyError] = useState<string | null>(null);
  const [whisperModels, setWhisperModels] = useState<WhisperModelStatus[]>([]);
  const [onboardingPath, setOnboardingPath] = useState<OnboardingPath>("openai");

  const loadHistory = useCallback(async () => {
    const entries = await invoke<HistoryEntry[]>("get_history");
    setHistory(entries);
  }, []);

  const loadSettings = useCallback(async () => {
    const s = await invoke<AppSettings>("get_settings");
    setSettings(s);
    if (!s.onboarding_completed) {
      setOnboardingPath(s.transcription_provider);
      setView("onboarding");
    }
  }, []);

  const loadMicrophones = useCallback(async () => {
    try {
      const devices = await invoke<MicrophoneDevice[]>("list_microphones");
      setMicrophones(devices);
      setMicrophonesError(null);
    } catch (error) {
      setMicrophonesError(String(error));
    }
  }, []);

  const loadWhisperModels = useCallback(async () => {
    const models = await invoke<WhisperModelStatus[]>("get_whisper_models");
    setWhisperModels(models);
  }, []);

  const checkPermissions = useCallback(async () => {
    const [mic, acc] = await Promise.all([
      invoke<boolean>("check_microphone"),
      invoke<boolean>("check_accessibility"),
    ]);
    setMicrophoneOk(mic);
    setAccessibilityOk(acc);
  }, []);

  const waitForPermission = useCallback(
    async (
      command: "check_microphone" | "check_accessibility",
      setter: (value: boolean) => void,
      attempts = 15,
    ) => {
      for (let attempt = 0; attempt < attempts; attempt += 1) {
        const ok = await invoke<boolean>(command);
        setter(ok);
        if (ok) return true;
        if (attempt < attempts - 1) {
          await new Promise((resolve) => setTimeout(resolve, 1000));
        }
      }
      return false;
    },
    [],
  );

  useEffect(() => {
    loadHistory();
    loadSettings();
    loadMicrophones();
    loadWhisperModels().catch((error) => console.error("Failed to load Whisper models:", error));
    checkPermissions();
    const unlisten1 = listen("history-updated", () => loadHistory());
    const unlisten2 = listen<string>("transcription-error", (e) => {
      setErrorMsg(e.payload);
      setTimeout(() => setErrorMsg(null), 5000);
    });
    const unlistenPasteFailed = listen("paste-failed", () => {
      setPasteFallbackMsg("Текст скопирован в буфер обмена. Вставьте его вручную.");
      setTimeout(() => setPasteFallbackMsg(null), 5000);
    });
    const unlistenFallbackUsed = listen<string>("local-fallback-used", () => {
      if (fallbackTimerRef.current !== null) clearTimeout(fallbackTimerRef.current);
      setFallbackMsg("API был недоступен — текст распознан локально");
      fallbackTimerRef.current = window.setTimeout(() => {
        setFallbackMsg(null);
        fallbackTimerRef.current = null;
      }, 5000);
    });
    return () => {
      unlisten1.then((f) => f());
      unlisten2.then((f) => f());
      unlistenPasteFailed.then((f) => f());
      unlistenFallbackUsed.then((f) => f());
      if (fallbackTimerRef.current !== null) clearTimeout(fallbackTimerRef.current);
    };
  }, [loadHistory, loadSettings, loadMicrophones, loadWhisperModels, checkPermissions]);

  // Poll permissions only until all granted
  useEffect(() => {
    if (microphoneOk && accessibilityOk) return;
    const permInterval = setInterval(checkPermissions, 2000);
    return () => clearInterval(permInterval);
  }, [microphoneOk, accessibilityOk, checkPermissions]);

  useEffect(() => {
    if (!accessibilityOk) return;
    invoke("initialize_enigo").catch((error) => {
      console.error("Failed to initialize auto-paste:", error);
    });
  }, [accessibilityOk]);

  const handleEnableMicrophone = useCallback(async () => {
    await invoke("request_microphone");
    await waitForPermission("check_microphone", setMicrophoneOk);
  }, [waitForPermission]);

  const handleEnableAccessibility = useCallback(async () => {
    await invoke("request_accessibility");
    await waitForPermission("check_accessibility", setAccessibilityOk);
  }, [waitForPermission]);

  const copyText = async (text: string, id: number) => {
    await writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(null), 1500);
  };

  const deleteEntry = async (id: number) => {
    await invoke("delete_history_entry", { id });
    setHistory((h) => h.filter((e) => e.id !== id));
  };

  const retryEntry = async (id: number) => {
    setRetryingId(id);
    try {
      await invoke("retry_transcription", { id });
    } catch (error) {
      setErrorMsg(String(error));
    } finally {
      await loadHistory();
      setRetryingId(null);
    }
  };

  const saveSettings = async () => {
    if (!settings) return;
    await invoke("save_settings", { settings });
  };

  const updateConnectionSettings = (patch: Partial<AppSettings>) => {
    setSettings((current) => current ? { ...current, ...patch } : current);
    setApiKeyStatus("untested");
    setApiKeyError(null);
  };

  const testConnection = async () => {
    if (!settings || !canTestConnection(settings)) return;
    setApiKeyStatus("testing");
    setApiKeyError(null);
    try {
      await invoke("validate_api_key", { settings });
      setApiKeyStatus("ok");
    } catch (e) {
      setApiKeyStatus("error");
      setApiKeyError(String(e));
    }
  };

  const formatTime = (ts: number) => {
    const d = new Date(ts * 1000);
    const now = new Date();
    if (d.toDateString() === now.toDateString()) {
      return d.toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" });
    }
    return d.toLocaleDateString("ru-RU", { month: "short", day: "numeric" }) +
      " " + d.toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" });
  };

  const formatDuration = (ms: number | null) => {
    if (!ms) return "";
    const secs = Math.round(ms / 1000);
    if (secs < 60) return `${secs} с`;
    const mins = Math.floor(secs / 60);
    const remainSecs = secs % 60;
    return `${mins} мин ${remainSecs} с`;
  };

  const IconBtn = ({ onClick, title, children, accent }: { onClick: () => void; title: string; children: React.ReactNode; accent?: boolean }) => (
    <button
      onClick={onClick}
      title={title}
      className="p-1.5 rounded-md"
      style={{
        background: accent ? "var(--accent)" : "transparent",
        color: accent ? "white" : "var(--text-secondary)",
        lineHeight: 0,
      }}
    >
      {children}
    </button>
  );

  // Onboarding
  if (view === "onboarding" && settings) {
    const models = whisperModels;
    const providerReady = settings.transcription_provider === "local"
      ? models.some(m => m.installed && m.active)
      : apiKeyStatus === "ok";
    const canProceed = providerReady && microphoneOk && (isMac ? accessibilityOk : true);
    const microphoneSelectionStep = isMac ? 4 : 3;
    const shortcutStep = isMac ? 5 : 4;
    const textModeStep = isMac ? 6 : 5;
    return (
      <div className="p-6 max-w-md mx-auto">
        <div className="flex flex-col items-center mb-6">
          <div className="flex items-center gap-2 mb-1">
            <img src={logoUrl} alt="" width={28} height={28} />
            <h1 className="text-xl font-semibold">{APP_NAME}</h1>
          </div>
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>Голосовой ввод текста без лишнего.</p>
        </div>

        <div className="space-y-5">
          {/* Step 1: Transcription path */}
          <div>
            <div className="flex items-center gap-2 mb-2">
              <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--accent)", color: "white" }}>1</span>
              <span className="text-sm font-medium">Способ распознавания</span>
            </div>
            <div className="provider-selector" role="group" aria-label="Способ распознавания">
              <button
                type="button"
                className={`provider-selector__button ${onboardingPath === "local" ? "provider-selector__button--active" : ""}`}
                onClick={() => {
                  setOnboardingPath("local");
                  setApiKeyStatus("untested");
                }}
              >
                Работать локально
              </button>
              <button
                type="button"
                className={`provider-selector__button ${onboardingPath === "openai" ? "provider-selector__button--active" : ""}`}
                onClick={() => {
                  setOnboardingPath("openai");
                  setSettings({ ...settings, transcription_provider: "openai" });
                }}
              >
                Подключить OpenAI API
              </button>
            </div>
            <div className="mt-3">
              {onboardingPath === "local" ? (
                <WhisperModelSettings
                  models={whisperModels}
                  activeModel={settings.local_model}
                  onModelsChange={setWhisperModels}
                  onSelect={(local_model) => {
                    setWhisperModels((current) => current.map((model) => ({
                      ...model,
                      active: model.id === local_model,
                    })));
                    setSettings({
                      ...settings,
                      local_model,
                      transcription_provider: "local",
                      processing_mode: "as_spoken",
                    });
                  }}
                  onFallbackToOpenAi={async () => {
                    const nextSettings = { ...settings, transcription_provider: "openai" as const, local_model: null };
                    await invoke("save_settings", { settings: nextSettings });
                    setSettings(nextSettings);
                    setOnboardingPath("openai");
                  }}
                />
              ) : (
                <ConnectionSettings
                  settings={settings}
                  onChange={updateConnectionSettings}
                  onTest={testConnection}
                  apiKeyStatus={apiKeyStatus}
                  apiKeyError={apiKeyError}
                  primaryTestButton
                />
              )}
            </div>
          </div>

          {/* Step 2: Microphone permission */}
          <div>
            <div className="flex items-center gap-2 mb-2">
              <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--accent)", color: "white" }}>2</span>
              <span className="text-sm font-medium">Микрофон</span>
              {microphoneOk && <span style={{ color: "#34c759" }}>&#10003;</span>}
            </div>
            {microphoneOk ? (
              <div className="px-3 py-2 rounded-lg text-sm" style={{ background: "var(--card)", border: "1px solid var(--border)", color: "#34c759" }}>Включено</div>
            ) : (
              <button
                onClick={handleEnableMicrophone}
                className="w-full px-3 py-2 rounded-lg text-sm font-medium"
                style={{ background: "var(--accent)", color: "white" }}
              >
                Разрешить микрофон
              </button>
            )}
            <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>Нужно для записи голоса.</p>
          </div>

          {isMac && (
            <div>
              <div className="flex items-center gap-2 mb-2">
                <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--accent)", color: "white" }}>3</span>
                <span className="text-sm font-medium">Авто-вставка и горячая клавиша</span>
                {accessibilityOk && <span style={{ color: "#34c759" }}>&#10003;</span>}
              </div>
              {accessibilityOk ? (
                <div className="px-3 py-2 rounded-lg text-sm" style={{ background: "var(--card)", border: "1px solid var(--border)", color: "#34c759" }}>Включено</div>
              ) : (
                <button
                  onClick={handleEnableAccessibility}
                  className="w-full px-3 py-2 rounded-lg text-sm font-medium"
                  style={{ background: "var(--accent)", color: "white" }}
                >
                  Включить авто-вставку и горячую клавишу
                </button>
              )}
              <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>
                macOS попросит «Универсальный доступ», чтобы приложение работало поверх других программ и вставляло готовый текст. Оно не читает экран, пароли или сообщения.
              </p>
            </div>
          )}

          {/* Step 4: Microphone selection */}
          <div>
            <div className="flex items-center gap-2 mb-2">
              <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--border)", color: "var(--text-secondary)" }}>{microphoneSelectionStep}</span>
              <span className="text-sm font-medium">Выбор микрофона</span>
            </div>
            <MicrophoneSelect
              settings={settings}
              microphones={microphones}
              microphonesError={microphonesError}
              onChange={(selectedMicrophone) =>
                setSettings({ ...settings, selected_microphone: selectedMicrophone })
              }
            />
          </div>

          {/* Step 5: Shortcut */}
          <div>
            <div className="flex items-center gap-2 mb-2">
              <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--border)", color: "var(--text-secondary)" }}>{shortcutStep}</span>
              <span className="text-sm font-medium">Горячая клавиша</span>
            </div>
            <p className="text-xs mb-1.5" style={{ color: "var(--text-secondary)" }}>
              По умолчанию: {defaultHotkey}. Нажмите, чтобы начать запись, и нажмите ещё раз, чтобы остановить. Escape отменяет запись.
            </p>
            <ShortcutInput shortcut={settings.shortcut} onCapture={(s) => setSettings({ ...settings, shortcut: s })} />
            <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>При желании задайте своё сочетание клавиш.</p>
          </div>

          {/* Step 6: Text mode */}
          <div>
            <div className="flex items-center gap-2 mb-2">
              <span className="text-xs font-medium px-2 py-0.5 rounded-full" style={{ background: "var(--border)", color: "var(--text-secondary)" }}>{textModeStep}</span>
              <span className="text-sm font-medium">Режим текста</span>
            </div>
            <ProcessingModeSelect
              settings={settings}
              onChange={(processingMode) =>
                setSettings({ ...settings, processing_mode: processingMode })
              }
            />
          </div>
        </div>

        <button
          onClick={async () => {
            const nextSettings = { ...settings, onboarding_completed: true };
            await invoke("save_settings", { settings: nextSettings });
            setSettings(nextSettings);
            setView("history");
          }}
          disabled={!canProceed}
          className="w-full mt-6 py-2.5 rounded-lg text-sm font-medium"
          style={{
            background: canProceed ? "var(--accent)" : "var(--border)",
            color: canProceed ? "white" : "var(--text-secondary)",
            cursor: canProceed ? "pointer" : "not-allowed",
          }}
        >
          Начать пользоваться
        </button>
      </div>
    );
  }

  // Settings
  if (view === "settings" && settings) {
    const localAvailable = whisperModels.some((model) => model.installed && model.supported);
    return (
      <div className="p-4 max-w-md mx-auto">
        <div className="flex items-center justify-between mb-4">
          <h1 className="text-lg font-semibold">Настройки</h1>
          <button onClick={() => { saveSettings(); setView("history"); }} className="text-sm" style={{ color: "var(--accent)" }}>Готово</button>
        </div>
        <div className="space-y-4">
          <ProviderSelector
            value={settings.transcription_provider}
            localAvailable={localAvailable}
            onChange={(transcription_provider) => setSettings({
              ...settings,
              transcription_provider,
              processing_mode: transcription_provider === "local" ? "as_spoken" : settings.processing_mode,
            })}
          />
          {settings.transcription_provider === "local" || !localAvailable ? (
            <WhisperModelSettings
              models={whisperModels}
              activeModel={settings.local_model}
              onModelsChange={setWhisperModels}
              onSelect={(local_model) => {
                setWhisperModels((current) => current.map((model) => ({
                  ...model,
                  active: model.id === local_model,
                })));
                setSettings({
                  ...settings,
                  local_model,
                  transcription_provider: "local",
                  processing_mode: "as_spoken",
                });
              }}
              onFallbackToOpenAi={async () => {
                const nextSettings = { ...settings, transcription_provider: "openai" as const, local_model: null };
                await invoke("save_settings", { settings: nextSettings });
                setSettings(nextSettings);
              }}
            />
          ) : (
          <div>
            <div className="text-xs font-medium mb-2" style={{ color: "var(--text-secondary)" }}>Ключ OpenAI API</div>
            <ConnectionSettings
              settings={settings}
              onChange={updateConnectionSettings}
              onTest={testConnection}
              apiKeyStatus={apiKeyStatus}
              apiKeyError={apiKeyError}
            />
          </div>
          )}
          <MicrophoneSelect
            settings={settings}
            microphones={microphones}
            microphonesError={microphonesError}
            onChange={(selectedMicrophone) =>
              setSettings({ ...settings, selected_microphone: selectedMicrophone })
            }
          />
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Горячая клавиша</label>
            <p className="text-xs mb-1.5" style={{ color: "var(--text-secondary)" }}>
              По умолчанию: {defaultHotkey}
            </p>
            <ShortcutInput shortcut={settings.shortcut} onCapture={(s) => setSettings({ ...settings, shortcut: s })} />
            {settings.shortcut && (
              <button
                onClick={() => setSettings({ ...settings, shortcut: "" })}
                className="text-xs mt-1"
                style={{ color: "var(--accent)" }}
              >
                Вернуть по умолчанию
              </button>
            )}
          </div>
          <ProcessingModeSelect
            settings={settings}
            disabled={settings.transcription_provider === "local"}
            onChange={(processingMode) =>
              setSettings({ ...settings, processing_mode: processingMode })
            }
          />
          <div>
            <div className="flex items-center justify-between">
              <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>Звуковые эффекты</label>
              <button
                onClick={() => setSettings({ ...settings, sound_enabled: !settings.sound_enabled })}
                className="relative w-10 h-5 rounded-full transition-colors"
                style={{ background: settings.sound_enabled ? "var(--accent)" : "var(--border)" }}
              >
                <span
                  className="absolute top-0.5 w-4 h-4 rounded-full bg-white transition-transform"
                  style={{ left: settings.sound_enabled ? "calc(100% - 18px)" : "2px" }}
                />
              </button>
            </div>
          </div>
          <div>
            <label className="block text-xs mb-1" style={{ color: "var(--text-secondary)" }}>Разрешения</label>
            <div className="space-y-2">
              {microphoneOk ? (
                <div className="px-3 py-2 rounded-lg text-sm" style={{ background: "var(--card)", border: "1px solid var(--border)", color: "#34c759" }}>Микрофон включён</div>
              ) : (
                <button
                  onClick={handleEnableMicrophone}
                  className="w-full px-3 py-2 rounded-lg text-sm font-medium"
                  style={{ background: "var(--accent)", color: "white" }}
                >
                  Включить микрофон
                </button>
              )}
              {isMac && (accessibilityOk ? (
                <div className="px-3 py-2 rounded-lg text-sm" style={{ background: "var(--card)", border: "1px solid var(--border)", color: "#34c759" }}>Авто-вставка и горячая клавиша включены</div>
              ) : (
                <button onClick={handleEnableAccessibility} className="w-full px-3 py-2 rounded-lg text-sm font-medium" style={{ background: "var(--accent)", color: "white" }}>
                  Включить авто-вставку и горячую клавишу
                </button>
              ))}
            </div>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 pt-2 text-xs" style={{ color: "var(--text-secondary)", opacity: 0.65 }}>
            <span>v{__APP_VERSION__.replace(/\.0$/, "")}</span>
            <span>
              Разработчик: Константин Барыбин · {" "}
              <button
                type="button"
                onClick={() => void openUrl("https://t.me/BKAStudio")}
                style={{ color: "var(--accent)" }}
              >
                Telegram
              </button>
            </span>
          </div>
        </div>
      </div>
    );
  }

  // History
  return (
    <div className="flex flex-col h-screen max-w-md mx-auto">
      <div className="flex items-center justify-between p-4 pb-2" style={{ background: "var(--bg)" }}>
        <div className="flex items-center gap-2">
          <img src={logoUrl} alt="" width={24} height={24} />
          <h1 className="text-lg font-semibold">{APP_NAME}</h1>
        </div>
        <button
          onClick={() => setView("settings")}
          className="settings-button"
          title="Настройки"
          aria-label="Открыть настройки"
          style={{ color: "var(--text-secondary)" }}
        >
          &#9881;
        </button>
      </div>

      <div className="flex-1 overflow-y-auto px-4 pb-4 pt-2">
      {errorMsg && (
        <div className="mb-3 px-3 py-2 rounded-lg text-xs" style={{ background: "#ff453a20", border: "1px solid #ff453a40", color: "#ff453a" }}>
          Ошибка распознавания: {errorMsg}
        </div>
      )}
      {pasteFallbackMsg && (
        <div className="mb-3 px-3 py-2 rounded-lg text-xs" style={{ background: "#34c75920", border: "1px solid #34c75940", color: "#34c759" }}>
          {pasteFallbackMsg}
        </div>
      )}
      {fallbackMsg && (
        <div className="mb-3 px-3 py-2 rounded-lg text-xs" style={{ background: "#34c75920", border: "1px solid #34c75940", color: "#34c759" }}>
          {fallbackMsg}
        </div>
      )}

      {history.length === 0 ? (
        <p className="text-center py-8 text-sm" style={{ color: "var(--text-secondary)" }}>
          История пока пустая.
          <br />
          Нажмите {displayShortcut(settings?.shortcut || "CmdOrCtrl+Shift+Space")}, чтобы начать.
          <br />
          <span className="text-xs">Нажмите ещё раз, чтобы остановить. Escape отменяет запись.</span>
        </p>
      ) : (
        <div className="space-y-2">
          {history.map((entry) => {
            const isFailed = entry.status === "failed";
            return (
            <div key={entry.id} className="rounded-lg p-3" style={{ background: "var(--card)", border: isFailed ? "1px solid #ff453a40" : "1px solid var(--border)" }}>
              {isFailed ? (
                <div className="text-xs" style={{ color: "#ff453a" }}>
                  Ошибка: {entry.text.slice(8, -1)}
                </div>
              ) : (
              <div
                className="text-sm cursor-pointer"
                onClick={() => setExpandedId(expandedId === entry.id ? null : entry.id)}
                style={{ userSelect: "text" }}
              >
                {expandedId === entry.id
                  ? entry.text
                  : entry.text.length > 100
                    ? entry.text.slice(0, 100) + "..."
                    : entry.text}
              </div>
              )}
              <div className="flex items-center justify-between mt-2">
                <div className="flex items-center gap-2">
                  {entry.duration_ms ? (
                    <span className="text-xs font-medium px-1.5 py-0.5 rounded" style={{ background: "var(--border)", color: "var(--text)" }}>
                      {formatDuration(entry.duration_ms)}
                    </span>
                  ) : null}
                  <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
                    {formatTime(entry.timestamp)}
                  </span>
                </div>
                <div className="flex gap-0.5">
                  {isFailed && entry.can_retry && (
                    <button
                      onClick={() => retryEntry(entry.id)}
                      disabled={retryingId === entry.id}
                      className="px-2 py-1 rounded-md text-xs"
                      style={{
                        color: "var(--accent)",
                        background: "transparent",
                        opacity: retryingId === entry.id ? 0.6 : 1,
                        cursor: retryingId === entry.id ? "not-allowed" : "pointer",
                      }}
                    >
                      {retryingId === entry.id ? "Повторяю…" : "Повторить"}
                    </button>
                  )}
                  {!isFailed && (
                  <IconBtn onClick={() => copyText(entry.text, entry.id)} title="Копировать" accent={copied === entry.id}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <rect x="9" y="9" width="13" height="13" rx="2" />
                      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
                    </svg>
                  </IconBtn>
                  )}
                  <IconBtn onClick={() => deleteEntry(entry.id)} title="Удалить">
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <polyline points="3 6 5 6 21 6" />
                      <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
                    </svg>
                  </IconBtn>
                </div>
              </div>
            </div>
          );
          })}
        </div>
      )}
      </div>
    </div>
  );
}

export default App;
