import { useCallback, useEffect, useRef, useState, type PointerEvent } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import type { messages } from "@/lib/i18n";
import {
  getWidgets, saveWidgets, editWidgets, getIoSources, type IoSources, getMediaSources, type MediaSources, getSensorSources, type SensorSources, widgetColors, widgetKinds, metricStyles, temperatureSources,
  type MonitorInfo, type PreviewMode, type WidgetConfig, type WidgetKind, type WidgetLayout, type WidgetSnapshot,
} from "@/lib/native";
import { createWidget, fitWidget, maxWidgets, nextWidgetId, overviewBounds, resolveWidgetMonitor, placeNewWidget, applyLayoutPreset, layoutPresets, widgetLabel, normalizeWidgetName, storageSizePreset, mediaSizePreset, type LayoutPreset } from "@/lib/widget-layout";

interface Props {
  locale: "en" | "fr";
  t: (typeof messages)[keyof typeof messages];
  connected: boolean;
}

const modes: PreviewMode[] = ["desktop", "bottom", "normal", "alwaysOnTop"];
const colors = { violet: "#7560aa", blue: "#3a80ad", green: "#31805a", neutral: "#62646e" };
const inputClass = "min-w-0 w-full rounded-lg border border-border bg-background px-3 py-2 text-sm";

interface Drag {
  pointer: number;
  startX: number;
  startY: number;
  scaleX: number;
  scaleY: number;
  original: WidgetConfig;
  monitor: MonitorInfo;
  resize: boolean;
}

