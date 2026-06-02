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
