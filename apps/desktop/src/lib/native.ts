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

export interface DesktopDiagnostics {
  monitors: MonitorInfo[];
  monitorError: string | null;
  previewVisible: boolean;
}

export function getDesktopDiagnostics(): Promise<DesktopDiagnostics> {
  return invoke<DesktopDiagnostics>("get_desktop_diagnostics");
}

export function setPreviewSurface(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_preview_surface", { enabled });
}