function LayoutEditor({ widgets, monitors, selected, t, onSelect, onChange }: {
  widgets: WidgetConfig[];
  monitors: MonitorInfo[];
  selected: number | undefined;
  t: Props["t"];
  onSelect: (id: number) => void;
  onChange: (next: WidgetConfig) => void;
}) {
  const drag = useRef<Drag | null>(null);
  const bounds = overviewBounds(monitors);
  if (!bounds) return null;
  const percent = (value: number, total: number) => `${100 * value / Math.max(1, total)}%`;

  function start(event: PointerEvent<HTMLElement>, widget: WidgetConfig, monitor: MonitorInfo, resize: boolean) {
    if (event.button !== 0) return;
    const canvas = event.currentTarget.closest("[data-monitor-canvas]");
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const scaleX = rect.width / Math.max(1, monitor.workArea.width);
    const scaleY = rect.height / Math.max(1, monitor.workArea.height);
    if (scaleX <= 0 || scaleY <= 0) return;
    event.stopPropagation();
    event.preventDefault();
    onSelect(widget.id);
    drag.current = {
      pointer: event.pointerId, startX: event.clientX, startY: event.clientY,
      scaleX, scaleY, original: fitWidget(widget, monitor), monitor, resize,
    };
    // Capture on the widget, not the handle, so move/up events have a stable target.
    const target = event.currentTarget.closest<HTMLElement>("[data-widget-tile]");
    target?.setPointerCapture(event.pointerId);
  }
  function move(event: PointerEvent<HTMLElement>) {
    const current = drag.current;
    if (!current || current.pointer !== event.pointerId) return;
    const dx = (event.clientX - current.startX) / current.scaleX;
    const dy = (event.clientY - current.startY) / current.scaleY;
    const original = current.original;
    onChange(fitWidget(current.resize
      ? { ...original, width: original.width + dx, height: original.height + dy }
      : { ...original, x: original.x + dx, y: original.y + dy }, current.monitor));
  }
  function end() { drag.current = null; }

  return (
    <div className="space-y-3 rounded-xl border border-border p-4">
      <div>
        <h3 className="text-sm font-semibold">{t.layoutEditor}</h3>
        <p className="mt-1 text-xs text-muted-foreground">{t.layoutHelp}</p>
      </div>
      <div className="overflow-x-auto rounded-lg bg-muted/40 p-2">
        <div className="relative min-w-[520px]" style={{ aspectRatio: `${bounds.width} / ${bounds.height}` }}>
          {monitors.map((monitor) => {
            const screen = monitor.bounds;
            const area = monitor.workArea;
            return (
              <div key={monitor.device} className="absolute overflow-hidden border border-white/40 bg-[#15192b]"
                style={{ left: percent(screen.x - bounds.x, bounds.width), top: percent(screen.y - bounds.y, bounds.height),
                  width: percent(screen.width, bounds.width), height: percent(screen.height, bounds.height) }}>
                <div data-monitor-canvas className="absolute overflow-hidden bg-[#252b40]"
                  style={{ left: percent(area.x - screen.x, screen.width), top: percent(area.y - screen.y, screen.height),
                    width: percent(area.width, screen.width), height: percent(area.height, screen.height) }}>
                  <span className="pointer-events-none absolute bottom-1 left-1 max-w-full truncate text-[10px] text-white/70">
                    {monitor.device}{monitor.primary ? ` · ${t.primary}` : ""} · {screen.width} × {screen.height}
                  </span>
                  {widgets.filter((item) => resolveWidgetMonitor(item, monitors)?.device === monitor.device).map((widget) => {
                    const fitted = fitWidget(widget, monitor);
                    const active = selected === widget.id;
                    const label = widgetLabel(widget, t[widget.kind]);
                    const sample = widget.kind === "clock"
                      ? (widget.hour24 ? "23:42" : "11:42") + (widget.seconds ? ":08" : "") + (!widget.hour24 ? " PM" : "")
                      : widget.kind === "sensor" ? "—" : widget.kind === "media" ? "♪" : widget.kind === "temperature" ? "52 °C" : widget.kind === "network" ? "12 MiB/s" : widget.kind === "storage" ? "58%" : widget.kind === "cpu" ? "24%" : widget.kind === "gpu" ? "36%" : "41%";
                    return (
                      <div key={widget.id} data-widget-tile role="button" tabIndex={0} aria-pressed={active}
                        aria-label={label} title={`${label} · ${t.widgetDrag}`}
                        className={`absolute flex cursor-move touch-none select-none flex-col items-center justify-center overflow-hidden rounded border text-white focus-visible:outline-2 focus-visible:outline-white ${active ? "z-10 border-white ring-2 ring-primary" : "border-white/40"} ${widget.enabled ? "" : "border-dashed"}`}
                        style={{ left: percent(fitted.x, area.width), top: percent(fitted.y, area.height),
                          width: percent(Math.min(fitted.width, area.width), area.width), height: percent(Math.min(fitted.height, area.height), area.height),
                          backgroundColor: colors[widget.color], opacity: widget.enabled ? Math.max(0.55, widget.opacity / 100) : 0.35 }}
                        onPointerDown={(event) => start(event, widget, monitor, false)}
                        onPointerMove={move} onPointerUp={end} onPointerCancel={end} onLostPointerCapture={end}
                        onKeyDown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); onSelect(widget.id); } }}>
                        <span className="pointer-events-none max-w-full truncate px-1 text-[9px] font-medium">{label}</span>
                        <span className="pointer-events-none max-w-full truncate px-1 text-xs font-semibold">{sample}</span>
                        {active && <span title={t.widgetResize} className="absolute bottom-0 right-0 size-3 cursor-nwse-resize touch-none rounded-tl border-l border-t border-white bg-white/40"
                          onPointerDown={(event) => start(event, widget, monitor, true)} />}
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </div>
      <p className="text-xs text-muted-foreground">{t.layoutOverviewHelp}</p>
    </div>
  );
}

export function WidgetManager({ locale, t, connected }: Props) {
  const [snapshot, setSnapshot] = useState<WidgetSnapshot | null>(null);
  const [layout, setLayout] = useState<WidgetLayout | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [snap, setSnap] = useState(true);
  const [kindFilter, setKindFilter] = useState<"all" | WidgetKind>("all");
  const [statusFilter, setStatusFilter] = useState<"all" | "enabled" | "disabled">("all");
  const [query, setQuery] = useState("");
  const [ioSources, setIoSources] = useState<IoSources | null>(null);
  const [ioBusy, setIoBusy] = useState(false);
  const [ioError, setIoError] = useState(false);
  const [mediaSources, setMediaSources] = useState<MediaSources | null>(null);
  const [mediaBusy, setMediaBusy] = useState(false);
  const [mediaError, setMediaError] = useState(false);
  const [sensorSources, setSensorSources] = useState<SensorSources | null>(null);
  const [sensorBusy, setSensorBusy] = useState(false);
  const [sensorError, setSensorError] = useState(false);
  const [presetScreen, setPresetScreen] = useState<string | null>(null);
  const [presetNotice, setPresetNotice] = useState("");
  const [presetUndo, setPresetUndo] = useState<{ before: WidgetLayout; after: WidgetLayout } | null>(null);
  const reload = useCallback(async () => {
    setBusy(true);
    setError("");
    try {
      const value = await getWidgets();
      setSnapshot(value);
      setLayout(value.layout);
      setPresetNotice("");
      setPresetUndo(null);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }, []);
  useEffect(() => { if (connected) void reload(); }, [connected, reload]);

  const widgets = layout?.widgets ?? [];
  const monitors = snapshot?.monitors ?? [];
  const limit = snapshot?.maxWidgets ?? maxWidgets;
  const enabledCount = widgets.filter((item) => item.enabled).length;
  const needle = query.trim().toLocaleLowerCase(locale);
  const filteredWidgets = widgets.filter((item) =>
    (kindFilter === "all" || item.kind === kindFilter)
    && (statusFilter === "all" || item.enabled === (statusFilter === "enabled"))
    && (!needle || `${widgetLabel(item, t[item.kind])} ${item.kind} ${item.monitor}`.toLocaleLowerCase(locale).includes(needle)));
  const primary = monitors.find((monitor) => monitor.primary) ?? monitors[0];
  const widget = widgets.find((item) => item.id === selected) ?? widgets[0];
  const monitor = widget ? resolveWidgetMonitor(widget, monitors) : primary;
  const presetTarget = presetScreen ?? monitor?.device ?? "";
  const dirty = layout !== null && JSON.stringify(layout) !== JSON.stringify(snapshot?.layout);
  const editing = snapshot?.editing ?? false;
  useEffect(() => {
    if (!editing || busy) return;
    const refresh = () => { void reload(); };
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [editing, busy, reload]);
  const runtime = snapshot?.runtime.find((item) => item.id === widget?.id);

  async function refreshIoSources() {
    if (ioBusy) return;
    setIoBusy(true);
    setIoError(false);
    try { setIoSources(await getIoSources()); }
    catch { setIoError(true); }
    finally { setIoBusy(false); }
  }

  async function refreshSensorSources() {
    if (sensorBusy) return;
    setSensorBusy(true);
    setSensorError(false);
    try { setSensorSources(await getSensorSources()); }
    catch { setSensorSources(null); setSensorError(true); }
    finally { setSensorBusy(false); }
  }

  async function refreshMediaSources() {
    if (mediaBusy) return;
    setMediaBusy(true);
    setMediaError(false);
    try { setMediaSources(await getMediaSources()); }
    catch { setMediaSources(null); setMediaError(true); }
    finally { setMediaBusy(false); }
  }

  function change(next: WidgetConfig) {
    setPresetNotice("");
    setLayout((old) => old && ({ ...old, widgets: old.widgets.map((item) => item.id === next.id ? next : item) }));
  }
  function add(kind: WidgetKind, source?: WidgetConfig) {
    if (!layout || !primary || widgets.length >= limit) return;
    const id = nextWidgetId(widgets);
    const target = source ? monitors.find((item) => item.device === source.monitor) ?? primary : primary;
    const draft = source ? fitWidget({ ...source, id, monitor: target.device, x: source.x + 24, y: source.y + 24 }, target)
      : createWidget(id, target, locale, kind);
    const next = placeNewWidget(draft, target, widgets, monitors);
    setLayout({ ...layout, widgets: [...widgets, next] });
    setSelected(id);
    setKindFilter("all");
    setStatusFilter("all");
    setQuery("");
  }
  function remove(id: number) {
    setLayout((old) => old && ({ ...old, widgets: old.widgets.filter((item) => item.id !== id) }));
  }
  function arrange(preset: LayoutPreset) {
    if (!layout) return;
    const result = applyLayoutPreset(widgets, monitors, presetTarget || null, preset);
    if (!result.ok) {
      setPresetNotice(t[result.reason === "space" ? "presetNoSpace" : result.reason === "missingMonitor" ? "presetMissingMonitor" : "presetNoWidgets"]);
      return;
    }
    const next = { ...layout, widgets: result.widgets };
    setPresetUndo({ before: layout, after: next });
    setLayout(next);
    setPresetNotice(t.presetPreviewReady);
  }

  function undoPreset() {
    if (presetUndo && layout === presetUndo.after) {
      setLayout(presetUndo.before);
      setPresetUndo(null);
      setPresetNotice("");
    }
  }

  async function apply() {
    if (!layout || busy) return;
    setBusy(true);
    setError("");
    try {
      const value = await saveWidgets({ ...layout, widgets: layout.widgets.map(normalizeWidgetName) });
      setPresetUndo(null);
      setPresetNotice("");
      setSnapshot(value);
      setLayout(value.layout);
    } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  async function toggleEdit(start: boolean, commit = false) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      const value = await editWidgets(start, commit, snap);
      setSnapshot(value);
      setLayout(value.layout);
    } catch (reason) {
      try {
        const value = await getWidgets();
        setSnapshot(value);
        setLayout(value.layout);
      } catch { /* retain state so the user can retry exit */ }
      setError(`${t.desktopEditError} (${String(reason)})`);
    } finally { setBusy(false); }
  }

  return (
    <Card aria-labelledby="widgets-heading">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 id="widgets-heading" className="font-semibold">{t.widgets}</h2>
          <p className="mt-1 text-sm text-muted-foreground">{t.widgetsHelp}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" disabled={!connected || busy || dirty} onClick={() => void reload()}>{t.reloadWidgets}</Button>
          <Button disabled={!connected || !layout || busy || editing} onClick={() => void apply()}>{t.saveWidgets}</Button>
        </div>
      </div>
      {snapshot && (
        <div className="mt-3 grid grid-cols-2 gap-2 text-sm sm:grid-cols-4">
          {[
            [t.widgetConfigured, `${widgets.length}/${limit}`],
            [t.widgetEnabledCount, enabledCount],
            [t.widgetActiveCount, snapshot.activeCount],
            [t.widgetSurfaces, snapshot.surfaceCount],
          ].map(([label, count]) => (
            <div key={label} className="rounded-lg border border-border p-3">
              <p className="text-xs text-muted-foreground">{label}</p>
              <p className="mt-1 font-semibold tabular-nums">{count}</p>
            </div>
          ))}
          <p className="col-span-full text-xs text-muted-foreground">
            {t.widgetRuntimeSnapshot} · {snapshot.editing || snapshot.individualRenderer ? t.widgetRendererIndividual : t.widgetRendererGrouped}
          </p>
        </div>
      )}
      {connected && layout && (
        <div className="mt-4 space-y-3 rounded-xl border border-border p-4">
          <h3 className="text-sm font-semibold">{editing ? t.desktopEditActive : t.desktopEdit}</h3>
          <p className="text-xs text-muted-foreground">{t.desktopEditHelp}</p>
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={snap} onChange={(event) => setSnap(event.target.checked)} disabled={busy} />{t.desktopEditSnap}
          </label>
          <div className="flex flex-wrap gap-2">
            {editing ? (
              <>
                <Button disabled={busy} onClick={() => void toggleEdit(false, true)}>{t.desktopEditFinish}</Button>
                <Button variant="outline" disabled={busy} onClick={() => void toggleEdit(false)}>{t.desktopEditCancel}</Button>
              </>
            ) : (
              <Button variant="outline" disabled={busy || dirty || !widgets.some((item) => item.enabled)} onClick={() => void toggleEdit(true)}>{t.desktopEdit}</Button>
            )}
          </div>
        </div>
      )}
      {error && <p role="alert" className="mt-3 break-words text-sm">{t.widgetError} ({error})</p>}
      {snapshot?.runtime.filter((item) => item.warning === "promotionDeferred").map((item) => (
        <p key={item.id} role="status" className="mt-2 text-xs text-muted-foreground">#{item.id} · {t.widgetPromotionDeferred}</p>
      ))}
      {snapshot?.runtime.filter((item) => item.error).map((item) => (
        <p key={item.id} role="alert" className="mt-2 break-words text-xs">#{item.id} · {t.widgetRuntimeError}: {item.error}</p>
      ))}
      {!connected ? <p className="mt-4 text-sm text-muted-foreground">{t.preview}</p> :
        !layout ? <p className="mt-4 text-sm text-muted-foreground">{busy ? t.checking : t.widgetError}</p> : (
          <fieldset disabled={busy || editing} className="mt-5 space-y-5">
            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">{t.widgetCatalog}</h3>
                <span className="text-xs text-muted-foreground">{widgets.length}/{limit} · {t.widgetLimit}</span>
              </div>
              <div className="grid gap-2 sm:grid-cols-3">
                {widgetKinds.map((kind) => (
                  <div key={kind} className="flex flex-col gap-2 rounded-xl border border-border p-3">
                    <p className="font-semibold">{t[kind]}</p>
                    <p className="flex-1 text-xs text-muted-foreground">{t[`${kind}Help`]}</p>
                    <Button disabled={!primary || widgets.length >= limit} onClick={() => add(kind)}>{t[kind === "clock" ? "addClock" : kind === "cpu" ? "addCpu" : kind === "ram" ? "addRam" : kind === "gpu" ? "addGpu" : kind === "temperature" ? "addTemperature" : kind === "network" ? "addNetwork" : kind === "storage" ? "addStorage" : kind === "media" ? "addMedia" : "addSensor"]}</Button>
                  </div>
                ))}
              </div>
            </div>
            <div>
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">{t.widgetList}</h3>
                <span role="status" className="text-xs text-muted-foreground">{dirty ? t.unsavedWidgets : t.savedWidgets}</span>
              </div>
              {widgets.length === 0 ? <p className="mt-3 text-sm text-muted-foreground">{t.emptyWidgets}</p> : (
                <>
                  <div className="mt-3 grid gap-2 sm:grid-cols-3">
                    <input aria-label={t.widgetSearch} placeholder={t.widgetSearch} className={inputClass} value={query} onChange={(event) => setQuery(event.target.value)} />
                    <select aria-label={t.widgetFilterKind} className={inputClass} value={kindFilter} onChange={(event) => setKindFilter(event.target.value as "all" | WidgetKind)}>
                      <option value="all">{t.widgetAllKinds}</option>
                      {widgetKinds.map((kind) => <option key={kind} value={kind}>{t[kind]}</option>)}
                    </select>
                    <select aria-label={t.widgetFilterStatus} className={inputClass} value={statusFilter} onChange={(event) => setStatusFilter(event.target.value as "all" | "enabled" | "disabled")}>
                      <option value="all">{t.widgetAllStatuses}</option>
                      <option value="enabled">{t.enabled}</option>
                      <option value="disabled">{t.disabled}</option>
                    </select>
                  </div>
                  <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
                    <span className="text-xs text-muted-foreground">{filteredWidgets.length}/{widgets.length} · {t.widgetList}</span>
                    <div className="flex gap-2">
                      <Button variant="outline" disabled={enabledCount === widgets.length} onClick={() => setLayout({ ...layout, widgets: widgets.map((item) => ({ ...item, enabled: true })) })}>{t.widgetEnableAll}</Button>
                      <Button variant="outline" disabled={enabledCount === 0} onClick={() => setLayout({ ...layout, widgets: widgets.map((item) => ({ ...item, enabled: false })) })}>{t.widgetDisableAll}</Button>
                    </div>
                  </div>
                  <div className="mt-3 grid max-h-60 gap-2 overflow-y-auto rounded-lg border border-border p-2 sm:grid-cols-2">
                    {filteredWidgets.map((item) => (
                      <Button key={item.id} variant={widget?.id === item.id ? "default" : "outline"} aria-pressed={widget?.id === item.id} className="min-w-0 justify-between" onClick={() => setSelected(item.id)}>
                        <span className="truncate" title={widgetLabel(item, t[item.kind])}>{widgetLabel(item, t[item.kind])}</span>
                        <span className="shrink-0 text-xs">{item.enabled ? t.enabled : t.disabled}</span>
                      </Button>
                    ))}
                    {!filteredWidgets.length && <p className="p-2 text-xs text-muted-foreground">{t.widgetNoMatches}</p>}
                  </div>
                </>
              )}
            </div>
            {monitors.length > 0 && widgets.length > 0 && (
              <div className="space-y-3 rounded-xl border border-border p-4">
                <h3 className="text-sm font-semibold">{t.layoutPresets}</h3>
                <p className="text-xs text-muted-foreground">{t.presetHelp}</p>
                <label className="block space-y-1 text-xs">{t.presetScreen}
                  <select className={inputClass} value={presetTarget} onChange={(event) => { setPresetScreen(event.target.value); setPresetNotice(""); }}>
                    <option value="">{t.presetAllScreens}</option>
                    {presetTarget && !monitors.some((item) => item.device === presetTarget) && <option value={presetTarget}>{presetTarget} · {t.missingMonitor}</option>}
                    {monitors.map((item) => <option key={item.device} value={item.device}>{item.device}{item.primary ? ` · ${t.primary}` : ""}</option>)}
                  </select>
                </label>
                <div className="flex flex-wrap gap-2">
                  {layoutPresets.map((preset) => (
                    <Button key={preset} variant="outline" onClick={() => arrange(preset)}>{t[preset === "left" ? "presetLeft" : preset === "right" ? "presetRight" : preset === "top" ? "presetTop" : "presetBottom"]}</Button>
                  ))}
                  <Button variant="outline" disabled={!presetUndo || layout !== presetUndo.after} onClick={undoPreset}>{t.presetUndo}</Button>
                </div>
                {presetNotice && <p role="status" className="text-xs text-muted-foreground">{presetNotice}</p>}
              </div>
            )}
            {monitors.length > 0 && <LayoutEditor widgets={widgets} monitors={monitors} selected={widget?.id} t={t} onSelect={setSelected} onChange={change} />}
            {widget && (
              <div className="space-y-4 rounded-xl border border-border p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <h3 className="text-sm font-semibold">{t.editWidget} · {widgetLabel(widget, t[widget.kind])}</h3>
                    {runtime && <p className="text-xs text-muted-foreground">
                      {runtime.placement && !runtime.error ? t.widgetReady : t.widgetStopped}
                      {runtime.placement && ` · ${t.monitorFallback}: ${runtime.placement.monitor}`}
                      {runtime.surfaceLabel && ` · ${runtime.surfaceLabel}`}
                    </p>}
                    {runtime?.error && <p role="alert" className="text-xs">{t.widgetRuntimeError}: {runtime.error}</p>}
                  </div>
                  <div className="flex gap-2">
                    <Button variant="outline" disabled={!primary || widgets.length >= limit} onClick={() => add(widget.kind, widget)}>{t.duplicateWidget}</Button>
                    <Button variant="outline" onClick={() => remove(widget.id)}>{t.removeWidget}</Button>
                  </div>
                </div>
                <label className="block space-y-1 text-xs">{t.widgetName}
                  <input className={inputClass} value={widget.name ?? ""} maxLength={64} placeholder={`${t[widget.kind]} #${widget.id}`} onChange={(event) => change({ ...widget, name: event.target.value })} />
                  <span className="block text-muted-foreground">{t.widgetNameHelp} · {t.widgetFilterKind}: {t[widget.kind]}</span>
                </label>
                <label className="flex items-center gap-2 text-sm">
                  <input type="checkbox" checked={widget.enabled} onChange={(e) => change({ ...widget, enabled: e.target.checked })} />{t.widgetEnabled}
                </label>
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="space-y-1 text-xs">{t.monitor}
                    <select className={inputClass} value={widget.monitor} onChange={(e) => {
                      const next = monitors.find((item) => item.device === e.target.value);
                      if (next) change(fitWidget({ ...widget, monitor: next.device }, next));
                    }}>
                      {!monitors.some((item) => item.device === widget.monitor) && <option value={widget.monitor}>{widget.monitor} · {t.missingMonitor}</option>}
                      {monitors.map((item) => <option key={item.device} value={item.device}>{item.device}{item.primary ? ` · ${t.primary}` : ""}</option>)}
                    </select>
                  </label>
                  <label className="space-y-1 text-xs">{t.previewMode}
                    <select className={inputClass} value={widget.mode} onChange={(e) => change({ ...widget, mode: e.target.value as PreviewMode })}>
                      {modes.map((mode) => <option key={mode} value={mode}>{t[mode]}</option>)}
                    </select>
                  </label>
                </div>
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                  {([["x", t.widgetX], ["y", t.widgetY], ["width", t.width], ["height", t.height]] as const).map(([key, label]) => (
                    <label key={key} className="space-y-1 text-xs">{label}
                      <input type="number" className={inputClass} value={widget[key]} min={key === "width" ? 160 : key === "height" ? 80 : 0}
                        onChange={(e) => {
                          if (monitor && Number.isFinite(e.target.valueAsNumber)) change(fitWidget({ ...widget, [key]: e.target.valueAsNumber }, monitor));
                        }} />
                    </label>
                  ))}
                </div>
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="space-y-1 text-xs">{t.opacity} · {widget.opacity}%
                    <input type="range" min="20" max="100" className="block w-full" value={widget.opacity} onChange={(e) => change({ ...widget, opacity: Number(e.target.value) })} />
                  </label>
                  <label className="space-y-1 text-xs">{t.widgetColor}
                    <select className={inputClass} value={widget.color} onChange={(e) => change({ ...widget, color: e.target.value as WidgetConfig["color"] })}>
                      {widgetColors.map((color) => <option key={color} value={color}>{t[color]}</option>)}
                    </select>
                  </label>
                  <label className="space-y-1 text-xs">{t.widgetLocale}
                    <select className={inputClass} value={widget.locale} onChange={(e) => change({ ...widget, locale: e.target.value as WidgetConfig["locale"] })}>
                      <option value="fr">Français</option><option value="en">English</option>
                    </select>
                  </label>
                  {widget.kind === "clock" ? <div className="flex flex-col gap-2 text-sm">
                    {([["hour24", t.clock24], ["seconds", t.clockSeconds], ["date", t.clockDate]] as const).map(([key, label]) => (
                      <label key={key} className="flex items-center gap-2">
                        <input type="checkbox" checked={widget[key]} onChange={(e) => change({ ...widget, [key]: e.target.checked })} />{label}
                      </label>
                    ))}
                  </div> : (
                    <div className="space-y-3">
                      {widget.kind === "sensor" && (
                        <div className="space-y-3">
                          <p className="text-xs text-muted-foreground">{t.sensorProviderHelp}</p>
                          <Button variant="outline" disabled={sensorBusy} onClick={() => void refreshSensorSources()}>{sensorBusy ? t.ioDiscovering : t.sensorRefresh}</Button>
                          {sensorError && <p role="status" className="text-xs text-muted-foreground">{t.ioSourcesError}</p>}
                          {sensorSources && !sensorSources.available && <p role="status" className="text-xs text-muted-foreground">{t.sensorUnavailable}</p>}
                          {sensorSources?.available && sensorSources.sensors.length === 0 && <p className="text-xs text-muted-foreground">{t.sensorEmpty}</p>}
                          <label className="block space-y-1 text-xs">{t.sensorChoice}
                            <select className={inputClass} value={widget.sensorId ?? ""} onChange={(event) => change({ ...widget, sensorId: event.target.value })}>
                              <option value="">{t.sensorChoose}</option>
                              {widget.sensorId && !sensorSources?.sensors.some((item) => item.id === widget.sensorId) && <option value={widget.sensorId}>{widget.sensorId} · {t.savedIoSource}</option>}
                              {sensorSources?.sensors.map((item) => <option key={item.id} value={item.id}>{item.name || item.kind} · {item.id}{item.value === null ? " · —" : ""}</option>)}
                            </select>
                          </label>
                          <label className="block space-y-1 text-xs">{t.sensorScale}
                            <input className={inputClass} type="number" min={1} max={100000} step={1} placeholder={t.sensorDefaultScale} value={widget.sensorMax ?? ""} onChange={(event) => {
                              const raw = event.target.value;
                              const value = Number(raw);
                              if (!raw) change({ ...widget, sensorMax: null });
                              else if (Number.isInteger(value) && value >= 1 && value <= 100000) change({ ...widget, sensorMax: value });
                            }} />
                            <span className="block text-muted-foreground">{t.sensorScaleHelp}</span>
                          </label>
                        </div>
                      )}
                      {widget.kind === "media" && (
                        <div className="space-y-3">
                          <p className="text-xs text-muted-foreground">{t.mediaPrivacy}</p>
                          <Button variant="outline" disabled={mediaBusy} onClick={() => void refreshMediaSources()}>{mediaBusy ? t.ioDiscovering : t.mediaRefreshSources}</Button>
                          {mediaError && <p role="status" className="text-xs text-muted-foreground">{t.mediaSourceUnavailable}</p>}
                          {mediaSources && !mediaSources.available && <p role="status" className="text-xs text-muted-foreground">{t.mediaEnableFirst}</p>}
                          {mediaSources?.available && mediaSources.sources.length === 0 && <p className="text-xs text-muted-foreground">{t.mediaNoSession}</p>}
                          <label className="block space-y-1 text-xs">{t.mediaSource}
                            <select className={inputClass} value={widget.mediaSource ?? ""} onChange={(event) => change({ ...widget, mediaSource: event.target.value })}>
                              <option value="">{t.mediaAutomatic}{mediaSources?.current ? ` · ${mediaSources.current}` : ""}</option>
                              {widget.mediaSource && !mediaSources?.sources.includes(widget.mediaSource) && <option value={widget.mediaSource}>{widget.mediaSource} · {t.savedIoSource}</option>}
                              {mediaSources?.sources.map((source) => <option key={source} value={source}>{source}</option>)}
                            </select>
                          </label>
                          <label className="flex items-start gap-2 text-sm">
                            <input type="checkbox" checked={widget.mediaControls ?? false} onChange={(event) => change({ ...widget, mediaControls: event.target.checked })} />
                            <span>{t.mediaControls}<span className="block text-xs text-muted-foreground">{t.mediaControlsHelp}</span></span>
                          </label>
                          <div className="space-y-1 text-xs">
                            <p>{t.storageDensity}</p>
                            <div className="flex flex-wrap gap-2">
                              {(["compact", "expanded"] as const).map((density) => (
                                <Button key={density} variant={(widget.mediaDensity ?? "expanded") === density ? "default" : "outline"} aria-pressed={(widget.mediaDensity ?? "expanded") === density} disabled={!monitor} onClick={() => monitor && change(mediaSizePreset(widget, monitor, density))}>{t[density === "compact" ? "storageCompact" : "storageExpanded"]}</Button>
                              ))}
                            </div>
                          </div>
                        </div>
                      )}
                      {(widget.kind === "network" || widget.kind === "storage") && (
                        <div className="space-y-2">
                          <Button variant="outline" disabled={ioBusy} onClick={() => void refreshIoSources()}>{ioBusy ? t.ioDiscovering : t.refreshIoSources}</Button>
                          {ioError && <p role="status" className="text-xs text-muted-foreground">{t.ioSourcesError}</p>}
                          {widget.kind === "network" ? (
                            <label className="block space-y-1 text-xs">{t.networkInterface}
                              <select className={inputClass} value={widget.networkInterface ?? ""} onChange={(event) => change({ ...widget, networkInterface: event.target.value })}>
                                <option value="">{t.networkAuto}{ioSources?.automaticInterface ? ` · ${ioSources.interfaces?.find((item) => item.id === ioSources.automaticInterface)?.label || t.ioSelectedInterface}` : ""}</option>
                                {widget.networkInterface && !ioSources?.interfaces?.some((item) => item.id === widget.networkInterface) && <option value={widget.networkInterface}>{t.savedIoSource}</option>}
                                {ioSources?.interfaces?.map((item) => <option key={item.id} value={item.id}>{item.label || item.id}{item.connected ? "" : ` · ${t.ioDisconnected}`}</option>)}
                              </select>
                              <span className="block text-muted-foreground">{t.networkHelp}</span>
                              {ioSources && !ioSources.automaticInterface && !widget.networkInterface && <span className="block text-muted-foreground">{t.networkAutoUnavailable}</span>}
                              {ioSources && ioSources.interfaces === null && <span>{t.ioSourcesError}</span>}
                            </label>
                          ) : (
                            <>
                              <label className="block space-y-1 text-xs">{t.storageVolume}
                                <select className={inputClass} value={widget.storageVolume ?? "C:"} onChange={(event) => change({ ...widget, storageVolume: event.target.value })}>
                                  {!ioSources?.volumes?.includes(widget.storageVolume ?? "C:") && <option value={widget.storageVolume ?? "C:"}>{widget.storageVolume ?? "C:"} · {t.savedIoSource}</option>}
                                  {ioSources?.volumes?.map((volume) => <option key={volume} value={volume}>{volume}</option>)}
                                </select>
                                <span className="block text-muted-foreground">{t.storageHelp}</span>
                                {ioSources && ioSources.volumes === null && <span>{t.ioSourcesError}</span>}
                              </label>
                              <label className="block space-y-1 text-xs">{t.storageView}
                                <select className={inputClass} value={widget.storageView ?? "capacity"} onChange={(event) => change({ ...widget, storageView: event.target.value as NonNullable<WidgetConfig["storageView"]> })}>
                                  <option value="capacity">{t.storageCapacity}</option>
                                  <option value="activity">{t.storageActivity}</option>
                                  <option value="combined">{t.storageCombined}</option>
                                </select>
                              </label>
                              <div className="space-y-1 text-xs">
                                <p>{t.storageDensity}</p>
                                <div className="flex flex-wrap gap-2">
                                  <Button variant={widget.storageDensity === "compact" ? "default" : "outline"} aria-pressed={widget.storageDensity === "compact"} disabled={!monitor} onClick={() => monitor && change(storageSizePreset(widget, monitor, "compact"))}>{t.storageCompact}</Button>
                                  <Button variant={(widget.storageDensity ?? "expanded") === "expanded" ? "default" : "outline"} aria-pressed={(widget.storageDensity ?? "expanded") === "expanded"} disabled={!monitor} onClick={() => monitor && change(storageSizePreset(widget, monitor, "expanded"))}>{t.storageExpanded}</Button>
                                </div>
                                <p className="text-muted-foreground">{t.storageDensityHelp}</p>
                              </div>
                            </>
                          )}
                        </div>
                      )}
                      {widget.kind === "temperature" && (
                        <label className="block space-y-1 text-xs">{t.temperatureSource}
                          <select className={inputClass} value={widget.temperatureSource ?? "gpu"} onChange={(e) => change({ ...widget, temperatureSource: e.target.value as NonNullable<WidgetConfig["temperatureSource"]> })}>
                            {temperatureSources.map((source) => <option key={source} value={source}>{t[source === "gpu" ? "temperatureGpu" : "temperatureZone"]}</option>)}
                          </select>
                          <span className="block text-muted-foreground">{t.temperatureSourceHelp}</span>
                        </label>
                      )}
                      {widget.kind !== "media" && !(widget.kind === "storage" && widget.storageView === "combined" && widget.storageDensity === "compact") && (
                      <label className="block space-y-1 text-xs">{t.metricStyle}
                        <select className={inputClass} value={widget.metricStyle} onChange={(e) => change({ ...widget, metricStyle: e.target.value as WidgetConfig["metricStyle"] })}>
                          {metricStyles.map((style) => <option key={style} value={style}>{t[style]}</option>)}
                        </select>
                      </label>
                      )}
                      {widget.kind !== "media" && (
                      <label className="block space-y-1 text-xs">{t.metricRefresh}
                        <select className={inputClass} value={widget.refreshSeconds} onChange={(e) => change({ ...widget, refreshSeconds: Number(e.target.value) as WidgetConfig["refreshSeconds"] })}>
                          {[1, 2, 5].map((seconds) => <option key={seconds} value={seconds}>{seconds} s</option>)}
                        </select>
                      </label>
                      )}
                    </div>
                  )}
                </div>
              </div>
            )}
          </fieldset>
        )}
    </Card>
  );
}
