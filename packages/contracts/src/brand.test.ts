import { describe, expect, it } from "vitest";
import { DEFAULT_BRAND } from "./brand.js";

describe("DEFAULT_BRAND", () => {
  it("matches project decisions and attribution", () => {
    expect(DEFAULT_BRAND.displayName).toBe("Dependency Radar");
    expect(DEFAULT_BRAND.namespace).toBe("philon-radar");
    expect(DEFAULT_BRAND.creator).toBe("Phil On");
    expect(DEFAULT_BRAND.creatorUrl).toBe("https://philon.net");
    expect(DEFAULT_BRAND.supportUrl).toBe("https://ko-fi.com/philon1988");
  });
});
