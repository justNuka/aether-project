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
