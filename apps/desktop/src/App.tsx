import { useEffect } from "react";
import i18n from "@/i18n";
import { applyPlatformDataset } from "@/lib/platform";
import { fetchConfig, fetchLocalDevice, fetchRealPeers } from "@/lib/tauri";
import { AnnotationOverlay } from "@/routes/AnnotationOverlay";
import { DesignCatalogView } from "@/routes/DesignCatalogView";
import { HomeView, TitleBar } from "@/routes/HomeView";
import { ActiveHostIndicator, IncomingRequestDialog, OnboardingDialog } from "@/routes/Overlays";
import { SessionView } from "@/routes/SessionView";
import { SettingsView } from "@/routes/SettingsView";
import { useAppStore } from "@/stores/useAppStore";

export default function App() {
  const isAnnotationOverlay =
    typeof window !== "undefined" && window.location.search.includes("overlay=annotations");
  const { route, setLocalDevice, setPeers, setConfig } = useAppStore();

  useEffect(() => {
    if (isAnnotationOverlay) return;
    applyPlatformDataset();
    void fetchLocalDevice().then(setLocalDevice);
    void fetchRealPeers().then(setPeers);
    void fetchConfig().then((cfg) => {
      setConfig(cfg);
      void i18n.changeLanguage(cfg.ui.language === "en" ? "en" : "es");
    });
  }, [isAnnotationOverlay, setLocalDevice, setPeers, setConfig]);

  useEffect(() => {
    if (isAnnotationOverlay) return;
    const onContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) {
        return;
      }
      e.preventDefault();
    };
    const onKeyDown = (e: KeyboardEvent) => {
      const k = e.key.toLowerCase();
      if (e.key === "F5" || ((e.ctrlKey || e.metaKey) && (k === "r" || k === "p"))) {
        e.preventDefault();
      }
    };
    window.addEventListener("contextmenu", onContextMenu);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("contextmenu", onContextMenu);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [isAnnotationOverlay]);

  if (isAnnotationOverlay) {
    return <AnnotationOverlay />;
  }

  return (
    <div className="flex h-full flex-col bg-bg-base text-text-primary">
      {route !== "session" && <TitleBar />}
      {route === "home" && <HomeView />}
      {route === "session" && <SessionView />}
      {route === "settings" && <SettingsView />}
      {route === "design" && <DesignCatalogView />}
      <IncomingRequestDialog />
      <ActiveHostIndicator />
      <OnboardingDialog />
    </div>
  );
}
