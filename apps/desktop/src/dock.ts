import { invoke } from "@tauri-apps/api/core";
import type { DockConfig, DockItem } from "./lib/native";
import "./dock.css";

const config = (
  window as Window & { __AETHER_DOCK__?: Pick<DockConfig, "items" | "locale" | "opacity"> }
).__AETHER_DOCK__;
const dock = document.getElementById("dock");

if (dock && config) {
  document.documentElement.lang = config.locale;
  dock.style.setProperty("--dock-opacity", String(config.opacity / 100));
  const labels =
    config.locale === "fr"
      ? { explorer: "Explorateur", settings: "Paramètres", failure: "Échec du lancement" }
      : { explorer: "Explorer", settings: "Settings", failure: "Launch failed" };
  const status = document.createElement("span");
  status.className = "status";
  status.setAttribute("role", "status");
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const icons: Record<DockItem, string> = { explorer: "▣", settings: "⚙" };
  for (const item of config.items) {
    const button = document.createElement("button");
    button.type = "button";
    button.title = labels[item];
    const icon = document.createElement("span");
    icon.className = "icon";
    icon.setAttribute("aria-hidden", "true");
    icon.textContent = icons[item];
    const label = document.createElement("span");
    label.className = "label";
    label.textContent = labels[item];
    button.append(icon, label);
    button.addEventListener("click", async () => {
      button.disabled = true;
      status.textContent = "";
      try {
        await invoke("launch_dock_item", { itemId: item });
      } catch {
        status.textContent = labels.failure;
      } finally {
        button.disabled = false;
      }
    });
    buttons.append(button);
  }
  dock.append(buttons, status);
}
