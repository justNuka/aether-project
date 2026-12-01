import { useCallback, useEffect, useState } from "react";
import { DesktopDiagnostics } from "@/components/desktop-diagnostics";
import { DockManager } from "@/components/dock-manager";
import { WidgetManager } from "@/components/widget-manager";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { messages } from "@/lib/i18n";
import { getFoundationStatus, type FoundationStatus } from "@/lib/native";
import {
  locales,
  parsePreferences,
  preferenceKey,
  resolveTheme,
  themes,
} from "@/lib/preferences";

type NativeState =
  | { kind: "loading" }
  | { kind: "connected"; status: FoundationStatus }
  | { kind: "unavailable" };

function readPreferences() {
  try {
    return parsePreferences(localStorage.getItem(preferenceKey), navigator.language);
  } catch {
    return parsePreferences(null, navigator.language);
  }
}

function Mark() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 40 40"
      className="size-10 shrink-0 rounded-xl bg-[#18152c] p-2 text-[#b7a4ff]"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M6 32 20 5 34 32M13 20h14M15 32l5-9 5 9" />
    </svg>
  );
}

export function App() {
  const [preferences, setPreferences] = useState(readPreferences);
  const [systemDark, setSystemDark] = useState(
    () => matchMedia("(prefers-color-scheme: dark)").matches,
  );
  const [native, setNative] = useState<NativeState>({ kind: "loading" });
  const t = messages[preferences.locale];

  useEffect(() => {
    const query = matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  useEffect(() => {
    const resolved = resolveTheme(preferences.theme, systemDark);
    document.documentElement.classList.toggle("dark", resolved === "dark");
    document.documentElement.lang = preferences.locale;
    document.documentElement.style.colorScheme = resolved;
    try {
      localStorage.setItem(preferenceKey, JSON.stringify(preferences));
    } catch {
      // The settings remain usable if local storage is unavailable.
    }
  }, [preferences, systemDark]);

  const refresh = useCallback(async () => {
    setNative({ kind: "loading" });
    try {
      const status = await getFoundationStatus();
      setNative({ kind: "connected", status });
    } catch {
      setNative({ kind: "unavailable" });
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const status = native.kind === "connected" ? native.status : null;

  return (
    <div className="mx-auto min-h-screen max-w-5xl px-6 py-8 sm:px-10">
      <header className="mb-9 flex items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <Mark />
          <div>
            <p className="text-sm font-semibold">{t.appName}</p>
            <p className="text-xs text-muted-foreground">{t.settings}</p>
          </div>
        </div>
        <span className="rounded-full border border-border px-3 py-1 text-xs text-muted-foreground">
          {t.foundation} · {status?.version ?? "0.3.0"}
        </span>
      </header>

      <main className="space-y-6">
        <div className="relative overflow-hidden rounded-3xl border border-border bg-card p-7 sm:p-9">
          <div className="pointer-events-none absolute -right-12 -top-28 size-72 rounded-full bg-primary/15 blur-3xl" />
          <div className="relative max-w-xl">
            <p className="mb-3 text-xs font-semibold uppercase tracking-[0.2em] text-primary">
              {t.foundation}
            </p>
            <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">
              {t.intro}
            </h1>
            <p className="mt-3 text-sm leading-relaxed text-muted-foreground">
              {t.subtitle}
            </p>
          </div>
        </div>

        <div className="grid gap-4 md:grid-cols-2">
          <Card aria-labelledby="appearance-heading">
            <h2 id="appearance-heading" className="font-semibold">
              {t.appearance}
            </h2>
            <p className="mt-1 text-sm text-muted-foreground">{t.appearanceHelp}</p>
            <div className="mt-5 flex flex-wrap gap-2" role="group" aria-label={t.appearance}>
              {themes.map((theme) => (
                <Button
                  key={theme}
                  variant={preferences.theme === theme ? "default" : "outline"}
                  aria-pressed={preferences.theme === theme}
                  onClick={() => setPreferences((prev) => ({ ...prev, theme }))}
                >
                  {t[theme]}
                </Button>
              ))}
            </div>
          </Card>
          <Card aria-labelledby="language-heading">
            <h2 id="language-heading" className="font-semibold">
              {t.language}
            </h2>
            <p className="mt-1 text-sm text-muted-foreground">{t.languageHelp}</p>
            <div className="mt-5 flex gap-2" role="group" aria-label={t.language}>
              {locales.map((locale) => (
                <Button
                  key={locale}
                  variant={preferences.locale === locale ? "default" : "outline"}
                  aria-pressed={preferences.locale === locale}
                  lang={locale}
                  onClick={() => setPreferences((prev) => ({ ...prev, locale }))}
                >
                  {locale === "en" ? "English" : "Français"}
                </Button>
              ))}
            </div>
          </Card>
        </div>

        <Card aria-labelledby="native-heading">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h2 id="native-heading" className="font-semibold">
                {t.nativeStatus}
              </h2>
              <p className="mt-1 text-sm text-muted-foreground">{t.statusHelp}</p>
            </div>
            <Button
              variant="outline"
              disabled={native.kind === "loading"}
              onClick={() => void refresh()}
            >
              {t.refresh}
            </Button>
          </div>
          <p role="status" className="mt-4 flex items-center gap-2 text-sm">
            <span
              aria-hidden="true"
              className={`size-2 rounded-full ${native.kind === "connected" ? "bg-emerald-500" : "bg-muted-foreground"}`}
            />
            {native.kind === "connected"
              ? t.connected
              : native.kind === "loading"
                ? t.checking
                : t.preview}
          </p>
          <dl className="mt-5 grid grid-cols-2 gap-4 border-t border-border pt-4 sm:grid-cols-4">
            {[
              [t.version, status?.version ?? t.unknown],
              [t.platform, status?.platform ?? t.unknown],
              [t.shell, status ? (status.shellIntegration ? t.enabled : t.disabled) : t.unknown],
              [t.telemetry, status ? (status.telemetry ? t.enabled : t.disabled) : t.unknown],
            ].map(([label, value]) => (
              <div key={label}>
                <dt className="text-xs text-muted-foreground">{label}</dt>
                <dd className="mt-1 break-words text-sm font-medium">{value}</dd>
              </div>
            ))}
          </dl>
        </Card>

        <WidgetManager locale={preferences.locale} t={t} connected={native.kind === "connected"} />

        <DockManager locale={preferences.locale} connected={native.kind === "connected"} />

        <DesktopDiagnostics t={t} connected={native.kind === "connected"} />

        <section className="rounded-2xl border border-dashed border-border p-5">
          <h2 className="text-sm font-semibold">{t.roadmap}</h2>
          <p className="mt-1 text-sm text-muted-foreground">{t.roadmapHelp}</p>
        </section>
      </main>
      <footer className="mt-7 flex flex-wrap justify-between gap-2 text-xs text-muted-foreground">
        <span>{t.safety}</span>
        <span>{t.offline}</span>
      </footer>
    </div>
  );
}
