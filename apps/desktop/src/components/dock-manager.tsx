import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { getDock, saveDock, type DockConfig, type DockItem, type DockSnapshot } from "@/lib/native";

const items: DockItem[] = ["explorer", "settings"];
const strings = {
  en: {
    title: "Custom dock",
    help: "Independent launcher. The Windows taskbar remains unchanged.",
    enable: "Enable dock",
    monitor: "Display",
    automatic: "Primary display (automatic)",
    opacity: "Opacity",
    shortcuts: "Shortcuts and order",
    explorer: "File Explorer",
    settings: "Windows Settings",
    moveUp: "Move earlier",
    moveDown: "Move later",
    save: "Save and apply",
    refresh: "Reload",
    active: "Dock created",
    inactive: "Dock inactive",
    error: "Dock operation failed. Reload or retry.",
    loading: "Loading dock…",
    unavailable: "Native host unavailable.",
    runtimeError: "Configuration saved, but the dock could not be displayed.",
    fallback: "Using fallback display",
  },
  fr: {
    title: "Dock personnalisé",
    help: "Lanceur indépendant. La barre des tâches Windows reste inchangée.",
    enable: "Activer le dock",
    monitor: "Écran",
    automatic: "Écran principal (automatique)",
    opacity: "Opacité",
    shortcuts: "Raccourcis et ordre",
    explorer: "Explorateur de fichiers",
    settings: "Paramètres Windows",
    moveUp: "Déplacer avant",
    moveDown: "Déplacer après",
    save: "Enregistrer et appliquer",
    refresh: "Recharger",
    active: "Dock créé",
    inactive: "Dock inactif",
    error: "Échec de l’opération. Rechargez ou réessayez.",
    loading: "Chargement du dock…",
    unavailable: "Hôte natif indisponible.",
    runtimeError: "Configuration enregistrée, mais le dock n’a pas pu être affiché.",
    fallback: "Écran de secours utilisé",
  },
};

export function DockManager({
  locale,
  connected,
}: {
  locale: "en" | "fr";
  connected: boolean;
}) {
  const t = strings[locale];
  const [snapshot, setSnapshot] = useState<DockSnapshot | null>(null);
  const [draft, setDraft] = useState<DockConfig | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!connected) return;
    let current = true;
    void getDock()
      .then((result) => {
        if (!current) return;
        setSnapshot(result);
        setDraft(result.config);
        setFailed(false);
      })
      .catch(() => {
        if (current) setFailed(true);
      });
    return () => {
      current = false;
    };
  }, [connected]);

  async function reload() {
    setBusy(true);
    setFailed(false);
    try {
      const result = await getDock();
      setSnapshot(result);
      setDraft(result.config);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    if (!draft) return;
    setBusy(true);
    setFailed(false);
    try {
      const result = await saveDock({ ...draft, locale });
      setSnapshot(result);
      setDraft(result.config);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  function toggle(item: DockItem) {
    setDraft((previous) =>
      previous
        ? {
            ...previous,
            items: previous.items.includes(item)
              ? previous.items.filter((value) => value !== item)
              : [...previous.items, item],
          }
        : previous,
    );
  }

  function move(index: number, offset: number) {
    setDraft((previous) => {
      if (!previous) return previous;
      const next = index + offset;
      if (next < 0 || next >= previous.items.length) return previous;
      const order = [...previous.items];
      [order[index], order[next]] = [order[next], order[index]];
      return { ...previous, items: order };
    });
  }

  const fieldClass = "rounded-md border border-border bg-background px-2 py-1 text-sm";

  return (
    <Card aria-labelledby="dock-heading">
      <h2 id="dock-heading" className="font-semibold">
        {t.title}
      </h2>
      <p className="mt-1 text-sm text-muted-foreground">{t.help}</p>
      {!connected ? (
        <p className="mt-3 text-sm">{t.unavailable}</p>
      ) : (
        <>
          <p role="status" className="mt-3 text-sm">
            {failed
              ? t.error
              : snapshot?.error
                ? t.runtimeError
                : snapshot
                  ? snapshot.active
                    ? t.active
                    : t.inactive
                  : t.loading}
          </p>
          {snapshot?.active &&
            snapshot.config.monitor &&
            snapshot.effectiveMonitor !== snapshot.config.monitor && (
              <p className="text-sm text-muted-foreground">{t.fallback}</p>
            )}
          {draft && snapshot && (
            <fieldset disabled={busy} className="mt-4 space-y-4">
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={draft.enabled}
                  onChange={(event) => setDraft({ ...draft, enabled: event.target.checked })}
                />
                {t.enable}
              </label>
              <label className="flex flex-wrap items-center gap-2 text-sm">
                {t.monitor}
                <select
                  className={fieldClass}
                  value={draft.monitor}
                  onChange={(event) => setDraft({ ...draft, monitor: event.target.value })}
                >
                  <option value="">{t.automatic}</option>
                  {draft.monitor &&
                    !snapshot.monitors.some((monitor) => monitor.device === draft.monitor) && (
                      <option value={draft.monitor}>{draft.monitor}</option>
                    )}
                  {snapshot.monitors.map((monitor) => (
                    <option key={monitor.device} value={monitor.device}>
                      {monitor.device} · {monitor.bounds.width} × {monitor.bounds.height}
                    </option>
                  ))}
                </select>
              </label>
              <label className="flex items-center gap-2 text-sm">
                {t.opacity} · {draft.opacity}%
                <input
                  type="range"
                  min={50}
                  max={100}
                  value={draft.opacity}
                  onChange={(event) => setDraft({ ...draft, opacity: Number(event.target.value) })}
                />
              </label>
              <div className="space-y-2">
                <p className="text-sm font-medium">{t.shortcuts}</p>
                {items.map((item) => (
                  <label key={item} className="flex items-center gap-2 text-sm">
                    <input
                      type="checkbox"
                      checked={draft.items.includes(item)}
                      onChange={() => toggle(item)}
                    />
                    {t[item]}
                  </label>
                ))}
                {draft.items.map((item, index) => (
                  <div key={item} className="flex flex-wrap items-center gap-2 text-sm">
                    <span className="min-w-32">{t[item]}</span>
                    <Button
                      variant="outline"
                      disabled={index === 0}
                      onClick={() => move(index, -1)}
                    >
                      {t.moveUp}
                    </Button>
                    <Button
                      variant="outline"
                      disabled={index === draft.items.length - 1}
                      onClick={() => move(index, 1)}
                    >
                      {t.moveDown}
                    </Button>
                  </div>
                ))}
              </div>
            </fieldset>
          )}
          <div className="mt-4 flex flex-wrap gap-2">
            <Button
              disabled={busy || !draft || (draft.enabled && draft.items.length === 0)}
              onClick={() => void save()}
            >
              {t.save}
            </Button>
            <Button variant="outline" disabled={busy} onClick={() => void reload()}>
              {t.refresh}
            </Button>
          </div>
        </>
      )}
    </Card>
  );
}
