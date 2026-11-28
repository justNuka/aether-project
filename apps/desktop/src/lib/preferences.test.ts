import { describe, expect, it } from "vitest";
import { defaultLocale, parsePreferences, resolveTheme } from "./preferences";

describe("desktop preferences", () => {
  it("chooses French for French system locales", () => {
    expect(defaultLocale("fr-FR")).toBe("fr");
    expect(defaultLocale("de-DE")).toBe("en");
  });

  it("recovers from malformed or invalid persisted values", () => {
    expect(parsePreferences("{", "fr-FR")).toEqual({
      theme: "system",
      locale: "fr",
    });
    expect(parsePreferences('{"theme":"blue","locale":"en"}', "fr")).toEqual({
      theme: "system",
      locale: "en",
    });
    expect(parsePreferences("null", "en")).toEqual({
      theme: "system",
      locale: "en",
    });
  });

  it("restores valid settings", () => {
    expect(parsePreferences('{"theme":"dark","locale":"fr"}', "en")).toEqual({
      theme: "dark",
      locale: "fr",
    });
  });

  it("resolves system and explicit themes", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });
});
