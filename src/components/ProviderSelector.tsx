import type { TranscriptionProvider } from "../types";

interface ProviderSelectorProps {
  value: TranscriptionProvider;
  localAvailable: boolean;
  onChange: (provider: TranscriptionProvider) => void;
}

export function ProviderSelector({ value, localAvailable, onChange }: ProviderSelectorProps) {
  return (
    <div>
      <div className="text-xs font-medium mb-2" style={{ color: "var(--text-secondary)" }}>
        Способ распознавания
      </div>
      <div className="provider-selector" role="group" aria-label="Способ распознавания">
        <button
          type="button"
          disabled={!localAvailable}
          className={`provider-selector__button ${value === "local" ? "provider-selector__button--active" : ""}`}
          onClick={() => onChange("local")}
        >
          Локально
        </button>
        <button
          type="button"
          className={`provider-selector__button ${value === "openai" ? "provider-selector__button--active" : ""}`}
          onClick={() => onChange("openai")}
        >
          OpenAI API
        </button>
      </div>
      {!localAvailable && (
        <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>
          Сначала скачайте модель
        </p>
      )}
    </div>
  );
}
