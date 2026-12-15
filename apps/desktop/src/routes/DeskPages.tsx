import { useEffect, useState } from "react";
import {
  Check,
  Clipboard,
  Copy,
  Eye,
  Folder,
  Laptop,
  Lock,
  Monitor,
  MousePointer2,
  Play,
  Send,
  Sparkles,
  Terminal as TerminalIcon,
  Unlock,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Toggle } from "@/components/ui/Primitives";
import { IS_MACOS } from "@/lib/platform";
import {
  isTauriRuntime,
  PairedDevice,
  PeerDevice,
  pushClipboardText,
  remoteExecShell,
} from "@/lib/tauri";

type EdgeSide = "left" | "right" | "top" | "bottom";

export function CursorKvmPage({
  peers,
  paired,
  localName,
  onStartControl,
}: {
  peers: PeerDevice[];
  paired: PairedDevice[];
  localName: string;
  onStartControl: (peer: PeerDevice) => void;
}) {
  const [side, setSide] = useState<EdgeSide>("right");
  const [edgeCrossing, setEdgeCrossing] = useState(false);
  const [cursorLock, setCursorLock] = useState(false);
  const [resistance, setResistance] = useState(120);
  const [speed, setSpeed] = useState(100);
  const [linkConnected, setLinkConnected] = useState(false);
  const [remoteActive, setRemoteActive] = useState(false);
  const [kvmError, setKvmError] = useState<string | null>(null);
  const [connectingLink, setConnectingLink] = useState(false);

  const target = paired[0]
    ? ({
        id: paired[0].id,
        formatted_id: paired[0].ip,
        name: paired[0].name,
        os: (paired[0].os as PeerDevice["os"]) || "macos",
        route: "lan_direct",
        rtt_ms: 2,
        ip: paired[0].ip,
        fingerprint: "PAIRED",
      } as PeerDevice)
    : peers[0];

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | null = null;
    void import("@tauri-apps/api/core").then(async ({ invoke }) => {
      const st = await invoke<{
        connected: boolean;
        kvm_enabled: boolean;
        kvm_edge: string;
        kvm_locked: boolean;
        kvm_resistance_ms: number;
        kvm_speed_pct: number;
      }>("get_desk_link_status");
      setLinkConnected(st.connected);
      setEdgeCrossing(st.kvm_enabled);
      setSide((st.kvm_edge as EdgeSide) || "right");
      setCursorLock(st.kvm_locked);
      setResistance(st.kvm_resistance_ms);
      setSpeed(st.kvm_speed_pct);
    });
    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      unlisten = await listen<{ remote_active: boolean }>("kvm-state", (ev) => {
        setRemoteActive(ev.payload.remote_active);
      });
    });
    return () => unlisten?.();
  }, []);

  const syncKvm = async (next: {
    enabled?: boolean;
    edge?: EdgeSide;
    locked?: boolean;
    resistanceMs?: number;
    speedPct?: number;
  }) => {
    const enabled = next.enabled ?? edgeCrossing;
    const edge = next.edge ?? side;
    const locked = next.locked ?? cursorLock;
    const resistanceMs = next.resistanceMs ?? resistance;
    const speedPct = next.speedPct ?? speed;

    setEdgeCrossing(enabled);
    setSide(edge);
    setCursorLock(locked);
    setResistance(resistanceMs);
    setSpeed(speedPct);
    setKvmError(null);

    if (!isTauriRuntime()) return;
    const { invoke } = await import("@tauri-apps/api/core");

    // If enabling KVM and no background QUIC link is active yet, connect automatically!
    if (enabled && !linkConnected && target) {
      setConnectingLink(true);
      try {
        await invoke("connect_session", { ip: target.ip, port: 47800, password: null });
        setLinkConnected(true);
      } catch (e) {
        setKvmError(String(e));
        setEdgeCrossing(false);
        setConnectingLink(false);
        return;
      } finally {
        setConnectingLink(false);
      }
    }

    const st = await invoke<{ connected: boolean }>("configure_kvm", {
      enabled,
      edge,
      locked,
      resistanceMs,
      speedPct,
    });
    setLinkConnected(st.connected);
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[24px] font-bold tracking-[-0.02em] text-text-primary">
          Un solo ratón y teclado
        </h1>
        <p className="mt-1 text-[14px] text-text-secondary">
          Coloca tu Mac y tu PC lado a lado y controla ambos con un único ratón y teclado.
        </p>
      </div>

      {/* Interactive Desk Arrangement Visual */}
      <div className="rounded-2xl border border-border-strong bg-bg-surface/80 p-6 backdrop-blur-md">
        <div className="mb-4 flex items-center justify-between">
          <span className="text-[13px] font-semibold text-text-primary">
            Posición del otro equipo respecto a {localName}
          </span>
          <div className="flex gap-1.5">
            {(["left", "right", "top", "bottom"] as EdgeSide[]).map((s) => (
              <button
                key={s}
                type="button"
                onClick={() => void syncKvm({ edge: s })}
                className={`rounded-lg px-3 py-1.5 text-[12px] font-medium transition-colors ${
                  side === s
                    ? "bg-brand-subtle text-brand ring-1 ring-brand/40"
                    : "bg-bg-base text-text-secondary hover:text-text-primary"
                }`}
              >
                {s === "left"
                  ? "Izquierda"
                  : s === "right"
                    ? "Derecha"
                    : s === "top"
                      ? "Arriba"
                      : "Abajo"}
              </button>
            ))}
          </div>
        </div>

        <div className="flex min-h-[190px] items-center justify-center rounded-xl border border-border-subtle bg-bg-sunken/80 p-6">
          <div
            className={`flex items-center gap-4 ${
              side === "left"
                ? "flex-row-reverse"
                : side === "top"
                  ? "flex-col-reverse"
                  : side === "bottom"
                    ? "flex-col"
                    : "flex-row"
            }`}
          >
            <div className="flex h-24 w-44 flex-col items-center justify-center rounded-xl border-2 border-brand bg-brand-subtle/30 shadow-[var(--shadow-glow-brand)]">
              <Monitor className="h-6 w-6 text-brand" />
              <span className="mt-1.5 text-[13px] font-semibold text-text-primary">{localName}</span>
              <span className="text-[11px] text-brand">Este equipo</span>
            </div>

            <div className="h-0.5 w-10 bg-gradient-to-r from-brand to-accent" />

            <div className="flex h-24 w-44 flex-col items-center justify-center rounded-xl border border-accent/60 bg-accent/10">
              <Laptop className="h-6 w-6 text-accent" />
              <span className="mt-1.5 max-w-[150px] truncate text-[13px] font-semibold text-text-primary">
                {target ? target.name : "Sin equipo emparejado"}
              </span>
              <span className="font-mono text-[11px] text-text-tertiary">
                {target ? target.ip : "Empareja en Resumen"}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* Controls */}
      {kvmError && (
        <div className="rounded-lg border border-danger/40 bg-danger/10 px-4 py-2.5 text-[13px] text-danger">
          {kvmError}
        </div>
      )}
      {linkConnected && edgeCrossing && (
        <div className="flex items-center justify-between rounded-xl border border-success/40 bg-success/10 px-4 py-2.5 text-[13px] text-success">
          <span>
            {remoteActive
              ? `● Controlando ${target?.name ?? "equipo remoto"} — mueve el ratón al borde opuesto o pulsa Scroll Lock para volver`
              : `● Enlace KVM activo (125 Hz) — empuja el ratón al borde ${side === "left" ? "izquierdo" : side === "right" ? "derecho" : side === "top" ? "superior" : "inferior"} para cruzar a ${target?.name ?? "tu otro equipo"}`}
          </span>
        </div>
      )}
      <div className="grid gap-4 md:grid-cols-2">
        <div className="space-y-4 rounded-xl border border-border-subtle bg-bg-surface/80 p-5">
          <Toggle
            checked={edgeCrossing}
            disabled={connectingLink}
            onChange={(v) => void syncKvm({ enabled: v })}
            label={connectingLink ? "Conectando enlace KVM…" : "Cruce por borde de pantalla (Real 125 Hz)"}
            description="Conecta por QUIC en segundo plano y pasa el puntero al empujar el borde elegido"
          />
          <div className="border-t border-border-subtle pt-4">
            <Toggle
              checked={cursorLock}
              onChange={(v) => void syncKvm({ locked: v })}
              label={`Bloqueo de cursor (${IS_MACOS ? "F14 / ⌘⌥L" : "Scroll Lock / Ctrl+Alt+L"})`}
              description="Mantiene el puntero fijo en la pantalla actual sin cruzar"
            />
          </div>
        </div>

        <div className="space-y-4 rounded-xl border border-border-subtle bg-bg-surface/80 p-5">
          <div>
            <div className="flex justify-between text-[13px]">
              <span className="font-medium text-text-primary">Resistencia del borde</span>
              <span className="font-mono text-brand">{resistance} ms</span>
            </div>
            <input
              type="range"
              min={0}
              max={400}
              step={20}
              value={resistance}
              onChange={(e) => void syncKvm({ resistanceMs: Number(e.target.value) })}
              className="mt-2 w-full accent-brand"
            />
          </div>
          <div>
            <div className="flex justify-between text-[13px]">
              <span className="font-medium text-text-primary">Velocidad del puntero remoto</span>
              <span className="font-mono text-brand">{speed}%</span>
            </div>
            <input
              type="range"
              min={50}
              max={200}
              value={speed}
              onChange={(e) => void syncKvm({ speedPct: Number(e.target.value) })}
              className="mt-2 w-full accent-brand"
            />
          </div>
          {target && (
            <Button
              variant="primary"
              className="w-full"
              onClick={() => onStartControl(target)}
            >
              {cursorLock ? <Lock className="h-4 w-4" /> : <Unlock className="h-4 w-4" />}
              <MousePointer2 className="h-4 w-4" />
              Controlar {target.name} ahora
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

export function ScreenHubPage({
  peers,
  paired,
  onOpenScreen,
  onViewOnly,
}: {
  peers: PeerDevice[];
  paired: PairedDevice[];
  onOpenScreen: (peer: PeerDevice) => void;
  onViewOnly: (peer: PeerDevice) => void;
}) {
  const [localMonitors, setLocalMonitors] = useState<
    { id: number; name: string; width: number; height: number; primary: boolean }[]
  >([]);
  const [selectedShareMonitor, setSelectedShareMonitor] = useState(0);
  const [shareAudio, setShareAudio] = useState(true);
  const [shareViewOnly, setShareViewOnly] = useState(true);
  const [sharingActive, setSharingActive] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) {
      setLocalMonitors([{ id: 0, name: "Pantalla principal", width: 1920, height: 1080, primary: true }]);
      return;
    }
    void import("@tauri-apps/api/core").then(async ({ invoke }) => {
      const [mons, st] = await Promise.all([
        invoke<{ id: number; name: string; width: number; height: number; primary: boolean }[]>(
          "list_local_monitors"
        ),
        invoke<{ active: boolean; monitor_id: number; share_audio: boolean; view_only: boolean }>(
          "get_screen_share_state"
        ),
      ]);
      setLocalMonitors(mons);
      setSelectedShareMonitor(mons.length === 1 ? mons[0].id : st.monitor_id);
      setShareAudio(st.share_audio);
      setShareViewOnly(st.view_only);
      setSharingActive(st.active);
    });
  }, []);

  const applyShareState = async (next: {
    active?: boolean;
    monitorId?: number;
    audio?: boolean;
    viewOnly?: boolean;
  }) => {
    const active = next.active ?? sharingActive;
    const monitorId = next.monitorId ?? selectedShareMonitor;
    const audio = next.audio ?? shareAudio;
    const viewOnly = next.viewOnly ?? shareViewOnly;
    setSharingActive(active);
    setSelectedShareMonitor(monitorId);
    setShareAudio(audio);
    setShareViewOnly(viewOnly);
    if (!isTauriRuntime()) return;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("set_screen_share_state", {
      active,
      monitorId,
      shareAudio: audio,
      viewOnly,
    });
  };

  const combined: PeerDevice[] = [
    ...paired.map(
      (d) =>
        ({
          id: d.id,
          formatted_id: d.ip,
          name: d.name,
          os: (d.os as PeerDevice["os"]) || "windows",
          route: "lan_direct",
          rtt_ms: 2,
          ip: d.ip,
          fingerprint: "PAIRED",
        }) as PeerDevice
    ),
    ...peers.filter((p) => !paired.some((d) => d.ip === p.ip)),
  ];

  return (
    <div className="space-y-6">
      <div>
        <div className="inline-flex items-center gap-1.5 rounded-full border border-brand/30 bg-brand-subtle px-2.5 py-0.5 text-[11px] font-semibold text-brand">
          <Sparkles className="h-3 w-3" /> 1080p · 60 FPS reales · WebCodecs GPU · Ultra baja latencia
        </div>
        <h1 className="mt-2 text-[24px] font-bold tracking-[-0.02em] text-text-primary">
          Compartir pantalla y vista remota
        </h1>
        <p className="mt-1 text-[14px] text-text-secondary">
          Comparte tu pantalla en 1080p 60 FPS con audio opcional (solo ver, sin ceder control) o abre la pantalla de tu otro equipo.
        </p>
      </div>

      {/* Compartir MI pantalla (auto-detecta 1 pantalla en Mac o múltiples en PC) */}
      <div className="rounded-2xl border border-brand/30 bg-bg-surface/90 p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-[15px] font-semibold text-text-primary">
              <Monitor className="h-4 w-4 text-brand" />
              Compartir mi pantalla (1080p 60 FPS)
              {sharingActive && (
                <span className="rounded-full bg-success/15 px-2.5 py-0.5 text-[11px] font-semibold text-success">
                  ● Compartiendo en vivo
                </span>
              )}
            </div>
            <p className="mt-0.5 text-[12.5px] text-text-secondary">
              {localMonitors.length <= 1
                ? `Pantalla única detectada (${localMonitors[0]?.width ?? 1920}×${localMonitors[0]?.height ?? 1080}) — lista para compartir.`
                : `${localMonitors.length} pantallas detectadas — elige cuál quieres compartir:`}
            </p>
          </div>
          <Button
            variant={sharingActive ? "danger" : "primary"}
            onClick={() => void applyShareState({ active: !sharingActive })}
          >
            <Play className="h-4 w-4" />
            {sharingActive ? "Detener compartición" : "Compartir pantalla"}
          </Button>
        </div>

        {/* Selector visual de monitores (solo si hay más de 1 pantalla, ej. PC con 3 monitores) */}
        {localMonitors.length > 1 && (
          <div className="mt-4 grid gap-2.5 sm:grid-cols-3">
            {localMonitors.map((m, idx) => {
              const active = selectedShareMonitor === m.id;
              return (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => void applyShareState({ monitorId: m.id })}
                  className={`flex items-center gap-3 rounded-xl border px-3.5 py-3 text-left transition-all ${
                    active
                      ? "border-brand bg-brand-subtle text-text-primary ring-1 ring-brand/40"
                      : "border-border-subtle bg-bg-base text-text-secondary hover:border-border-strong hover:text-text-primary"
                  }`}
                >
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-bg-elevated font-mono text-[14px] font-bold text-brand">
                    {idx + 1}
                  </div>
                  <div className="min-w-0">
                    <div className="truncate text-[13px] font-semibold">
                      Pantalla {idx + 1} {m.primary ? "(Principal)" : ""}
                    </div>
                    <div className="font-mono text-[11px] text-text-tertiary">
                      {m.width}×{m.height} · 60 FPS
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {/* Opciones: Compartir audio + Solo ver */}
        <div className="mt-4 grid gap-3 border-t border-border-subtle pt-4 sm:grid-cols-2">
          <Toggle
            checked={shareAudio}
            onChange={(v) => void applyShareState({ audio: v })}
            label="Compartir audio"
            description="Incluye el sonido de este equipo al compartir pantalla"
          />
          <Toggle
            checked={shareViewOnly}
            onChange={(v) => void applyShareState({ viewOnly: v })}
            label="Solo visualización (sin control)"
            description="El otro equipo puede ver tu pantalla pero no mover tu ratón ni teclado"
          />
        </div>
      </div>

      {combined.length === 0 ? (
        <div className="rounded-xl border border-border-subtle bg-bg-surface/80 p-8 text-center text-[14px] text-text-secondary">
          Abre TailDesk en tu otro equipo (Mac o Windows) para verlo aquí automáticamente.
        </div>
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {combined.map((peer) => (
            <div
              key={peer.id}
              className="rounded-2xl border border-border-strong bg-bg-surface/90 p-5 transition-all hover:border-brand/50"
            >
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-3">
                  <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-brand-subtle text-brand">
                    {peer.os === "macos" ? <Laptop className="h-5 w-5" /> : <Monitor className="h-5 w-5" />}
                  </div>
                  <div>
                    <div className="text-[16px] font-semibold text-text-primary">{peer.name}</div>
                    <div className="font-mono text-[12px] text-text-tertiary">
                      {peer.ip} · 1080p 60 FPS GPU
                    </div>
                  </div>
                </div>
              </div>
              <div className="mt-5 flex gap-2">
                <Button variant="primary" className="flex-1" onClick={() => onViewOnly(peer)}>
                  <Eye className="h-4 w-4" /> Ver pantalla (1080p 60)
                </Button>
                <Button variant="secondary" onClick={() => onOpenScreen(peer)}>
                  <Play className="h-4 w-4" /> Controlar
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function ClipboardHubPage() {
  const [autoSync, setAutoSync] = useState(true);
  const [draft, setDraft] = useState("");
  const [history, setHistory] = useState<{ text: string; from: string; time: string }[]>([]);
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | null = null;
    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      unlisten = await listen<{ text: string; from: string }>("session-clipboard-text", (ev) => {
        setHistory((prev) => [
          {
            text: ev.payload.text,
            from: ev.payload.from,
            time: new Date().toLocaleTimeString().slice(0, 5),
          },
          ...prev.slice(0, 14),
        ]);
      });
    });
    return () => unlisten?.();
  }, []);

  const handleSend = async () => {
    if (!draft.trim()) return;
    const txt = draft.trim();
    try {
      await pushClipboardText(txt);
      setHistory((prev) => [
        { text: txt, from: "local", time: new Date().toLocaleTimeString().slice(0, 5) },
        ...prev.slice(0, 14),
      ]);
      setDraft("");
      setStatus("Enviado al portapapeles del equipo remoto");
      setTimeout(() => setStatus(null), 2200);
    } catch (e) {
      setStatus(String(e));
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[24px] font-bold tracking-[-0.02em] text-text-primary">
          Portapapeles Universal
        </h1>
        <p className="mt-1 text-[14px] text-text-secondary">
          Copia en Windows y pega al instante en macOS (y viceversa) sobre el túnel QUIC cifrado.
        </p>
      </div>

      <div className="rounded-xl border border-border-subtle bg-bg-surface/80 p-5">
        <Toggle
          checked={autoSync}
          onChange={setAutoSync}
          label="Sincronización automática en segundo plano"
          description="Detecta cambios cada 800 ms con hash SHA-256 anti-bucles durante sesiones activas"
        />
      </div>

      <div className="rounded-xl border border-border-subtle bg-bg-surface/80 p-5 space-y-3">
        <div className="text-[13px] font-semibold text-text-primary">
          Enviar texto directo al portapapeles remoto
        </div>
        <div className="flex gap-2">
          <input
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder="Pega o escribe un texto, enlace o fragmento de código…"
            className="h-10 flex-1 rounded-lg border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary outline-none focus:border-brand"
          />
          <Button variant="primary" onClick={() => void handleSend()}>
            <Send className="h-4 w-4" /> Enviar
          </Button>
        </div>
        {status && <div className="text-[12px] text-brand">{status}</div>}
      </div>

      <div className="rounded-xl border border-border-subtle bg-bg-surface/80 p-5">
        <div className="mb-3 flex items-center gap-2 text-[13px] font-semibold text-text-primary">
          <Clipboard className="h-4 w-4 text-brand" /> Historial sincronizado ({history.length})
        </div>
        {history.length === 0 ? (
          <div className="py-6 text-center text-[13px] text-text-tertiary">
            Cuando copies texto durante una sesión activa aparecerá aquí automáticamente.
          </div>
        ) : (
          <div className="space-y-2">
            {history.map((item, idx) => (
              <div
                key={idx}
                className="flex items-center justify-between gap-3 rounded-lg border border-border-subtle bg-bg-base px-3 py-2"
              >
                <div className="min-w-0">
                  <div className="truncate font-mono text-[13px] text-text-primary">{item.text}</div>
                  <div className="text-[11px] text-text-tertiary">
                    {item.from === "remote" ? "Recibido del otro equipo" : "Enviado desde aquí"} · {item.time}
                  </div>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    void navigator.clipboard.writeText(item.text);
                    setCopiedIdx(idx);
                    setTimeout(() => setCopiedIdx(null), 1500);
                  }}
                >
                  {copiedIdx === idx ? <Check className="h-4 w-4 text-success" /> : <Copy className="h-4 w-4" />}
                </Button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

export function FilesHubPage({
  peers,
  paired,
  onOpenFiles,
}: {
  peers: PeerDevice[];
  paired: PairedDevice[];
  onOpenFiles: (peer: PeerDevice) => void;
}) {
  const combined: PeerDevice[] = [
    ...paired.map(
      (d) =>
        ({
          id: d.id,
          formatted_id: d.ip,
          name: d.name,
          os: (d.os as PeerDevice["os"]) || "windows",
          route: "lan_direct",
          rtt_ms: 2,
          ip: d.ip,
          fingerprint: "PAIRED",
        }) as PeerDevice
    ),
    ...peers.filter((p) => !paired.some((d) => d.ip === p.ip)),
  ];

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-[24px] font-bold tracking-[-0.02em] text-text-primary">
          Archivos compartidos (2 paneles)
        </h1>
        <p className="mt-1 text-[14px] text-text-secondary">
          Explora las carpetas de tu otro equipo y transfiere archivos directamente por QUIC cifrado.
        </p>
      </div>
      <div className="grid gap-4 md:grid-cols-2">
        {combined.map((peer) => (
          <div
            key={peer.id}
            className="flex items-center justify-between rounded-xl border border-border-strong bg-bg-surface/90 p-4"
          >
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-brand-subtle text-brand">
                <Folder className="h-5 w-5" />
              </div>
              <div>
                <div className="text-[15px] font-semibold text-text-primary">{peer.name}</div>
                <div className="font-mono text-[12px] text-text-tertiary">{peer.ip}</div>
              </div>
            </div>
            <Button variant="primary" size="sm" onClick={() => onOpenFiles(peer)}>
              Abrir 2 paneles →
            </Button>
          </div>
        ))}
      </div>
    </div>
  );
}

export function RemoteTerminalPage() {
  const [cmd, setCmd] = useState("");
  const [running, setRunning] = useState(false);
  const [logs, setLogs] = useState<{ cmd: string; out: string; err: string; code: number }[]>([]);

  const runCmd = async (input: string) => {
    if (!input.trim() || running) return;
    setRunning(true);
    try {
      const res = await remoteExecShell(input.trim());
      setLogs((prev) => [
        ...prev,
        { cmd: input.trim(), out: res.stdout, err: res.stderr, code: res.exit_code },
      ]);
      setCmd("");
    } catch (e) {
      setLogs((prev) => [...prev, { cmd: input.trim(), out: "", err: String(e), code: -1 }]);
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="flex h-full flex-col space-y-4">
      <div>
        <h1 className="text-[24px] font-bold tracking-[-0.02em] text-text-primary">
          Terminal Remota QUIC
        </h1>
        <p className="mt-1 text-[14px] text-text-secondary">
          Ejecuta comandos PowerShell (Windows) o zsh (macOS) directamente en el equipo remoto conectado.
        </p>
      </div>

      <div className="flex flex-wrap gap-2">
        {["hostname", "whoami", "uptime", "ls -la"].map((quick) => (
          <Button key={quick} variant="secondary" size="sm" onClick={() => void runCmd(quick)}>
            <TerminalIcon className="h-3.5 w-3.5 text-brand" /> {quick}
          </Button>
        ))}
      </div>

      <div className="flex-1 overflow-y-auto rounded-xl border border-border-strong bg-bg-sunken p-4 font-mono text-[12.5px]">
        {logs.length === 0 ? (
          <div className="text-text-tertiary">
            Conecta con un equipo (desde Resumen o Pantalla) y escribe cualquier comando abajo…
          </div>
        ) : (
          <div className="space-y-4">
            {logs.map((entry, idx) => (
              <div key={idx} className="space-y-1">
                <div className="flex items-center justify-between text-brand">
                  <span>$ {entry.cmd}</span>
                  <span className={entry.code === 0 ? "text-success" : "text-danger"}>
                    exit {entry.code}
                  </span>
                </div>
                {entry.out && (
                  <pre className="whitespace-pre-wrap text-text-primary">{entry.out}</pre>
                )}
                {entry.err && (
                  <pre className="whitespace-pre-wrap text-danger">{entry.err}</pre>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          void runCmd(cmd);
        }}
        className="flex gap-2"
      >
        <input
          value={cmd}
          onChange={(e) => setCmd(e.target.value)}
          placeholder="Escribe un comando remoto y pulsa Enter…"
          className="h-10 flex-1 rounded-lg border border-border-strong bg-bg-sunken px-3 font-mono text-[13px] text-text-primary outline-none focus:border-brand"
        />
        <Button type="submit" variant="primary" disabled={running || !cmd.trim()}>
          {running ? "Ejecutando…" : "Ejecutar"}
        </Button>
      </form>
    </div>
  );
}
