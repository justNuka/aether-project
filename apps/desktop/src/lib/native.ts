import { invoke } from "@tauri-apps/api/core";

export interface FoundationStatus {
  version: string;
  platform: string;
  shellIntegration: boolean;
  telemetry: boolean;
}

export function getFoundationStatus(): Promise<FoundationStatus> {
  return invoke<FoundationStatus>("get_foundation_status");
}

export interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface MonitorInfo {
  device: string;
  primary: boolean;
  bounds: Bounds;
  workArea: Bounds;
  dpiX: number | null;
  dpiY: number | null;
}

export type PreviewMode = "desktop" | "bottom" | "normal" | "alwaysOnTop";

export interface NativePreviewState {
  visible: boolean;
  minimized: boolean;
  clickThrough: boolean;
  attached: boolean;
  shown: boolean;
  topmost: boolean;
}

export interface PreviewStatus {
  visible: boolean;
  requested: PreviewMode | null;
  effective: PreviewMode | null;
  fallbackReason: string | null;
  native: NativePreviewState | null;
  desktopForeground: boolean | null;
}

export interface DesktopDiagnostics {
  monitors: MonitorInfo[];
  monitorError: string | null;
  preview: PreviewStatus;
}

export function getDesktopDiagnostics(): Promise<DesktopDiagnostics> {
  return invoke<DesktopDiagnostics>("get_desktop_diagnostics");
}

export function setPreviewSurface(enabled: boolean, mode: PreviewMode): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("set_preview_surface", { enabled, mode });
}

export const widgetColors = ["violet", "blue", "green", "neutral"] as const;
export type WidgetColor = (typeof widgetColors)[number];

export const widgetKinds = ["clock", "cpu", "ram", "gpu", "temperature", "network", "storage", "media"] as const;
export type WidgetKind = (typeof widgetKinds)[number];
export const metricStyles = ["graph", "ring", "bar"] as const;
export type MetricStyle = (typeof metricStyles)[number];
export const temperatureSources = ["gpu", "thermalZone"] as const;
export type TemperatureSource = (typeof temperatureSources)[number];

export interface WidgetConfig {
  id: number;
  kind: WidgetKind;
  name?: string;
  enabled: boolean;
  monitor: string;
  x: number;
  y: number;
  width: number;
  height: number;
  mode: PreviewMode;
  opacity: number;
  color: WidgetColor;
  locale: "en" | "fr";
  hour24: boolean;
  seconds: boolean;
  date: boolean;
  refreshSeconds: 1 | 2 | 5;
  metricStyle: MetricStyle;
  temperatureSource?: TemperatureSource;
  networkInterface?: string;
  storageVolume?: string | null;
  storageView?: "capacity" | "activity" | "combined";
  storageDensity?: "compact" | "expanded";
  mediaSource?: string;
  mediaDensity?: "compact" | "expanded";
  mediaControls?: boolean;
}

export interface WidgetLayout {
  schemaVersion: number;
  widgets: WidgetConfig[];
}

export interface WidgetPlacement {
  monitor: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WidgetRuntime {
  id: number;
  placement: WidgetPlacement | null;
  error: string | null;
  warning: "promotionDeferred" | null;
  surfaceLabel: string | null;
}

export interface WidgetSnapshot {
  layout: WidgetLayout;
  editing: boolean;
  individualRenderer: boolean;
  surfaceCount: number;
  activeCount: number;
  maxWidgets: number;
  monitors: MonitorInfo[];
  runtime: WidgetRuntime[];
}

export function getWidgets(): Promise<WidgetSnapshot> {
  return invoke<WidgetSnapshot>("get_widgets");
}

export function saveWidgets(layout: WidgetLayout): Promise<WidgetSnapshot> {
  return invoke<WidgetSnapshot>("save_widgets", { layout });
}

export function editWidgets(editing: boolean, commit = false, snap = true): Promise<WidgetSnapshot> {
  return invoke<WidgetSnapshot>("edit_widgets", { editing, commit, snap });
}

export interface IoSources {
  interfaces: { id: string; label: string; connected: boolean }[] | null;
  volumes: string[] | null;
  automaticInterface: string | null;
}

export function getIoSources(): Promise<IoSources> {
  return invoke<IoSources>("get_io_sources");
}

export interface MediaSources {
  available: boolean;
  current: string | null;
  sources: string[];
}

export function getMediaSources(): Promise<MediaSources> {
  return invoke<MediaSources>("get_media_sources");
}

export type DockItem = "explorer" | "settings";

export interface DockConfig {
  schemaVersion: number;
  enabled: boolean;
  monitor: string;
  items: DockItem[];
  locale: "en" | "fr";
  opacity: number;
}

export interface DockSnapshot {
  config: DockConfig;
  monitors: MonitorInfo[];
  active: boolean;
  effectiveMonitor: string | null;
  error: string | null;
}

export function getDock(): Promise<DockSnapshot> {
  return invoke<DockSnapshot>("get_dock");
}

export function saveDock(config: DockConfig): Promise<DockSnapshot> {
  return invoke<DockSnapshot>("save_dock", { config });
}
