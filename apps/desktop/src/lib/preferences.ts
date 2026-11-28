export const themes = ["system", "light", "dark"] as const;
export const locales = ["en", "fr"] as const;

export type Theme = (typeof themes)[number];
export type Locale = (typeof locales)[number];

export interface Preferences {
  theme: Theme;
  locale: Locale;
}

export const preferenceKey = "aether.preferences.v1";

export function defaultLocale(language: string): Locale {
  return language.toLowerCase().startsWith("fr") ? "fr" : "en";
}

export function parsePreferences(
  raw: string | null,
  language: string,
): Preferences {
  const defaults: Preferences = {
    theme: "system",
    locale: defaultLocale(language),
  };
  if (!raw) return defaults;
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return defaults;
    const candidate = value as Record<string, unknown>;
    return {
      theme: themes.includes(candidate.theme as Theme)
        ? (candidate.theme as Theme)
        : defaults.theme,
      locale: locales.includes(candidate.locale as Locale)
        ? (candidate.locale as Locale)
        : defaults.locale,
    };
  } catch {
    return defaults;
  }
}

export function resolveTheme(theme: Theme, systemDark: boolean) {
  return theme === "system" ? (systemDark ? "dark" : "light") : theme;
}
