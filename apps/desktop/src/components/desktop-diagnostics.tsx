import { useCallback, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import type { messages } from "@/lib/i18n";
import {
  getDesktopDiagnostics,
  setPreviewSurface,
  type DesktopDiagnostics as Diagnostics,
  type PreviewMode,
} from "@/lib/native";

interface Props {
  t: (typeof messages)[keyof typeof messages];
  connected: boolean;
}

export function DesktopDiagnostics({ t, connected }: Props) {
  const [data, setData] = useState<Diagnostics | null>(null);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);
  const [changing, setChanging] = useState(false);
  const [surfaceFailed, setSurfaceFailed] = useState(false);
  const [mode, setMode] = useState<PreviewMode>("desktop");

  const refresh = useCallback(async () => {
    setLoading(true);
    setFailed(false);
    try {
      const snapshot = await getDesktopDiagnostics();
      setData(snapshot);
      if (snapshot.preview.requested) setMode(snapshot.preview.requested);
    } catch {
      setData(null);
      setFailed(true);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (connected) void refresh();
  }, [connected, refresh]);

  async function updateSurface(enabled: boolean) {
    if (!data || changing) return;
    setChanging(true);
    setSurfaceFailed(false);
    try {
      const preview = await setPreviewSurface(enabled, mode);
      setData((previous) => (previous ? { ...previous, preview } : previous));
    } catch {
      setSurfaceFailed(true);
      await refresh();
    } finally {
      setChanging(false);
    }
  }

  return (
    <>
      <Card aria-labelledby="displays-heading">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 id="displays-heading" className="font-semibold">{t.displays}</h2>
            <p className="mt-1 text-sm text-muted-foreground">{t.displaysHelp}</p>
          </div>
          <Button variant="outline" disabled={!connected || loading || changing} onClick={() => void refresh()}>
            {t.refresh}
          </Button>
        </div>
        {!connected ? (
          <p className="mt-4 text-sm text-muted-foreground">{t.preview}</p>
        ) : loading ? (
          <p role="status" className="mt-4 text-sm">{t.checking}</p>
        ) : failed || data?.monitorError ? (
          <p role="alert" className="mt-4 text-sm">{t.displayError}</p>
        ) : data?.monitors.length ? (
          <div className="mt-4 grid gap-3 lg:grid-cols-2">
            {data.monitors.map((monitor, index) => (
              <div key={`${monitor.device}-${index}`} className="rounded-xl border border-border p-4">
                <div className="flex flex-wrap items-center gap-2">
                  <p className="break-all text-sm font-semibold">{monitor.device}</p>
                  {monitor.primary && <span className="rounded-full bg-primary/10 px-2 py-1 text-xs text-primary">{t.primary}</span>}
                </div>
                <dl className="mt-3 grid grid-cols-2 gap-3">
                  {[
                    [t.resolution, `${monitor.bounds.width} × ${monitor.bounds.height}`],
                    [t.position, `${monitor.bounds.x}, ${monitor.bounds.y}`],
                    [t.workArea, `${monitor.workArea.width} × ${monitor.workArea.height} · ${monitor.workArea.x}, ${monitor.workArea.y}`],
                    [t.dpi, monitor.dpiX !== null && monitor.dpiY !== null ? `${monitor.dpiX} × ${monitor.dpiY}` : t.unknown],
                  ].map(([label, value]) => (
                    <div key={label}>
                      <dt className="text-xs text-muted-foreground">{label}</dt>
                      <dd className="mt-1 text-sm tabular-nums">{value}</dd>
                    </div>
                  ))}
                </dl>
              </div>
            ))}
          </div>
        ) : (
          <p className="mt-4 text-sm text-muted-foreground">{t.noDisplays}</p>
        )}
      </Card>
      <Card aria-labelledby="surface-heading">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="max-w-xl">
            <h2 id="surface-heading" className="font-semibold">{t.surface}</h2>
            <p className="mt-1 text-sm text-muted-foreground">{t.surfaceHelp}</p>
          </div>
          <Button
            variant={data?.preview.visible ? "outline" : "default"}
            disabled={!connected || !data || loading || changing || (!data.preview.visible && !!data.monitorError)}
            onClick={() => void updateSurface(!data?.preview.visible)}
          >
            {data?.preview.visible ? t.hideSurface : t.showSurface}
          </Button>
        </div>
        <div className="mt-4 flex flex-wrap items-center gap-3">
          <label htmlFor="preview-mode" className="text-sm font-medium">{t.previewMode}</label>
          <select
            id="preview-mode"
            className="rounded-lg border border-border bg-background px-3 py-2 text-sm"
            value={mode}
            disabled={!connected || loading || changing}
            onChange={(event) => setMode(event.target.value as PreviewMode)}
          >
            {(["desktop", "bottom", "normal", "alwaysOnTop"] as const).map((option) => (
              <option key={option} value={option}>{t[option]}</option>
            ))}
          </select>
          <Button
            variant="outline"
            disabled={!connected || !data?.preview.requested || loading || changing}
            onClick={() => void updateSurface(true)}
          >
            {t.applyMode}
          </Button>
        </div>
        <p className="mt-3 text-sm text-muted-foreground">{t.settingsInputHelp}</p>
        {mode === "desktop" && <p className="mt-2 text-sm text-muted-foreground">{t.overlayHelp}</p>}
        {data?.preview.requested && (
          <p className="mt-3 text-sm">{t.requestedMode}: {t[data.preview.requested]}</p>
        )}
        {data?.preview.effective && (
          <p className="mt-3 text-sm">{t.effectiveMode}: {t[data.preview.effective]}</p>
        )}
        {data?.preview.native && (
          <section className="mt-4 rounded-xl border border-border p-3">
            <h3 className="text-sm font-medium">{t.nativeSnapshot}</h3>
            <dl className="mt-2 grid grid-cols-2 gap-3">
              {([
                [t.nativeVisible, data.preview.native.visible],
                [t.nativeMinimized, data.preview.native.minimized],
                [t.nativeTopmost, data.preview.native.topmost],
                [t.nativeAttached, data.preview.native.attached],
                [t.nativeClickThrough, data.preview.native.clickThrough],
              ] as const).map(([label, value]) => (
                <div key={String(label)}>
                  <dt className="text-xs text-muted-foreground">{label}</dt>
                  <dd className="text-sm">{value ? t.yes : t.no}</dd>
                </div>
              ))}
            </dl>
            {data.preview.desktopForeground !== null && (
              <p className="mt-3 text-xs text-muted-foreground">
                {t.desktopForeground}: {data.preview.desktopForeground ? t.yes : t.no}
              </p>
            )}
          </section>
        )}
        {data?.preview.fallbackReason && (
          <p role="status" className="mt-2 text-sm text-muted-foreground">
            {t.fallbackHelp} ({t[data.preview.fallbackReason as keyof typeof t] ?? data.preview.fallbackReason})
          </p>
        )}
        {surfaceFailed && <p role="alert" className="mt-3 text-sm">{t.surfaceError}</p>}
      </Card>
      <p className="text-sm text-muted-foreground">{t.backgroundHelp}</p>
    </>
  );
}
