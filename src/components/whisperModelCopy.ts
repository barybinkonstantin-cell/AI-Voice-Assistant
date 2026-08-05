import type { LocalModelId } from "../types";

export const MODEL_COPY: Record<LocalModelId, { title: string; description: string }> = {
  small: {
    title: "Small · рекомендуется",
    description: "Быстрее и легче. Основной вариант для локальной диктовки на Windows. Около 466 МБ.",
  },
  medium: {
    title: "Medium",
    description: "Точнее распознаёт русскую и сложную речь, но на слабом компьютере может работать заметно медленнее. Около 1,5 ГБ.",
  },
};
