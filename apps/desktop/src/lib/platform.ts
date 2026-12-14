export type DesktopPlatform = "macos" | "windows" | "linux";

export function detectPlatform(): DesktopPlatform {
  if (typeof navigator === "undefined") return "windows";
  const ua = `${navigator.platform ?? ""} ${navigator.userAgent ?? ""}`.toLowerCase();
  if (ua.includes("mac") || ua.includes("darwin")) return "macos";
  if (ua.includes("linux")) return "linux";
  return "windows";
}

export const PLATFORM: DesktopPlatform = detectPlatform();
export const IS_MACOS = PLATFORM === "macos";
export const IS_WINDOWS = PLATFORM === "windows";

export function applyPlatformDataset(): void {
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("data-os", PLATFORM);
  }
}

export const MOD_LABEL = IS_MACOS ? "⌘" : "Ctrl";
export const ALT_LABEL = IS_MACOS ? "⌥" : "Alt";
export const METRICS_SHORTCUT = IS_MACOS ? "⌘⌥M" : "Ctrl+Alt+M";
export const TOOLBAR_SHORTCUT = IS_MACOS ? "⌘⌥T" : "Ctrl+Alt+T";
export const SPECIAL_KEY_LABEL = IS_MACOS ? "Enviar ⌘ Cmd" : "Enviar tecla Win";
