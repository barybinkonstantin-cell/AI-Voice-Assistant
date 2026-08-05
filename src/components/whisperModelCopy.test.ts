import { describe, expect, it } from "vitest";
import { MODEL_COPY } from "./whisperModelCopy";

describe("MODEL_COPY", () => {
  it("recommends Small and warns that Medium is slower on CPU", () => {
    expect(MODEL_COPY.small.title).toContain("рекомендуется");
    expect(MODEL_COPY.medium.title).toBe("Medium");
    expect(MODEL_COPY.medium.description).toContain("медленнее");
  });
});
