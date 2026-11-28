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
