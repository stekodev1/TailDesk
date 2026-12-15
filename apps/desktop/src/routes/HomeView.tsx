import {
  Check,
  CheckCircle2,
  Clipboard,
  Copy,
  Eye,
  Folder,
  Grid2x2,
  HelpCircle,
  KeyRound,
  Laptop,
  Link2,
  List,
  Minus,
  Monitor,
  MousePointer2,
  Play,
  Plus,
  RefreshCw,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Square,
  Star,
  Terminal as TerminalIcon,
  Trash2,
  X,
} from "lucide-react";
import type { MouseEvent as ReactMouseEvent } from "react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { AddressBar } from "@/components/ui/AddressBar";
import { Button } from "@/components/ui/Button";
import { DeviceCard, DeviceRow } from "@/components/ui/DeviceCard";
import { LogoMark, Wordmark } from "@/components/ui/Logo";
import { IS_MACOS } from "@/lib/platform";
import {
  ClipboardHubPage,
  CursorKvmPage,
  FilesHubPage,
  RemoteTerminalPage,
  ScreenHubPage,
} from "@/routes/DeskPages";
import {
  DeviceModules,
  fetchLocalDevice,
  fetchRealPeers,
  getPairingCode,
  isTauriRuntime,
  listPairedDevices,
  pairDevice,
  PairedDevice,
  PeerDevice,
  resolvePairingCode,
  rotatePairingCode,
  unpairDevice,
  updatePairedModules,
} from "@/lib/tauri";
import { HomeTab, useAppStore } from "@/stores/useAppStore";

interface SystemPermissions {
  os: string;
  screen_recording: boolean;
  accessibility: boolean;
  firewall_rule_ok: boolean;
}

export function TitleBar() {
  const minimize = async () => {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  };
  const toggleMax = async () => {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().toggleMaximize();
  };
  const close = async () => {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  };

  if (IS_MACOS) {
    // Native Apple macOS unified titlebar: leaves space on the left for real macOS traffic lights (● ● ●)
    return (
      <header
        data-tauri-drag-region
        onDoubleClick={() => void toggleMax()}
        className="relative flex h-11 shrink-0 select-none items-center justify-center border-b border-border-subtle bg-bg-surface/90 px-4 pl-[78px] backdrop-blur-xl"
      >
        <div
          data-tauri-drag-region
          className="pointer-events-none flex items-center gap-2"
        >
          <LogoMark className="h-5 w-5" />
          <Wordmark className="text-[14px]" />
        </div>
      </header>
    );
  }

  // Native Windows 11 Fluent titlebar: brand on left, flush Windows caption controls on right
  return (
    <header
      data-tauri-drag-region
      onDoubleClick={() => void toggleMax()}
      className="flex h-10 shrink-0 select-none items-center justify-between border-b border-border-subtle bg-bg-surface pl-3"
    >
      <div data-tauri-drag-region className="flex items-center gap-2">
        <LogoMark className="h-5 w-5" />
        <Wordmark className="text-[14px]" />
      </div>
      <div className="flex h-full items-stretch">
        <button
          type="button"
          aria-label="Minimizar"
          onClick={() => void minimize()}
          className="inline-flex h-full w-11 items-center justify-center text-text-secondary transition-colors hover:bg-bg-elevated hover:text-text-primary"
        >
          <Minus className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          aria-label="Maximizar"
          onClick={() => void toggleMax()}
          className="inline-flex h-full w-11 items-center justify-center text-text-secondary transition-colors hover:bg-bg-elevated hover:text-text-primary"
        >
          <Square className="h-3 w-3" />
        </button>
        <button
          type="button"
          aria-label="Cerrar"
          onClick={() => void close()}
          className="inline-flex h-full w-11 items-center justify-center text-text-secondary transition-colors hover:bg-danger hover:text-white"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </header>
  );
}

