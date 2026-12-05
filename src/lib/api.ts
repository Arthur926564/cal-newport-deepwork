// The only module that talks to the backend.
import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "../bindings/Settings";

export interface AppInfo {
  version: string;
  dataDir: string;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
};
