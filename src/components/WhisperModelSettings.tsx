import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { LocalModelId, ModelDownloadProgress, WhisperModelStatus } from "../types";

const MODEL_COPY: Record<LocalModelId, { title: string; description: string }> = {
  small: {
    title: "Small",
    description: "Быстрее и легче. Хорошее качество для обычной диктовки. Около 466 МБ.",
  },
  medium: {
    title: "Medium · рекомендуется",
    description: "Точнее распознаёт русскую и сложную речь. Требует больше памяти. Около 1,5 ГБ.",
  },
};

function formatMegabytes(bytes: number): string {
  const megabytes = bytes / 1_000_000;
  if (megabytes >= 1_000) return `${(megabytes / 1_000).toFixed(1).replace(".", ",")} ГБ`;
  return `${Math.round(megabytes)} МБ`;
}

interface WhisperModelSettingsProps {
  models: WhisperModelStatus[];
  activeModel: LocalModelId | null;
  onModelsChange: (models: WhisperModelStatus[]) => void;
  onSelect: (id: LocalModelId) => void;
  onFallbackToOpenAi: () => Promise<void>;
}

export function WhisperModelSettings({
  models,
  activeModel,
  onModelsChange,
  onSelect,
  onFallbackToOpenAi,
}: WhisperModelSettingsProps) {
  const [downloading, setDownloading] = useState<LocalModelId | null>(null);
  const [progress, setProgress] = useState<Partial<Record<LocalModelId, ModelDownloadProgress>>>({});
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [modelPendingRemoval, setModelPendingRemoval] = useState<WhisperModelStatus | null>(null);
  const [removing, setRemoving] = useState(false);

  const refreshModels = async () => {
    const nextModels = await invoke<WhisperModelStatus[]>("get_whisper_models");
    onModelsChange(nextModels);
    return nextModels;
  };

  useEffect(() => {
    refreshModels().catch((reason) => setError(String(reason)));
    const unlisten = listen<ModelDownloadProgress>("model-download-progress", ({ payload }) => {
      setProgress((current) => ({ ...current, [payload.id]: payload }));
    });
    return () => { unlisten.then((stop) => stop()); };
  }, []);

  const download = async (id: LocalModelId) => {
    setDownloading(id);
    setError(null);
    setNotice(null);
    try {
      await invoke("download_whisper_model", { id });
      const nextModels = await refreshModels();
      if (!activeModel) {
        const installed = nextModels.find((model) => model.id === id && model.installed);
        if (installed) onSelect(id);
      }
    } catch (reason) {
      setError(String(reason));
    } finally {
      setDownloading(null);
    }
  };

  const cancel = async (id: LocalModelId) => {
    try {
      await invoke("cancel_whisper_download", { id });
      setNotice("Загрузка остановлена. Позже её можно продолжить.");
    } catch (reason) {
      setError(String(reason));
    }
  };

  const remove = async (model: WhisperModelStatus) => {
    setError(null);
    setNotice(null);
    setRemoving(true);
    try {
      if (model.active) {
        const alternative = models.find((item) => item.installed && item.id !== model.id);
        if (alternative) {
          setNotice("Сначала выберите другую установленную модель.");
          return;
        }
        await onFallbackToOpenAi();
        setNotice("Локальная модель удалена. Локальное распознавание теперь недоступно.");
      }
      await invoke("delete_whisper_model", { id: model.id });
      await refreshModels();
      setNotice(`Модель ${MODEL_COPY[model.id].title} удалена.`);
      setModelPendingRemoval(null);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setRemoving(false);
    }
  };

  return (
    <div>
      <div className="text-xs font-medium mb-2" style={{ color: "var(--text-secondary)" }}>Локальные модели Whisper</div>
      <div className="space-y-2">
        {models.map((model) => {
          const currentProgress = progress[model.id];
          const downloadedBytes = currentProgress?.downloaded_bytes ?? model.downloaded_bytes;
          const totalBytes = currentProgress?.total_bytes ?? model.total_bytes;
          const percent = totalBytes ? Math.min(100, Math.round((downloadedBytes / totalBytes) * 100)) : 0;
          const isDownloading = downloading === model.id;
          const hasPartialDownload = !model.installed && downloadedBytes > 0;

          return (
            <div key={model.id} className="whisper-model-card">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="text-sm font-medium">{MODEL_COPY[model.id].title}</div>
                  <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>{MODEL_COPY[model.id].description}</p>
                </div>
                {model.active && <span className="whisper-model-card__active">Выбрана</span>}
              </div>
              {!model.supported && <p className="text-xs mt-2" style={{ color: "var(--text-secondary)" }}>Локальный Whisper не поддерживается на этом устройстве.</p>}
              {isDownloading && (
                <div className="mt-3">
                  <div className="whisper-model-card__progress"><span style={{ width: `${percent}%` }} /></div>
                  <p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>{percent}% · {formatMegabytes(downloadedBytes)} из {formatMegabytes(totalBytes)}</p>
                </div>
              )}
              <div className="flex gap-2 mt-3">
                {model.installed ? (
                  <>
                    {!model.active && <button type="button" className="whisper-model-card__button whisper-model-card__button--primary" onClick={() => onSelect(model.id)}>Выбрать</button>}
                    {modelPendingRemoval?.id === model.id ? (
                      <>
                        <button
                          type="button"
                          className="whisper-model-card__button whisper-model-card__button--danger"
                          disabled={removing}
                          onClick={() => remove(model)}
                        >
                          {removing ? "Удаляем..." : "Подтвердить удаление"}
                        </button>
                        <button
                          type="button"
                          className="whisper-model-card__button"
                          disabled={removing}
                          onClick={() => setModelPendingRemoval(null)}
                        >
                          Отмена
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        className="whisper-model-card__button"
                        onClick={() => setModelPendingRemoval(model)}
                      >
                        Удалить
                      </button>
                    )}
                  </>
                ) : isDownloading ? (
                  <button type="button" className="whisper-model-card__button" onClick={() => cancel(model.id)}>Отменить</button>
                ) : (
                  <button type="button" disabled={!model.supported} className="whisper-model-card__button whisper-model-card__button--primary" onClick={() => download(model.id)}>
                    {hasPartialDownload ? "Продолжить загрузку" : "Скачать"}
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
      {notice && <p className="text-xs mt-2" style={{ color: "var(--text-secondary)" }}>{notice}</p>}
      {error && <p className="text-xs mt-2" style={{ color: "#ff453a" }}>{error}</p>}
    </div>
  );
}