export function HomeView() {
  const { t } = useTranslation();
  const {
    localDevice,
    peers,
    homeTab,
    viewMode,
    setHomeTab,
    setViewMode,
    openSettings,
    setLocalDevice,
    setPeers,
    startSession,
    toggleFavorite,
    addPeer,
    setShowOnboarding,
  } = useAppStore();

  const [showAdd, setShowAdd] = useState(false);
  const [newAlias, setNewAlias] = useState("");
  const [newAddr, setNewAddr] = useState("");
  const [perms, setPerms] = useState<SystemPermissions | null>(null);
  const [dismissPerms, setDismissPerms] = useState(false);
  const [ctxMenu, setCtxMenu] = useState<{ x: number; y: number; peer: PeerDevice } | null>(null);

  // Aurora Desk: active feature page + 6-digit pairing & modular paired devices
  const [deskPage, setDeskPage] = useState<
    "overview" | "cursor" | "screen" | "clipboard" | "files" | "terminal"
  >("overview");
  const [pairingCode, setPairingCode] = useState("••• •••");
  const [copiedCode, setCopiedCode] = useState(false);
  const [pairedDevices, setPairedDevices] = useState<PairedDevice[]>([]);
  const [pairModal, setPairModal] = useState<{ ip: string; name: string; os: string } | null>(null);
  const [pairCodeInput, setPairCodeInput] = useState("");
  const [pairErr, setPairErr] = useState<string | null>(null);
  const [pairingBusy, setPairingBusy] = useState(false);
  const [codeLookupMsg, setCodeLookupMsg] = useState<string | null>(null);
  const [codeLookupBusy, setCodeLookupBusy] = useState(false);

  useEffect(() => {
    const close = () => setCtxMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setCtxMenu(null);
    };
    window.addEventListener("click", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const handlePeerContextMenu = (e: ReactMouseEvent, peer: PeerDevice) => {
    setCtxMenu({ x: e.clientX, y: e.clientY, peer });
  };

  const refreshPermissions = async () => {
    if (!isTauriRuntime()) return;
    const { invoke } = await import("@tauri-apps/api/core");
    const p = await invoke<SystemPermissions>("get_system_permissions");
    setPerms(p);
  };

  useEffect(() => {
    void refreshPermissions();
    void getPairingCode().then(setPairingCode);
    void listPairedDevices().then(setPairedDevices);
    const timer = window.setInterval(() => {
      void fetchRealPeers().then(setPeers);
    }, 5000);
    return () => window.clearInterval(timer);
  }, [setPeers]);

  const handleToggleModule = async (dev: PairedDevice, key: keyof DeviceModules) => {
    const next: DeviceModules = { ...dev.modules, [key]: !dev.modules[key] };
    const updated = await updatePairedModules(dev.id, next);
    setPairedDevices(updated);
  };

  const handleLaunchPaired = (dev: PairedDevice, openFiles = false) => {
    startSession(
      {
        id: dev.id,
        formatted_id: dev.ip,
        name: dev.name,
        os: (dev.os as PeerDevice["os"]) || "windows",
        route: "lan_direct",
        rtt_ms: 2,
        ip: dev.ip,
        fingerprint: "PAIRED",
      },
      false,
      openFiles
    );
  };

  const openPerm = async (kind: string) => {
    if (!isTauriRuntime()) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("open_permission_settings", { kind });
    setTimeout(() => void refreshPermissions(), 2000);
  };

  const handleConnectQuery = async (target: string | PeerDevice) => {
    setCodeLookupMsg(null);
    if (typeof target !== "string") {
      startSession(target, false);
      return;
    }
    const cleanDigits = target.replace(/\s+/g, "");
    if (/^\d{6}$/.test(cleanDigits)) {
      setCodeLookupBusy(true);
      try {
        const resolved = await resolvePairingCode(cleanDigits);
        startSession(resolved, false);
      } catch (err) {
        setCodeLookupMsg(String(err));
      } finally {
        setCodeLookupBusy(false);
      }
      return;
    }
    startSession(
      {
        id: target,
        formatted_id: target,
        name: target,
        os: "windows",
        route: "lan_direct",
        rtt_ms: 2,
        ip: target,
        fingerprint: "TOFU",
      },
      false
    );
  };

  const visiblePeers = peers.filter((p) => {
    if (homeTab === "favorites") return p.favorite;
    if (homeTab === "recent") return p.recent;
    return true;
  });

  const tsPeers = visiblePeers.filter((p) => p.route !== "lan_direct");
  const lanPeers = visiblePeers.filter((p) => p.route === "lan_direct");

  const tabs: { id: HomeTab; label: string }[] = [
    { id: "network", label: t("tabs.network") },
    { id: "recent", label: t("tabs.recent") },
    { id: "favorites", label: t("tabs.favorites") },
    { id: "addressBook", label: t("tabs.addressBook") },
  ];

  return (
    <div className="flex flex-1 overflow-hidden">
      {/* Aurora Feature Sidebar 268px */}
      <aside className="flex w-[268px] shrink-0 flex-col justify-between overflow-y-auto border-r border-border-subtle bg-bg-surface/90 p-3.5 backdrop-blur-xl max-[1100px]:w-[228px]">
        <div className="space-y-4">
          {/* Primary Aurora Feature Navigation Rail */}
          <nav className="space-y-1">
            {(
              [
                { id: "overview", label: "Resumen", icon: Sparkles },
                { id: "cursor", label: "Cursor y teclado", icon: MousePointer2 },
                { id: "screen", label: "Pantalla 60 FPS", icon: Monitor },
                { id: "clipboard", label: "Portapapeles", icon: Clipboard },
                { id: "files", label: "Archivos", icon: Folder },
                { id: "terminal", label: "Terminal", icon: TerminalIcon },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              const active = deskPage === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setDeskPage(item.id)}
                  className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-[13.5px] font-medium transition-all ${
                    active
                      ? "bg-brand-subtle text-brand ring-1 ring-brand/30"
                      : "text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
                  }`}
                >
                  <Icon className="h-4 w-4 shrink-0" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>

          {/* UNIFIED THIS DEVICE + 6-DIGIT ACCESS CODE */}
          <div className="rounded-xl border border-brand/25 bg-bg-base/85 p-3.5">
            <div className="flex items-center justify-between">
              <span className="flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-[0.06em] text-brand">
                <KeyRound className="h-3.5 w-3.5" /> Tu código de acceso
              </span>
              <button
                type="button"
                title="Generar nuevo código"
                onClick={() => void rotatePairingCode().then(setPairingCode)}
                className="rounded p-1 text-text-tertiary hover:bg-bg-elevated hover:text-text-primary"
              >
                <RefreshCw className="h-3.5 w-3.5" />
              </button>
            </div>
            <div className="mt-1.5 flex items-center justify-between gap-2">
              <span className="font-mono text-[24px] font-bold tracking-[0.14em] text-text-primary">
                {pairingCode}
              </span>
              <button
                type="button"
                onClick={() => {
                  void navigator.clipboard.writeText(pairingCode.replace(/\s+/g, ""));
                  setCopiedCode(true);
                  setTimeout(() => setCopiedCode(false), 1500);
                }}
                className="rounded-md p-1.5 text-text-secondary hover:bg-bg-elevated hover:text-brand"
                aria-label="Copiar código"
              >
                {copiedCode ? <Check className="h-4 w-4 text-success" /> : <Copy className="h-4 w-4" />}
              </button>
            </div>
            <div className="mt-2 border-t border-border-subtle pt-2">
              <div className="truncate text-[12.5px] font-semibold text-text-primary">
                {localDevice.device_name}
              </div>
              <div className="mt-0.5 space-y-0.5 font-mono text-[11px] text-text-tertiary">
                {localDevice.lan_ip && <div>{localDevice.lan_ip} · LAN</div>}
                {localDevice.tailscale_ip && <div>{localDevice.tailscale_ip} · Tailscale</div>}
              </div>
            </div>
          </div>

          {/* Compact Connection Status Pill */}
          <div className="flex items-center justify-between rounded-lg border border-border-subtle bg-bg-base/70 px-3 py-2 text-[12px]">
            <span className="flex items-center gap-2 font-medium text-text-primary">
              <span
                className={`h-2 w-2 rounded-full ${localDevice.tailscale_running ? "bg-success" : "bg-brand"}`}
              />
              {localDevice.tailscale_running ? "LAN + Tailscale" : "Red local lista"}
            </span>
            <span className="font-mono text-[11px] text-text-tertiary">UDP 47800</span>
          </div>
        </div>

        {/* Footer nav */}
        <div className="space-y-1 border-t border-border-subtle pt-3">
          <div className="flex items-center justify-between gap-1">
            <Button variant="ghost" size="sm" onClick={() => openSettings("general")}>
              <Settings className="h-4 w-4" />
              {t("app.settings")}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setShowOnboarding(true)}>
              <HelpCircle className="h-4 w-4" />
              {t("app.help")}
            </Button>
          </div>
          <div className="flex items-center justify-between px-2 pt-1 font-mono text-[11px] text-text-tertiary">
            <span>v{localDevice.version}</span>
            <span>P2P · TLS 1.3</span>
          </div>
        </div>
      </aside>

      {/* Main Content — Aurora Desk Overview & Feature Pages */}
      <main className="flex-1 overflow-y-auto bg-bg-base bg-[radial-gradient(ellipse_at_top_left,rgba(45,212,191,0.10),transparent_52%),radial-gradient(ellipse_at_bottom_right,rgba(124,92,255,0.10),transparent_52%)] p-6">
        <div className="mx-auto max-w-5xl space-y-6">
          {deskPage === "cursor" && (
            <CursorKvmPage
              peers={peers}
              paired={pairedDevices}
              localName={localDevice.device_name}
              onStartControl={(p) => startSession(p, false)}
            />
          )}
          {deskPage === "screen" && (
            <ScreenHubPage
              peers={peers}
              paired={pairedDevices}
              onOpenScreen={(p) => startSession(p, false)}
              onViewOnly={(p) => startSession(p, true)}
            />
          )}
          {deskPage === "clipboard" && <ClipboardHubPage />}
          {deskPage === "files" && (
            <FilesHubPage
              peers={peers}
              paired={pairedDevices}
              onOpenFiles={(p) => startSession(p, false, true)}
            />
          )}
          {deskPage === "terminal" && <RemoteTerminalPage />}

          {deskPage === "overview" && (
            <>
              {/* Aurora Hero Header */}
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <div className="inline-flex items-center gap-1.5 rounded-full border border-brand/30 bg-brand-subtle px-2.5 py-0.5 text-[11px] font-semibold text-brand">
                <Sparkles className="h-3 w-3" /> Escritorio Unificado P2P · 60 FPS GPU
              </div>
              <h1 className="mt-1.5 text-[24px] font-bold tracking-[-0.02em] text-text-primary">
                ¿Qué quieres compartir entre tus equipos?
              </h1>
            </div>
            <Button
              variant="primary"
              size="sm"
              onClick={() => {
                setPairErr(null);
                setPairCodeInput("");
                setPairModal({ ip: "", name: "", os: "macos" });
              }}
            >
              <Link2 className="h-4 w-4" /> Emparejar con código
            </Button>
          </div>

          {/* Paired Unified Desk Cards ("Only what you turn on") */}
          {pairedDevices.length > 0 && (
            <section className="space-y-3">
              <div className="flex items-center justify-between">
                <h2 className="text-[12px] font-semibold uppercase tracking-[0.06em] text-brand">
                  Equipos emparejados ({pairedDevices.length})
                </h2>
              </div>
              <div className="grid gap-4 md:grid-cols-2">
                {pairedDevices.map((dev) => (
                  <div
                    key={dev.id}
                    className="rounded-xl border border-border-strong bg-bg-surface/90 p-4 shadow-[var(--shadow-sm)] backdrop-blur-md transition-all hover:border-brand/50"
                  >
                    <div className="flex items-center justify-between gap-3">
                      <div className="flex items-center gap-3">
                        <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-brand-subtle text-brand">
                          {dev.os === "macos" ? <Laptop className="h-5 w-5" /> : <Monitor className="h-5 w-5" />}
                        </div>
                        <div>
                          <div className="text-[15px] font-semibold text-text-primary">{dev.name}</div>
                          <div className="font-mono text-[12px] text-text-tertiary">{dev.ip}</div>
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <Button variant="primary" size="sm" onClick={() => handleLaunchPaired(dev, false)}>
                          <Play className="h-3.5 w-3.5" /> Abrir
                        </Button>
                        <Button
                          variant="icon"
                          size="sm"
                          aria-label="Desemparejar"
                          onClick={() => void unpairDevice(dev.id).then(setPairedDevices)}
                        >
                          <Trash2 className="h-4 w-4 text-text-tertiary hover:text-danger" />
                        </Button>
                      </div>
                    </div>

                    {/* Modular feature toggles */}
                    <div className="mt-3.5 grid grid-cols-2 gap-2">
                      <button
                        type="button"
                        onClick={() => void handleToggleModule(dev, "screen")}
                        className={`flex items-center justify-between rounded-lg border px-2.5 py-2 text-[12px] font-medium transition-colors ${
                          dev.modules.screen
                            ? "border-brand/40 bg-brand-subtle text-text-primary"
                            : "border-border-subtle bg-bg-base text-text-tertiary"
                        }`}
                      >
                        <span className="flex items-center gap-1.5">
                          <Monitor className="h-3.5 w-3.5 text-brand" /> Pantalla 60 FPS
                        </span>
                        <span className={`h-2 w-2 rounded-full ${dev.modules.screen ? "bg-success" : "bg-text-disabled"}`} />
                      </button>

                      <button
                        type="button"
                        onClick={() => void handleToggleModule(dev, "clipboard")}
                        className={`flex items-center justify-between rounded-lg border px-2.5 py-2 text-[12px] font-medium transition-colors ${
                          dev.modules.clipboard
                            ? "border-brand/40 bg-brand-subtle text-text-primary"
                            : "border-border-subtle bg-bg-base text-text-tertiary"
                        }`}
                      >
                        <span className="flex items-center gap-1.5">
                          <Clipboard className="h-3.5 w-3.5 text-brand" /> Portapapeles
                        </span>
                        <span className={`h-2 w-2 rounded-full ${dev.modules.clipboard ? "bg-success" : "bg-text-disabled"}`} />
                      </button>

                      <button
                        type="button"
                        onClick={() => void handleToggleModule(dev, "kvm")}
                        className={`flex items-center justify-between rounded-lg border px-2.5 py-2 text-[12px] font-medium transition-colors ${
                          dev.modules.kvm
                            ? "border-accent/40 bg-accent/10 text-text-primary"
                            : "border-border-subtle bg-bg-base text-text-tertiary"
                        }`}
                      >
                        <span className="flex items-center gap-1.5">
                          <MousePointer2 className="h-3.5 w-3.5 text-accent" /> Ratón/Teclado
                        </span>
                        <span className={`h-2 w-2 rounded-full ${dev.modules.kvm ? "bg-success" : "bg-text-disabled"}`} />
                      </button>

                      <button
                        type="button"
                        onClick={() => handleLaunchPaired(dev, true)}
                        className="flex items-center justify-between rounded-lg border border-border-subtle bg-bg-base px-2.5 py-2 text-[12px] font-medium text-text-secondary hover:border-brand/40 hover:text-text-primary"
                      >
                        <span className="flex items-center gap-1.5">
                          <Folder className="h-3.5 w-3.5 text-brand" /> Archivos
                        </span>
                        <span className="text-[11px] text-brand">Abrir →</span>
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}
          {/* OS-adapted 1-click permissions assistant (macOS Screen/Accessibility or Windows Firewall) */}
          {!dismissPerms && perms?.os === "macos" && (!perms.screen_recording || !perms.accessibility) && (
            <div className="rounded-lg border border-warning/40 bg-bg-surface p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2 text-[14px] font-semibold text-warning">
                  <ShieldCheck className="h-4 w-4" />
                  Permisos de macOS necesarios para controlar este Mac remotamente
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => {
                      if (!isTauriRuntime()) return;
                      void import("@tauri-apps/api/core").then(({ invoke }) => invoke("restart_app"));
                    }}
                  >
                    <RefreshCw className="h-3.5 w-3.5" /> Reiniciar TailDesk
                  </Button>
                  <Button variant="ghost" size="sm" onClick={() => void refreshPermissions()}>
                    Comprobar
                  </Button>
                  <Button
                    variant="icon"
                    size="sm"
                    aria-label="Ocultar aviso"
                    onClick={() => setDismissPerms(true)}
                  >
                    <X className="h-4 w-4" />
                  </Button>
                </div>
              </div>
              <div className="mt-3 grid gap-2 sm:grid-cols-2">
                <div className="flex items-center justify-between rounded-md border border-border-subtle bg-bg-base px-3 py-2 text-[13px]">
                  <span className="flex items-center gap-2">
                    {perms.screen_recording ? (
                      <CheckCircle2 className="h-4 w-4 text-success" />
                    ) : (
                      <ShieldAlert className="h-4 w-4 text-warning" />
                    )}
                    Grabación de pantalla
                  </span>
                  {!perms.screen_recording && (
                    <Button variant="primary" size="sm" onClick={() => void openPerm("screen")}>
                      Activar
                    </Button>
                  )}
                </div>
                <div className="flex items-center justify-between rounded-md border border-border-subtle bg-bg-base px-3 py-2 text-[13px]">
                  <span className="flex items-center gap-2">
                    {perms.accessibility ? (
                      <CheckCircle2 className="h-4 w-4 text-success" />
                    ) : (
                      <ShieldAlert className="h-4 w-4 text-warning" />
                    )}
                    Accesibilidad (ratón/teclado)
                  </span>
                  {!perms.accessibility && (
                    <Button variant="primary" size="sm" onClick={() => void openPerm("accessibility")}>
                      Activar
                    </Button>
                  )}
                </div>
              </div>
              <p className="mt-2.5 text-[12px] text-text-tertiary">
                Si ya aparece activado en Ajustes del Sistema (por ejemplo tras actualizar TailDesk), quita TailDesk con «−», añádelo de nuevo con «+» y pulsa <strong>Reiniciar TailDesk</strong>.
              </p>
            </div>
          )}

          {perms?.os === "windows" && !perms.firewall_rule_ok && (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-brand/30 bg-bg-surface px-4 py-3 text-[13px]">
              <span className="flex items-center gap-2 text-text-primary">
                <ShieldCheck className="h-4 w-4 text-brand" />
                Para aceptar conexiones entrantes en Windows, permite el puerto UDP 47800 en el Firewall.
              </span>
              <div className="flex items-center gap-2">
                <Button variant="primary" size="sm" onClick={() => void openPerm("firewall")}>
                  Permitir UDP 47800
                </Button>
                <Button variant="ghost" size="sm" onClick={() => void refreshPermissions()}>
                  Comprobar
                </Button>
              </div>
            </div>
          )}

          <AddressBar peers={peers} onConnect={(q) => void handleConnectQuery(q)} />
          {(codeLookupBusy || codeLookupMsg) && (
            <div
              className={`rounded-lg border px-3.5 py-2 text-[12.5px] ${
                codeLookupBusy
                  ? "border-brand/30 bg-brand-subtle/40 text-text-primary"
                  : "border-danger/30 bg-danger/10 text-danger"
              }`}
            >
              {codeLookupBusy
                ? "Buscando equipo con ese código en LAN y Tailscale..."
                : codeLookupMsg}
            </div>
          )}

          {/* Tabs + View Switcher */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle pb-2">
            <div className="flex items-center gap-1" role="tablist">
              {tabs.map((tab) => {
                const active = homeTab === tab.id;
                return (
                  <button
                    key={tab.id}
                    role="tab"
                    aria-selected={active}
                    onClick={() => setHomeTab(tab.id)}
                    className={`relative px-3 py-2 text-[14px] font-medium transition-colors duration-base ${
                      active ? "text-text-primary" : "text-text-secondary hover:text-text-primary"
                    }`}
                  >
                    {tab.label}
                    {active && (
                      <span className="absolute bottom-[-9px] left-0 right-0 h-[2px] bg-brand" />
                    )}
                  </button>
                );
              })}
            </div>

            <div className="flex items-center gap-1">
              {homeTab === "addressBook" && (
                <Button variant="primary" size="sm" onClick={() => setShowAdd(true)}>
                  <Plus className="h-4 w-4" />
                  {t("actions.addDevice")}
                </Button>
              )}
              <Button
                variant="icon"
                size="sm"
                aria-label="Vista cuadrícula"
                onClick={() => setViewMode("grid")}
                className={viewMode === "grid" ? "bg-bg-elevated text-brand" : ""}
              >
                <Grid2x2 className="h-4 w-4" />
              </Button>
              <Button
                variant="icon"
                size="sm"
                aria-label="Vista lista"
                onClick={() => setViewMode("list")}
                className={viewMode === "list" ? "bg-bg-elevated text-brand" : ""}
              >
                <List className="h-4 w-4" />
              </Button>
              <Button
                variant="icon"
                size="sm"
                aria-label={t("actions.refresh")}
                onClick={() => {
                  void fetchLocalDevice().then(setLocalDevice);
                  void fetchRealPeers().then(setPeers);
                }}
              >
                <RefreshCw className="h-4 w-4" />
              </Button>
            </div>
          </div>

          {/* TAILSCALE GROUP */}
          {tsPeers.length > 0 && (
            <section className="space-y-3">
              <h2 className="text-[12px] font-semibold uppercase tracking-[0.06em] text-text-tertiary">
                {t("groups.tailscale")} ({tsPeers.length})
              </h2>
              {viewMode === "grid" ? (
                <div className="flex flex-wrap gap-4">
                  {tsPeers.map((peer) => (
                    <DeviceCard
                      key={peer.id}
                      peer={peer}
                      onConnect={() => startSession(peer, false)}
                      onViewOnly={() => startSession(peer, true)}
                      onFiles={() => startSession(peer, false, true)}
                      onToggleFavorite={() => toggleFavorite(peer.id)}
                      onContextMenu={handlePeerContextMenu}
                    />
                  ))}
                </div>
              ) : (
                <div className="space-y-2">
                  {tsPeers.map((peer) => (
                    <DeviceRow
                      key={peer.id}
                      peer={peer}
                      onConnect={() => startSession(peer, false)}
                      onViewOnly={() => startSession(peer, true)}
                      onContextMenu={handlePeerContextMenu}
                    />
                  ))}
                </div>
              )}
            </section>
          )}

          {/* LAN GROUP */}
          {lanPeers.length > 0 && (
            <section className="space-y-3">
              <h2 className="text-[12px] font-semibold uppercase tracking-[0.06em] text-text-tertiary">
                {t("groups.lan")} ({lanPeers.length})
              </h2>
              {viewMode === "grid" ? (
                <div className="flex flex-wrap gap-4">
                  {lanPeers.map((peer) => (
                    <DeviceCard
                      key={peer.id}
                      peer={peer}
                      onConnect={() => startSession(peer, false)}
                      onViewOnly={() => startSession(peer, true)}
                      onFiles={() => startSession(peer, false, true)}
                      onToggleFavorite={() => toggleFavorite(peer.id)}
                      onContextMenu={handlePeerContextMenu}
                    />
                  ))}
                </div>
              ) : (
                <div className="space-y-2">
                  {lanPeers.map((peer) => (
                    <DeviceRow
                      key={peer.id}
                      peer={peer}
                      onConnect={() => startSession(peer, false)}
                      onViewOnly={() => startSession(peer, true)}
                      onContextMenu={handlePeerContextMenu}
                    />
                  ))}
                </div>
              )}
            </section>
          )}
            </>
          )}
        </div>
      </main>

      {/* Custom TailDesk right-click context menu */}
      {ctxMenu && (
        <div
          style={{ left: ctxMenu.x, top: ctxMenu.y }}
          className="fixed z-[400] min-w-[190px] rounded-lg border border-border-strong bg-bg-elevated p-1.5 shadow-[var(--shadow-lg)]"
          onClick={(e) => e.stopPropagation()}
        >
          <div className="border-b border-border-subtle px-2.5 py-1.5 text-[12px] font-semibold text-text-secondary">
            {ctxMenu.peer.name}
          </div>
          <button
            type="button"
            onClick={() => {
              startSession(ctxMenu.peer, false);
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-brand-subtle hover:text-brand"
          >
            <Play className="h-3.5 w-3.5" /> Conectar
          </button>
          <button
            type="button"
            onClick={() => {
              startSession(ctxMenu.peer, true);
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-bg-surface"
          >
            <Eye className="h-3.5 w-3.5" /> Solo ver
          </button>
          <button
            type="button"
            onClick={() => {
              startSession(ctxMenu.peer, false, true);
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-bg-surface"
          >
            <Folder className="h-3.5 w-3.5" /> Explorar archivos
          </button>
          <button
            type="button"
            onClick={() => {
              toggleFavorite(ctxMenu.peer.id);
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-bg-surface"
          >
            <Star className="h-3.5 w-3.5" /> {ctxMenu.peer.favorite ? "Quitar favorito" : "Añadir a favoritos"}
          </button>
          <button
            type="button"
            onClick={() => {
              setPairErr(null);
              setPairCodeInput("");
              setPairModal({
                ip: ctxMenu.peer.ip,
                name: ctxMenu.peer.name,
                os: ctxMenu.peer.os,
              });
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-bg-surface"
          >
            <Link2 className="h-3.5 w-3.5 text-brand" /> Emparejar con código
          </button>
          <button
            type="button"
            onClick={() => {
              void navigator.clipboard.writeText(ctxMenu.peer.ip);
              setCtxMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[13px] text-text-primary hover:bg-bg-surface"
          >
            <Copy className="h-3.5 w-3.5" /> Copiar IP ({ctxMenu.peer.ip})
          </button>
        </div>
      )}

      {/* 6-Digit Pairing Modal */}
      {pairModal && (
        <div className="fixed inset-0 z-[350] flex items-center justify-center bg-bg-overlay backdrop-blur-sm">
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!pairModal.ip.trim() || pairCodeInput.replace(/\s+/g, "").length < 6) return;
              setPairErr(null);
              setPairingBusy(true);
              try {
                await pairDevice(
                  pairModal.ip.trim(),
                  47800,
                  pairCodeInput.trim(),
                  pairModal.name.trim() || pairModal.ip.trim(),
                  pairModal.os
                );
                const updated = await listPairedDevices();
                setPairedDevices(updated);
                setPairModal(null);
              } catch (err) {
                setPairErr(String(err));
              } finally {
                setPairingBusy(false);
              }
            }}
            className="w-[430px] rounded-xl border border-border-strong bg-bg-elevated p-6 shadow-[var(--shadow-lg)]"
          >
            <div className="flex items-center gap-2.5">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-brand-subtle text-brand">
                <Link2 className="h-5 w-5" />
              </div>
              <div>
                <h3 className="text-[16px] font-semibold text-text-primary">Emparejar equipo</h3>
                <p className="text-[12px] text-text-secondary">
                  Introduce el código de 6 dígitos que aparece en el otro equipo
                </p>
              </div>
            </div>
            <div className="mt-4 space-y-3">
              <input
                value={pairModal.name}
                onChange={(e) => setPairModal({ ...pairModal, name: e.target.value })}
                placeholder="Nombre (p. ej. MacBook Pro)"
                className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
              />
              <input
                value={pairModal.ip}
                onChange={(e) => setPairModal({ ...pairModal, ip: e.target.value })}
                placeholder="IP LAN o Tailscale (p. ej. 192.168.1.50)"
                className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 font-mono text-[13px] text-text-primary"
              />
              <input
                autoFocus
                value={pairCodeInput}
                onChange={(e) => setPairCodeInput(e.target.value)}
                placeholder="Código de 6 dígitos (p. ej. 482 917)"
                className="h-11 w-full rounded-md border border-brand/50 bg-bg-sunken px-3 text-center font-mono text-[20px] font-bold tracking-[0.18em] text-text-primary outline-none focus:border-brand"
              />
            </div>
            {pairErr && <div className="mt-2.5 text-[13px] text-danger">{pairErr}</div>}
            <div className="mt-5 flex justify-end gap-2">
              <Button type="button" variant="ghost" onClick={() => setPairModal(null)}>
                Cancelar
              </Button>
              <Button type="submit" variant="primary" disabled={pairingBusy}>
                {pairingBusy ? "Verificando…" : "Emparejar"}
              </Button>
            </div>
          </form>
        </div>
      )}

      {/* Add device modal */}
      {showAdd && (
        <div className="fixed inset-0 z-[300] flex items-center justify-center bg-bg-overlay backdrop-blur-sm">
          <div className="w-[440px] rounded-xl border border-border-subtle bg-bg-elevated p-6 shadow-[var(--shadow-lg)]">
            <h3 className="text-[16px] font-semibold text-text-primary">{t("actions.addDevice")}</h3>
            <div className="mt-4 space-y-3">
              <input
                value={newAlias}
                onChange={(e) => setNewAlias(e.target.value)}
                placeholder="Alias (p. ej. PC-Estudio)"
                className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[14px] text-text-primary"
              />
              <input
                value={newAddr}
                onChange={(e) => setNewAddr(e.target.value)}
                placeholder="ID, nombre MagicDNS o IP"
                className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[14px] text-text-primary"
              />
            </div>
            <div className="mt-6 flex justify-end gap-2">
              <Button variant="ghost" onClick={() => setShowAdd(false)}>
                {t("actions.cancel")}
              </Button>
              <Button
                variant="primary"
                onClick={() => {
                  if (!newAddr.trim()) return;
                  addPeer({
                    id: newAddr.replace(/\s+/g, ""),
                    formatted_id: newAddr,
                    name: newAlias.trim() || newAddr.trim(),
                    os: "windows",
                    route: "tailscale_direct",
                    rtt_ms: 15,
                    ip: newAddr.trim(),
                    fingerprint: "NEW1-0000-0000-0000",
                  });
                  setNewAlias("");
                  setNewAddr("");
                  setShowAdd(false);
                }}
              >
                {t("actions.addDevice")}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
