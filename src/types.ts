export type ProcessingMode = "as_spoken" | "punctuation" | "business";
export type TranscriptionProvider = "openai" | "local";
export type LocalModelId = "small" | "medium";

export interface WhisperModelStatus {
  id: LocalModelId;
  installed: boolean;
  active: boolean;
  downloaded_bytes: number;
  total_bytes: number;
  supported: boolean;
}

export interface ModelDownloadProgress {
  id: LocalModelId;
  downloaded_bytes: number;
  total_bytes: number;
}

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
  status: "success" | "failed";
  error_message: string | null;
  can_retry: boolean;
}

export interface AppSettings {
  api_key: string;
  model: string;
  transcription_provider: TranscriptionProvider;
  local_model: LocalModelId | null;
  onboarding_completed: boolean;
  selected_microphone: string | null;
  shortcut: string;
  processing_mode: ProcessingMode;
  sound_enabled: boolean;
  overlay_rx: number | null;
  overlay_ry: number | null;
}
