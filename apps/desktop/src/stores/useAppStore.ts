import { create } from "zustand";
import {
  AppConfig,
  DEFAULT_APP_CONFIG,
  DEMO_LOCAL_DEVICE,
  DEMO_PEERS,
  isTauriRuntime,
  LocalDeviceInfo,
  PeerDevice,
  persistRecentPeer,
  saveConfig,
} from "@/lib/tauri";

export type AppRoute = "home" | "session" | "settings" | "design";
export type HomeTab = "network" | "recent" | "favorites" | "addressBook";
export type ThemeMode = "dark" | "light" | "system";
export type QualityPreset = "speed" | "balanced" | "best" | "custom";
export type SettingsSection =
  | "general"
  | "security"
  | "display"
  | "audio"
  | "input"
  | "network"
  | "recording"
  | "privacy"
  | "advanced"
  | "about";

export interface SessionTab {
  peer: PeerDevice;
  viewOnly: boolean;
  connected: boolean;
  quality: QualityPreset;
  showMetrics: boolean;
  showFiles: boolean;
  showChat: boolean;
  whiteboard: boolean;
  recording: boolean;
}

interface AppStore {
  route: AppRoute;
  settingsSection: SettingsSection;
  theme: ThemeMode;
  language: "es" | "en";
  homeTab: HomeTab;
  viewMode: "grid" | "list";
  localDevice: LocalDeviceInfo;
  config: AppConfig;
  peers: PeerDevice[];
  activeSession: SessionTab | null;
  incomingPeer: PeerDevice | null;
  activeIncomingHost: PeerDevice | null;
  showOnboarding: boolean;
  unattendedEnabled: boolean;
  incomingPolicy: "accepting" | "unattended_only" | "blocked";
  setRoute: (r: AppRoute) => void;
  openSettings: (section?: SettingsSection) => void;
  setSettingsSection: (section: SettingsSection) => void;
  setTheme: (t: ThemeMode) => void;
  setLanguage: (l: "es" | "en") => void;
  setHomeTab: (t: HomeTab) => void;
  setViewMode: (m: "grid" | "list") => void;
  setLocalDevice: (d: LocalDeviceInfo) => void;
  setConfig: (c: AppConfig) => void;
  setPeers: (peers: PeerDevice[]) => void;
  toggleFavorite: (id: string) => void;
  addPeer: (p: PeerDevice) => void;
  startSession: (peer: PeerDevice, viewOnly?: boolean, openFiles?: boolean) => void;
  markSessionConnected: () => void;
  updateSession: (patch: Partial<SessionTab>) => void;
  closeSession: () => void;
  setIncomingPeer: (peer: PeerDevice | null) => void;
  acceptIncoming: () => void;
  disconnectIncomingHost: () => void;
  setShowOnboarding: (v: boolean) => void;
  setIncomingPolicy: (p: "accepting" | "unattended_only" | "blocked") => void;
}

export const useAppStore = create<AppStore>((set, get) => ({
  route: "home",
  settingsSection: "general",
  theme: "dark",
  language: "es",
  homeTab: "network",
  viewMode: "grid",
  localDevice: DEMO_LOCAL_DEVICE,
  config: DEFAULT_APP_CONFIG,
  peers: isTauriRuntime() ? [] : DEMO_PEERS,
  activeSession: null,
  incomingPeer: null,
  activeIncomingHost: null,
  showOnboarding: false,
  unattendedEnabled: false,
  incomingPolicy: "accepting",
  setRoute: (route) => set({ route }),
  openSettings: (section = "general") => set({ route: "settings", settingsSection: section }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  setTheme: (theme) => {
    const resolved =
      theme === "system"
        ? window.matchMedia("(prefers-color-scheme: light)").matches
          ? "light"
          : "dark"
        : theme;
    document.documentElement.setAttribute("data-theme", resolved);
    set({ theme });
  },
  setLanguage: (language) => set({ language }),
  setHomeTab: (homeTab) => set({ homeTab }),
  setViewMode: (viewMode) => set({ viewMode }),
  setLocalDevice: (localDevice) => set({ localDevice }),
  setConfig: (config) => {
    const resolved =
      config.ui.theme === "system"
        ? window.matchMedia("(prefers-color-scheme: light)").matches
          ? "light"
          : "dark"
        : config.ui.theme;
    document.documentElement.setAttribute("data-theme", resolved);
    set({
      config,
      theme: config.ui.theme,
      language: config.ui.language === "en" ? "en" : "es",
      unattendedEnabled: config.security.unattended_enabled,
      incomingPolicy: config.security.incoming_policy,
    });
  },
  setPeers: (peers) => set({ peers }),
  toggleFavorite: (id) =>
    set((s) => ({
      peers: s.peers.map((p) => (p.id === id ? { ...p, favorite: !p.favorite } : p)),
    })),
  addPeer: (peer) => set((s) => ({ peers: [peer, ...s.peers] })),
  startSession: (peer, viewOnly = false, openFiles = false) => {
    set({
      route: "session",
      activeSession: {
        peer,
        viewOnly,
        connected: false,
        quality: "balanced",
        showMetrics: false,
        showFiles: openFiles,
        showChat: false,
        whiteboard: false,
        recording: false,
      },
    });
  },
  markSessionConnected: () =>
    set((s) => {
      if (!s.activeSession) return s;
      const peer = s.activeSession.peer;
      void persistRecentPeer(peer);
      return {
        peers: s.peers.map((p) => (p.ip === peer.ip ? { ...p, recent: true } : p)),
        activeSession: { ...s.activeSession, connected: true },
      };
    }),
  updateSession: (patch) =>
    set((s) =>
      s.activeSession ? { activeSession: { ...s.activeSession, ...patch } } : s
    ),
  closeSession: () => set({ activeSession: null, route: "home" }),
  setIncomingPeer: (incomingPeer) => set({ incomingPeer }),
  acceptIncoming: () =>
    set((s) => ({
      activeIncomingHost: s.incomingPeer,
      incomingPeer: null,
    })),
  disconnectIncomingHost: () => set({ activeIncomingHost: null }),
  setShowOnboarding: (showOnboarding) => set({ showOnboarding }),
  setIncomingPolicy: (incomingPolicy) => {
    const nextConfig: AppConfig = {
      ...get().config,
      security: { ...get().config.security, incoming_policy: incomingPolicy },
    };
    set({ incomingPolicy, config: nextConfig });
    void saveConfig(nextConfig);
  },
}));
