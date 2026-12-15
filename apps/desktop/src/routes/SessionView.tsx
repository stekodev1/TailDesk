import { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowUp,
  ArrowUpRight,
  Camera,
  Circle,
  Clipboard,
  Download,
  Eraser,
  Eye,
  File as FileIcon,
  Folder,
  Gauge,
  KeyRound,
  Keyboard,
  Loader2,
  Maximize2,
  MessageSquare,
  Minus,
  Monitor,
  PenTool,
  RefreshCw,
  Send,
  SlidersHorizontal,
  Square,
  Upload,
  Volume2,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { ConnectionBadge } from "@/components/ui/ConnectionBadge";
import { LogoMark } from "@/components/ui/Logo";
import { IS_MACOS, METRICS_SHORTCUT, SPECIAL_KEY_LABEL } from "@/lib/platform";
import { DirEntryInfo, getDefaultDir, isTauriRuntime, listLocalDir } from "@/lib/tauri";
import { DrawCommand, drawCommandOnCanvas } from "@/lib/annotations";
import { QualityPreset, useAppStore } from "@/stores/useAppStore";

interface NalPayload {
  width: number;
  height: number;
  is_keyframe: boolean;
  fps: number;
  rtt_ms: number;
  bitrate_mbps: number;
  nal_b64: string;
}

interface LiveStats {
  width: number;
  height: number;
  fps: number;
  rtt_ms: number;
  bitrate_mbps: number;
}

interface RemoteMonitorInfo {
  id: number;
  name: string;
  width: number;
  height: number;
  primary: boolean;
}

const CODE_TO_HID: Record<string, number> = {
  KeyA: 0x04, KeyB: 0x05, KeyC: 0x06, KeyD: 0x07, KeyE: 0x08, KeyF: 0x09,
  KeyG: 0x0a, KeyH: 0x0b, KeyI: 0x0c, KeyJ: 0x0d, KeyK: 0x0e, KeyL: 0x0f,
  KeyM: 0x10, KeyN: 0x11, KeyO: 0x12, KeyP: 0x13, KeyQ: 0x14, KeyR: 0x15,
  KeyS: 0x16, KeyT: 0x17, KeyU: 0x18, KeyV: 0x19, KeyW: 0x1a, KeyX: 0x1b,
  KeyY: 0x1c, KeyZ: 0x1d,
  Digit1: 0x1e, Digit2: 0x1f, Digit3: 0x20, Digit4: 0x21, Digit5: 0x22,
  Digit6: 0x23, Digit7: 0x24, Digit8: 0x25, Digit9: 0x26, Digit0: 0x27,
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c,
  Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f, BracketRight: 0x30,
  Backslash: 0x31, Semicolon: 0x33, Quote: 0x34, Backquote: 0x35,
  Comma: 0x36, Period: 0x37, Slash: 0x38, CapsLock: 0x39,
  F1: 0x3a, F2: 0x3b, F3: 0x3c, F4: 0x3d, F5: 0x3e, F6: 0x3f,
  F7: 0x40, F8: 0x41, F9: 0x42, F10: 0x43, F11: 0x44, F12: 0x45,
  Insert: 0x49, Home: 0x4a, PageUp: 0x4b, Delete: 0x4c, End: 0x4d, PageDown: 0x4e,
  ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
  NumpadEnter: 0x58, IntlBackslash: 0x64,
  ControlLeft: 0xe0, ShiftLeft: 0xe1, AltLeft: 0xe2, MetaLeft: 0xe3,
  ControlRight: 0xe4, ShiftRight: 0xe5, AltRight: 0xe6, MetaRight: 0xe7,
};

const WB_COLORS = ["#14B8A6", "#7C5CFF", "#F59E0B", "#EF4444", "#F8FAFC"];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function base64ToUint8Array(b64: string): Uint8Array {
  const bin = atob(b64);
  const len = bin.length;
  const out = new Uint8Array(len);
  for (let i = 0; i < len; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

function getRenderedVideoRect(
  canvas: HTMLCanvasElement,
  scaleMode: "fit" | "actual" | "stretch"
) {
  const rect = canvas.getBoundingClientRect();
  if (scaleMode !== "fit" || canvas.width <= 0 || canvas.height <= 0 || rect.width <= 0 || rect.height <= 0) {
    return { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
  }
  const canvasRatio = canvas.width / canvas.height;
  const boxRatio = rect.width / rect.height;
  if (canvasRatio > boxRatio) {
    const renderW = rect.width;
    const renderH = rect.width / canvasRatio;
    return {
      left: rect.left,
      top: rect.top + (rect.height - renderH) / 2,
      width: renderW,
      height: renderH,
    };
  }
  const renderH = rect.height;
  const renderW = rect.height * canvasRatio;
  return {
    left: rect.left + (rect.width - renderW) / 2,
    top: rect.top,
    width: renderW,
    height: renderH,
  };
}

function parentPathOf(p: string): string {
  if (!p) return "";
  const sep = p.includes("\\") ? "\\" : "/";
  const parts = p.replace(/[\\/]+$/, "").split(sep);
  if (parts.length <= 1) return p;
  parts.pop();
  const parent = parts.join(sep) || sep;
  return parent.endsWith(":") ? `${parent}\\` : parent;
}

export function SessionView() {
  const { t } = useTranslation();
  const { activeSession, config, markSessionConnected, updateSession, closeSession } = useAppStore();
  const [connectError, setConnectError] = useState<string | null>(null);
  const [passwordPrompt, setPasswordPrompt] = useState(false);
  const [passwordInput, setPasswordInput] = useState("");
  const [passwordError, setPasswordError] = useState<string | null>(null);
  const [submittingPw, setSubmittingPw] = useState(false);

  const [hasVideo, setHasVideo] = useState(false);
  const [stats, setStats] = useState<LiveStats | null>(null);
  const [monitors, setMonitors] = useState<RemoteMonitorInfo[]>([]);
  const [selectedMonitor, setSelectedMonitor] = useState(0);
  const [scaleMode, setScaleMode] = useState<"fit" | "actual" | "stretch">("fit");
  const [showControlMenu, setShowControlMenu] = useState(false);
  const [audioEnabled, setAudioEnabled] = useState(true);
  const [clipboardSync, setClipboardSync] = useState(true);
  const [toast, setToast] = useState<string | null>(null);

  const [chatText, setChatText] = useState("");
  const [messages, setMessages] = useState<{ from: "me" | "peer"; text: string; time: string }[]>([]);

  // 2-Panel File Manager (Local + Remote)
  const [localPath, setLocalPath] = useState("");
  const [localEntries, setLocalEntries] = useState<DirEntryInfo[]>([]);
  const [remotePath, setRemotePath] = useState("");
  const [remoteEntries, setRemoteEntries] = useState<DirEntryInfo[]>([]);
  const [filesLoading, setFilesLoading] = useState(false);
  const [transferBusy, setTransferBusy] = useState(false);

  // Synced Whiteboard (PC <-> Mac)
  const [wbColor, setWbColor] = useState(WB_COLORS[3]);
  const [wbTool, setWbTool] = useState<"pen" | "arrow" | "rect" | "circle">("pen");
  const wbCanvasRef = useRef<HTMLCanvasElement>(null);
  const wbDrawingRef = useRef(false);
  const wbStartRef = useRef<[number, number] | null>(null);
  const wbPointsRef = useRef<[number, number][]>([]);
  const wbStrokesRef = useRef<DrawCommand[]>([]);

  // Hardware WebCodecs GPU canvas + WebAudio real-time stereo player
  const viewportRef = useRef<HTMLDivElement>(null);
  const videoCanvasRef = useRef<HTMLCanvasElement>(null);
  const decoderRef = useRef<VideoDecoder | null>(null);
  const gotKeyRef = useRef(false);
  const tsCounterRef = useRef(0);
  const lastMouseMoveRef = useRef(0);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const audioNextTimeRef = useRef(0);
  const audioEnabledRef = useRef(true);
  audioEnabledRef.current = audioEnabled;
  const pressedHidsRef = useRef<Map<string, number>>(new Map());

  const peer = activeSession?.peer;
  const viewOnly = activeSession?.viewOnly ?? false;

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2400);
  }, []);

  const attemptConnect = useCallback(
    async (password?: string) => {
      if (!peer) return;
      setConnectError(null);
      setPasswordError(null);
      setSubmittingPw(true);
      gotKeyRef.current = false;
      setHasVideo(false);

      if (!isTauriRuntime()) {
        markSessionConnected();
        setPasswordPrompt(false);
        setSubmittingPw(false);
        return;
      }
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const altIps = [peer.lan_ip, peer.tailscale_ip].filter(
          (v): v is string => Boolean(v && v !== peer.ip)
        );
        await invoke("connect_session", {
          ip: peer.ip,
          altIps,
          port: 47800,
          password: password ?? peer.initial_password ?? null,
        });
        setPasswordPrompt(false);
        setPasswordInput("");
        markSessionConnected();
      } catch (err) {
        const msg = String(err);
        if (msg.includes("PASSWORD_REQUIRED")) {
          setPasswordPrompt(true);
          setPasswordError(null);
        } else if (msg.includes("Contraseña incorrecta") || msg.includes("Demasiados intentos")) {
          setPasswordPrompt(true);
          setPasswordError(msg);
        } else {
          setPasswordPrompt(false);
          setConnectError(msg);
        }
      } finally {
        setSubmittingPw(false);
      }
    },
    [peer, markSessionConnected]
  );

  // Ephemeral per-session chat & whiteboard reset whenever a new session starts
  useEffect(() => {
    setMessages([]);
    setChatText("");
    wbStrokesRef.current = [];
  }, [peer?.id]);

  // Keep whiteboard canvas backing resolution matched to display size
  useEffect(() => {
    if (!activeSession?.whiteboard) return;
    const syncSize = () => {
      const c = wbCanvasRef.current;
      if (!c) return;
      const rect = c.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        c.width = Math.round(rect.width);
        c.height = Math.round(rect.height);
        const ctx = c.getContext("2d");
        if (ctx) {
          for (const s of wbStrokesRef.current) {
            drawCommandOnCanvas(ctx, c.width, c.height, s);
          }
        }
      }
    };
    syncSize();
    window.addEventListener("resize", syncSize);
    return () => window.removeEventListener("resize", syncSize);
  }, [activeSession?.whiteboard]);

  // Initialize hardware WebCodecs VideoDecoder + QUIC event listeners
  useEffect(() => {
    if (!peer) return;
    let cancelled = false;
    let unlistenNal: (() => void) | null = null;
    let unlistenAudio: (() => void) | null = null;
    let unlistenClosed: (() => void) | null = null;
    let unlistenChat: (() => void) | null = null;
    let unlistenMonitors: (() => void) | null = null;

    const ensureDecoder = () => {
      if (decoderRef.current && decoderRef.current.state === "configured") {
        return decoderRef.current;
      }
      if (typeof VideoDecoder === "undefined") return null;
      const dec = new VideoDecoder({
        output: (frame: VideoFrame) => {
          const canvas = videoCanvasRef.current;
          if (canvas) {
            if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
              canvas.width = frame.displayWidth;
              canvas.height = frame.displayHeight;
            }
            const ctx = canvas.getContext("2d", { alpha: false });
            if (ctx) {
              ctx.drawImage(frame, 0, 0, canvas.width, canvas.height);
              setHasVideo(true);
            }
          }
          frame.close();
        },
        error: () => {
          gotKeyRef.current = false;
          decoderRef.current = null;
        },
      });
      dec.configure({
        codec: "avc1.42E028",
        optimizeForLatency: true,
        hardwareAcceleration: "prefer-hardware",
      });
      decoderRef.current = dec;
      return dec;
    };

    const setup = async () => {
      if (isTauriRuntime()) {
        const { listen } = await import("@tauri-apps/api/event");
        unlistenNal = await listen<NalPayload>("session-nal", (ev) => {
          if (cancelled) return;
          const p = ev.payload;
          setStats({
            width: p.width,
            height: p.height,
            fps: p.fps,
            rtt_ms: p.rtt_ms,
            bitrate_mbps: p.bitrate_mbps,
          });
          if (!gotKeyRef.current && !p.is_keyframe) return;
          const dec = ensureDecoder();
          if (!dec) return;
          if (p.is_keyframe) gotKeyRef.current = true;
          try {
            const bytes = base64ToUint8Array(p.nal_b64);
            tsCounterRef.current += 16_666;
            dec.decode(
              new EncodedVideoChunk({
                type: p.is_keyframe ? "key" : "delta",
                timestamp: tsCounterRef.current,
                data: bytes,
              })
            );
          } catch {
            gotKeyRef.current = false;
          }
        });
        unlistenChat = await listen<{ sender: string; text: string }>("session-chat", (ev) => {
          if (!cancelled && !ev.payload.text.startsWith("__TD_DRAW__:")) {
            setMessages((prev) => [
              ...prev,
              { from: "peer", text: ev.payload.text, time: new Date().toLocaleTimeString().slice(0, 5) },
            ]);
          }
        });
        unlistenMonitors = await listen<RemoteMonitorInfo[]>("session-monitors", (ev) => {
          if (!cancelled) setMonitors(ev.payload);
        });
        unlistenAudio = await listen<{ sample_rate: number; channels: number; pcm_b64: string }>(
          "session-audio",
          (ev) => {
            if (cancelled || !audioEnabledRef.current) return;
            try {
              const { sample_rate, channels, pcm_b64 } = ev.payload;
              const raw = base64ToUint8Array(pcm_b64);
              const ch = Math.max(1, Math.min(2, channels || 2));
              const sampleCount = Math.floor(raw.byteLength / (2 * ch));
              if (sampleCount <= 0) return;

              let ctx = audioCtxRef.current;
              if (!ctx || ctx.state === "closed") {
                ctx = new AudioContext({ sampleRate: sample_rate || 48000 });
                audioCtxRef.current = ctx;
                audioNextTimeRef.current = ctx.currentTime + 0.03;
              }
              if (ctx.state === "suspended") {
                void ctx.resume();
              }

              const buf = ctx.createBuffer(ch, sampleCount, sample_rate || 48000);
              const view = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
              for (let c = 0; c < ch; c++) {
                const out = buf.getChannelData(c);
                for (let i = 0; i < sampleCount; i++) {
                  const s = view.getInt16((i * ch + c) * 2, true);
                  out[i] = s / 32768;
                }
              }

              const src = ctx.createBufferSource();
              src.buffer = buf;
              src.connect(ctx.destination);
              const now = ctx.currentTime;
              if (audioNextTimeRef.current < now || audioNextTimeRef.current > now + 0.25) {
                audioNextTimeRef.current = now + 0.025;
              }
              src.start(audioNextTimeRef.current);
              audioNextTimeRef.current += buf.duration;
            } catch {
              // ignore transient decode error
            }
          }
        );
        unlistenClosed = await listen("session-closed", () => {
          if (!cancelled) setConnectError("La sesión remota se ha cerrado.");
        });
      }
      if (!cancelled) {
        await attemptConnect(peer.initial_password);
      }
    };

    void setup();
    return () => {
      cancelled = true;
      unlistenNal?.();
      unlistenAudio?.();
      unlistenChat?.();
      unlistenMonitors?.();
      unlistenClosed?.();
      if (audioCtxRef.current) {
        void audioCtxRef.current.close().catch(() => {});
        audioCtxRef.current = null;
      }
      if (decoderRef.current) {
        try {
          decoderRef.current.close();
        } catch {
          // ignore
        }
        decoderRef.current = null;
      }
      if (isTauriRuntime()) {
        void import("@tauri-apps/api/core").then(({ invoke }) => invoke("disconnect_session"));
      }
    };
  }, [peer, attemptConnect]);

  // 2-Panel File Explorer loaders
  const loadLocalDir = useCallback(async (dir?: string) => {
    setFilesLoading(true);
    try {
      const target = dir || (await getDefaultDir());
      setLocalPath(target);
      const list = await listLocalDir(target);
      setLocalEntries(list);
    } catch {
      setLocalEntries([]);
    } finally {
      setFilesLoading(false);
    }
  }, []);

  const loadRemoteDir = useCallback(async (dir?: string) => {
    if (!isTauriRuntime()) return;
    setFilesLoading(true);
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<{ path: string; entries: DirEntryInfo[] }>("remote_list_dir", {
        path: dir ?? null,
      });
      setRemotePath(res.path);
      setRemoteEntries(res.entries);
    } catch (e) {
      showToast(`Error remoto: ${String(e)}`);
    } finally {
      setFilesLoading(false);
    }
  }, [showToast]);

  useEffect(() => {
    if (activeSession?.showFiles && activeSession.connected) {
      if (!localPath) void loadLocalDir();
      if (!remotePath) void loadRemoteDir();
    }
  }, [activeSession?.showFiles, activeSession?.connected, localPath, remotePath, loadLocalDir, loadRemoteDir]);

  useEffect(() => {
    if (activeSession?.whiteboard && wbCanvasRef.current) {
      const canvas = wbCanvasRef.current;
      canvas.width = canvas.clientWidth;
      canvas.height = canvas.clientHeight;
    }
  }, [activeSession?.whiteboard]);

  useEffect(() => {
    const mapCmdCtrl = config.keyboard?.map_cmd_ctrl ?? true;
    const remoteIsMac = peer?.os === "macos";
    const remoteIsWin = peer?.os === "windows";

    const resolveMappedHid = (code: string): number | undefined => {
      const base = CODE_TO_HID[code];
      if (!base) return undefined;
      if (!mapCmdCtrl) return base;
      // Windows -> macOS: map Ctrl (and Win) to macOS Command so Ctrl+C/V/Z/T/W/Space/Tab act as Cmd+...
      if (!IS_MACOS && remoteIsMac) {
        if (code === "ControlLeft") return 0xe3;
        if (code === "ControlRight") return 0xe7;
      }
      // macOS -> Windows: map Cmd to Windows Ctrl so Cmd+C/V/Z/T/W/S/A work natively on Windows
      if (IS_MACOS && remoteIsWin) {
        if (code === "MetaLeft") return 0xe0;
        if (code === "MetaRight") return 0xe4;
      }
      return base;
    };

    const sendChord = (hids: number[]) => {
      void import("@tauri-apps/api/core").then(async ({ invoke }) => {
        for (const h of hids) {
          await invoke("send_key_event", { usbHid: h, down: true });
        }
        for (let i = hids.length - 1; i >= 0; i--) {
          await invoke("send_key_event", { usbHid: hids[i], down: false });
        }
      });
    };

    const onKeyDown = (e: KeyboardEvent) => {
      const mod = IS_MACOS ? e.metaKey : e.ctrlKey;
      if (mod && e.altKey && e.key.toLowerCase() === "m") {
        e.preventDefault();
        if (activeSession) updateSession({ showMetrics: !activeSession.showMetrics });
        return;
      }
      if (mod && e.altKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        setShowControlMenu((p) => !p);
        return;
      }
      if (!activeSession?.connected || viewOnly || !isTauriRuntime()) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;

      // Cross-platform App Switcher shortcuts:
      // - Mac -> Windows: Ctrl+Tab sends Win+Tab (Task View); Option+Tab sends Alt+Tab
      if (IS_MACOS && remoteIsWin && e.code === "Tab" && e.ctrlKey && !e.altKey) {
        e.preventDefault();
        sendChord([0xe3, 0x2b]);
        return;
      }
      // - Windows -> Mac: Ctrl+Tab sends Cmd+Tab (App Switcher on Mac)
      if (!IS_MACOS && remoteIsMac && e.code === "Tab" && e.ctrlKey && !e.altKey) {
        e.preventDefault();
        sendChord([0xe3, 0x2b]);
        return;
      }

      // Spanish/international AltGr characters (@, #, €, [, ], {, }, \, |) + regular printable text
      const isAltGr =
        e.getModifierState("AltGraph") ||
        (e.ctrlKey && e.altKey && !e.metaKey && e.key.length === 1);
      if (e.key.length === 1 && (isAltGr || (!e.ctrlKey && !e.metaKey))) {
        e.preventDefault();
        const text = e.key;
        void import("@tauri-apps/api/core").then(({ invoke }) =>
          invoke("send_text_event", { text })
        );
        return;
      }

      const hid = resolveMappedHid(e.code);
      if (hid) {
        e.preventDefault();
        pressedHidsRef.current.set(e.code, hid);
        void import("@tauri-apps/api/core").then(({ invoke }) =>
          invoke("send_key_event", { usbHid: hid, down: true })
        );
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (!activeSession?.connected || viewOnly || !isTauriRuntime()) return;
      const trackedHid = pressedHidsRef.current.get(e.code);
      if (trackedHid !== undefined) {
        pressedHidsRef.current.delete(e.code);
        e.preventDefault();
        void import("@tauri-apps/api/core").then(({ invoke }) =>
          invoke("send_key_event", { usbHid: trackedHid, down: false })
        );
        return;
      }
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey) return;
      const hid = resolveMappedHid(e.code);
      if (hid) {
        void import("@tauri-apps/api/core").then(({ invoke }) =>
          invoke("send_key_event", { usbHid: hid, down: false })
        );
      }
    };
    const onBlur = () => {
      pressedHidsRef.current.clear();
      if (!activeSession?.connected || viewOnly || !isTauriRuntime()) return;
      void import("@tauri-apps/api/core").then(({ invoke }) => invoke("release_all_keys"));
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, [activeSession, config.keyboard?.map_cmd_ctrl, peer?.os, viewOnly, updateSession]);

  // Non-passive native wheel listener so macOS trackpad two-finger scroll NEVER bounces
  // the WKWebView window and only scrolls the remote PC smoothly.
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onNativeWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (viewOnly || activeSession?.whiteboard || !isTauriRuntime()) return;
      const dy = Math.round(-e.deltaY);
      const dx = Math.round(e.deltaX);
      if (dx === 0 && dy === 0) return;
      void import("@tauri-apps/api/core").then(({ invoke }) =>
        invoke("send_mouse_wheel", { dx, dy })
      );
    };
    el.addEventListener("wheel", onNativeWheel, { passive: false });
    return () => el.removeEventListener("wheel", onNativeWheel);
  }, [viewOnly, activeSession?.whiteboard]);

  if (!activeSession || !peer) return null;

  const sendDrawCommand = (cmd: DrawCommand) => {
    if (isTauriRuntime()) {
      void import("@tauri-apps/api/core").then(({ invoke }) =>
        invoke("send_chat_message", { text: `__TD_DRAW__:${JSON.stringify(cmd)}` })
      );
    }
  };

  const redrawWhiteboard = (preview?: DrawCommand) => {
    const c = wbCanvasRef.current;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return;
    ctx.clearRect(0, 0, c.width, c.height);
    for (const s of wbStrokesRef.current) {
      drawCommandOnCanvas(ctx, c.width, c.height, s);
    }
    if (preview) {
      drawCommandOnCanvas(ctx, c.width, c.height, preview);
    }
  };

  const handleDisconnect = () => {
    setMessages([]);
    setChatText("");
    wbStrokesRef.current = [];
    if (isTauriRuntime()) {
      sendDrawCommand({ op: "clear" });
      void import("@tauri-apps/api/core").then(({ invoke }) => invoke("disconnect_session"));
    }
    closeSession();
  };

  const winMinimize = async () => {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  };
  const winToggleMax = async () => {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().toggleMaximize();
  };
  const winClose = async () => {
    handleDisconnect();
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (viewOnly || activeSession.whiteboard || !isTauriRuntime() || !videoCanvasRef.current) return;
    const now = performance.now();
    if (now - lastMouseMoveRef.current < 12) return;
    lastMouseMoveRef.current = now;
    const rect = getRenderedVideoRect(videoCanvasRef.current, scaleMode);
    if (rect.width <= 0 || rect.height <= 0) return;
    const x = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    const y = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
    void import("@tauri-apps/api/core").then(({ invoke }) => invoke("send_mouse_abs", { x, y }));
  };

  const handleMouseBtn = (e: React.MouseEvent<HTMLCanvasElement>, down: boolean) => {
    if (audioCtxRef.current && audioCtxRef.current.state === "suspended") {
      void audioCtxRef.current.resume();
    }
    if (viewOnly || activeSession.whiteboard || !isTauriRuntime()) return;
    e.preventDefault();
    if (videoCanvasRef.current) {
      const rect = getRenderedVideoRect(videoCanvasRef.current, scaleMode);
      if (rect.width > 0 && rect.height > 0) {
        const x = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
        const y = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
        void import("@tauri-apps/api/core").then(({ invoke }) => invoke("send_mouse_abs", { x, y }));
      }
    }
    const btn = e.button === 0 ? 1 : e.button === 2 ? 2 : e.button === 1 ? 3 : 0;
    if (!btn) return;
    const canvas = videoCanvasRef.current;
    void import("@tauri-apps/api/core").then(async ({ invoke }) => {
      if (canvas) {
        const rect = canvas.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          const x = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
          const y = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
          await invoke("send_mouse_abs", { x, y });
        }
      }
      await invoke("send_mouse_button", { button: btn, down });
    });
  };

  const handleScreenshot = () => {
    const canvas = videoCanvasRef.current;
    if (!canvas || !hasVideo) {
      showToast("Esperando vídeo para capturar…");
      return;
    }
    const a = document.createElement("a");
    a.href = canvas.toDataURL("image/png");
    a.download = `taildesk-${peer.name}-${Date.now()}.png`;
    a.click();
    showToast("Captura PNG guardada");
  };

  const sendKeyCombo = (hids: number[], label: string) => {
    if (!isTauriRuntime() || viewOnly) return;
    void import("@tauri-apps/api/core").then(async ({ invoke }) => {
      for (const h of hids) {
        await invoke("send_key_event", { usbHid: h, down: true });
      }
      for (let i = hids.length - 1; i >= 0; i--) {
        await invoke("send_key_event", { usbHid: hids[i], down: false });
      }
    });
    showToast(`${label} enviado`);
  };

  const handleSendWinKey = () => {
    if (peer.os === "macos") {
      sendKeyCombo([0xe3, 0x2c], "⌘ + Espacio (Spotlight)");
    } else {
      sendKeyCombo([0xe3], "Tecla Windows (Inicio)");
    }
  };

  const handleUploadToRemote = async (entry: DirEntryInfo) => {
    if (!remotePath || entry.is_dir || transferBusy || !isTauriRuntime()) return;
    setTransferBusy(true);
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("remote_upload_file", { localPath: entry.path, remoteDir: remotePath });
      showToast(`Subido: ${entry.name} → ${peer.name}`);
      await loadRemoteDir(remotePath);
    } catch (e) {
      showToast(`Error subiendo: ${String(e)}`);
    } finally {
      setTransferBusy(false);
    }
  };

  const handleDownloadFromRemote = async (entry: DirEntryInfo) => {
    if (!localPath || entry.is_dir || transferBusy || !isTauriRuntime()) return;
    setTransferBusy(true);
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("remote_download_file", { remotePath: entry.path, localDir: localPath });
      showToast(`Descargado: ${entry.name}`);
      await loadLocalDir(localPath);
    } catch (e) {
      showToast(`Error descargando: ${String(e)}`);
    } finally {
      setTransferBusy(false);
    }
  };

  if (passwordPrompt) {
    return (
      <div className="flex flex-1 items-center justify-center bg-bg-base p-6">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (passwordInput.trim()) void attemptConnect(passwordInput);
          }}
          className="w-[420px] rounded-xl border border-border-strong bg-bg-surface p-6 shadow-[var(--shadow-lg)]"
        >
          <div className="mx-auto mb-3 flex h-12 w-12 items-center justify-center rounded-full bg-brand-subtle text-brand">
            <KeyRound className="h-6 w-6" />
          </div>
          <h2 className="text-center text-[18px] font-semibold text-text-primary">
            Contraseña requerida para {peer.name}
          </h2>
          <p className="mt-1 text-center text-[13px] text-text-secondary">
            Este equipo está protegido con acceso desatendido (Argon2id + TLS 1.3).
          </p>
          <input
            type="password"
            autoFocus
            value={passwordInput}
            onChange={(e) => setPasswordInput(e.target.value)}
            placeholder="Introduce la contraseña del equipo remoto"
            className="mt-4 h-10 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[14px] text-text-primary outline-none focus:border-border-focus"
          />
          {passwordError && (
            <div className="mt-2 text-center text-[13px] text-danger">{passwordError}</div>
          )}
          <div className="mt-5 flex justify-end gap-2">
            <Button type="button" variant="secondary" onClick={handleDisconnect}>
              Cancelar
            </Button>
            <Button type="submit" variant="primary" disabled={submittingPw || !passwordInput}>
              {submittingPw ? <Loader2 className="h-4 w-4 animate-spin" /> : "Conectar"}
            </Button>
          </div>
        </form>
      </div>
    );
  }

  if (connectError) {
    return (
      <div className="flex flex-1 items-center justify-center bg-bg-base p-6">
        <div className="w-[440px] rounded-xl border border-danger/50 bg-bg-surface p-6 text-center shadow-[var(--shadow-lg)]">
          <AlertTriangle className="mx-auto h-10 w-10 text-danger" />
          <h2 className="mt-3 text-[18px] font-semibold text-text-primary">
            No se pudo conectar con {peer.name}
          </h2>
          <p className="mt-2 text-[13px] text-text-secondary">{connectError}</p>
          <div className="mt-6 flex justify-center gap-3">
            <Button variant="secondary" onClick={handleDisconnect}>
              Volver
            </Button>
            <Button variant="primary" onClick={() => void attemptConnect()}>
              Reintentar
            </Button>
          </div>
        </div>
      </div>
    );
  }

  if (!activeSession.connected) {
    return (
      <div className="flex flex-1 items-center justify-center bg-bg-base p-6">
        <div className="w-[380px] rounded-xl border border-border-subtle bg-bg-surface p-6 text-center shadow-[var(--shadow-lg)]">
          <div className="mx-auto mb-3 flex h-14 w-14 items-center justify-center rounded-full border-2 border-brand/40 bg-brand-subtle">
            <LogoMark className="h-8 w-8 animate-pulse" />
          </div>
          <h2 className="text-[20px] font-semibold text-text-primary">
            {t("connecting.title", { name: peer.name })}
          </h2>
          <p className="mt-1 font-mono text-[13px] text-text-secondary">{peer.ip}:47800 (QUIC)</p>
          <div className="mt-5 flex items-center justify-center gap-2 text-[13px] text-brand">
            <Loader2 className="h-4 w-4 animate-spin" />
            Estableciendo túnel QUIC cifrado…
          </div>
          <div className="mt-6">
            <Button variant="secondary" onClick={handleDisconnect}>
              {t("actions.cancel")}
            </Button>
          </div>
        </div>
      </div>
    );
  }

  const canvasClass =
    scaleMode === "stretch"
      ? "h-full w-full select-none"
      : scaleMode === "actual"
        ? "select-none"
        : "h-full w-full select-none object-contain";

  const displayMonitors: RemoteMonitorInfo[] =
    monitors.length > 0
      ? monitors
      : [{ id: 0, name: "Monitor 1", width: stats?.width ?? 1920, height: stats?.height ?? 1080, primary: true }];

  return (
    <div className="flex h-full flex-1 flex-col overflow-hidden bg-bg-sunken">
      {/* Unified AnyDesk-Style Top Session Bar (replaces both TitleBar and floating pill!) */}
      <header
        data-tauri-drag-region
        onDoubleClick={() => void winToggleMax()}
        className={`relative z-[220] flex shrink-0 select-none items-center justify-between gap-2 border-b border-border-subtle bg-bg-surface/95 backdrop-blur-xl ${
          IS_MACOS ? "h-11 pl-[78px] pr-3" : "h-10 pl-2.5 pr-0"
        }`}
      >
        {/* Left: Brand + Active Peer Tab + Route Latency + Direct Monitor [1] [2] [3] Buttons */}
        <div className="flex min-w-0 items-center gap-1.5">
          <div data-tauri-drag-region className="flex items-center gap-1.5 pr-1">
            <LogoMark className="h-4 w-4 shrink-0" />
            <span className="max-w-[140px] truncate text-[12.5px] font-semibold text-text-primary">
              {peer.name}
            </span>
          </div>
          <ConnectionBadge
            route={peer.route}
            rttMs={stats ? Math.round(stats.rtt_ms) : peer.rtt_ms}
          />
          <span className="mx-0.5 h-4 w-px bg-border-subtle" />

          {/* AnyDesk-style Individual Monitor Icon Buttons [1] [2] [3] */}
          <div className="flex items-center gap-0.5" role="group" aria-label="Monitores remotos">
            {displayMonitors.map((m, idx) => {
              const active = selectedMonitor === m.id;
              return (
                <button
                  key={m.id}
                  type="button"
                  title={`${m.name} (${m.width}×${m.height})`}
                  onClick={() => {
                    setSelectedMonitor(m.id);
                    if (isTauriRuntime()) {
                      void import("@tauri-apps/api/core").then(({ invoke }) =>
                        invoke("select_session_monitor", { monitorId: m.id })
                      );
                    }
                    showToast(`Monitor ${idx + 1} (${m.width}×${m.height})`);
                  }}
                  className={`inline-flex h-7 items-center gap-1 rounded-md px-2 text-[11.5px] font-semibold transition-colors ${
                    active
                      ? "bg-brand-subtle text-brand ring-1 ring-brand/40"
                      : "text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
                  }`}
                >
                  <Monitor className="h-3.5 w-3.5" />
                  <span>{idx + 1}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Center flexible drag spacer */}
        <div data-tauri-drag-region className="h-full min-w-[16px] flex-1" />

        {/* Right: Scale, Quality, Live Session Control Popover, Files, Chat, Whiteboard, Fullscreen, Disconnect */}
        <div className="flex items-center gap-1">
          <button
            type="button"
            title="Cambiar escala de pantalla (Ajustar / 1:1 / Estirar)"
            onClick={() =>
              setScaleMode((m) => (m === "fit" ? "actual" : m === "actual" ? "stretch" : "fit"))
            }
            className="h-7 rounded-md border border-border-subtle bg-bg-base px-2 text-[11.5px] font-medium text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
          >
            {scaleMode === "fit" ? "Ajustar" : scaleMode === "actual" ? "1:1" : "Estirar"}
          </button>

          <select
            value={activeSession.quality}
            onChange={(e) => {
              const q = e.target.value as QualityPreset;
              updateSession({ quality: q });
              if (isTauriRuntime()) {
                void import("@tauri-apps/api/core").then(({ invoke }) =>
                  invoke("set_session_quality", { preset: q })
                );
              }
              showToast(
                q === "speed"
                  ? "Velocidad (1280p · 3.5 Mbps)"
                  : q === "best"
                    ? "Calidad máxima (1920p · 12 Mbps)"
                    : "Equilibrado (1600p · 7 Mbps)"
              );
            }}
            aria-label="Calidad"
            className="h-7 rounded-md border border-border-subtle bg-bg-base px-1.5 text-[11.5px] text-text-primary"
          >
            <option value="speed">{t("session.qualitySpeed")}</option>
            <option value="balanced">{t("session.qualityBalanced")}</option>
            <option value="best">{t("session.qualityBest")}</option>
          </select>

          {/* Live Session Control & Permissions Menu (AnyDesk style, no reconnect!) */}
          <div className="relative">
            <Button
              variant="icon"
              size="sm"
              aria-label="Control y permisos de sesión"
              title="Control de sesión, permisos y acciones rápidas"
              onClick={() => setShowControlMenu((v) => !v)}
              className={showControlMenu ? "bg-brand-subtle text-brand" : ""}
            >
              <SlidersHorizontal className="h-4 w-4" />
            </Button>

            {showControlMenu && (
              <div
                onClick={(e) => e.stopPropagation()}
                className="absolute right-0 top-9 z-[300] w-64 rounded-xl border border-border-strong bg-bg-surface p-2.5 shadow-[var(--shadow-lg)] backdrop-blur-xl"
              >
                <div className="mb-2 flex items-center justify-between border-b border-border-subtle pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-text-tertiary">
                  <span>Control de sesión</span>
                  <button
                    type="button"
                    onClick={() => setShowControlMenu(false)}
                    className="text-text-tertiary hover:text-text-primary"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="space-y-1 text-[12.5px]">
                  <button
                    type="button"
                    onClick={() => {
                      updateSession({ viewOnly: !viewOnly });
                      showToast(!viewOnly ? "Modo solo lectura activado" : "Control de ratón y teclado activo");
                    }}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 hover:bg-bg-elevated"
                  >
                    <span className="flex items-center gap-2 text-text-primary">
                      <Eye className="h-3.5 w-3.5 text-warning" /> Modo solo lectura
                    </span>
                    <span className={`h-2 w-2 rounded-full ${viewOnly ? "bg-warning" : "bg-text-disabled"}`} />
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      const next = !clipboardSync;
                      setClipboardSync(next);
                      showToast(next ? "Portapapeles sincronizado" : "Portapapeles pausado");
                    }}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 hover:bg-bg-elevated"
                  >
                    <span className="flex items-center gap-2 text-text-primary">
                      <Clipboard className="h-3.5 w-3.5 text-brand" /> Portapapeles
                    </span>
                    <span className={`h-2 w-2 rounded-full ${clipboardSync ? "bg-success" : "bg-text-disabled"}`} />
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      const next = !audioEnabled;
                      setAudioEnabled(next);
                      showToast(next ? "Audio remoto activado" : "Audio remoto silenciado");
                    }}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 hover:bg-bg-elevated"
                  >
                    <span className="flex items-center gap-2 text-text-primary">
                      <Volume2 className="h-3.5 w-3.5 text-brand" /> Audio remoto
                    </span>
                    <span className={`h-2 w-2 rounded-full ${audioEnabled ? "bg-success" : "bg-text-disabled"}`} />
                  </button>

                  <div className="my-1.5 border-t border-border-subtle" />

                  <button
                    type="button"
                    onClick={() => {
                      handleSendWinKey();
                      setShowControlMenu(false);
                    }}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <Keyboard className="h-3.5 w-3.5 text-text-secondary" />
                    {peer.os === "macos" ? "Spotlight (⌘ + Espacio)" : SPECIAL_KEY_LABEL}
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      sendKeyCombo(
                        [0xe3, 0x2b],
                        peer.os === "macos" ? "⌘ + Tab (Cambiar app)" : "Win + Tab (Vista de tareas)"
                      );
                      setShowControlMenu(false);
                    }}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <Keyboard className="h-3.5 w-3.5 text-text-secondary" />
                    {peer.os === "macos" ? "Cambiar app (⌘ + Tab)" : "Vista de tareas (Win + Tab)"}
                  </button>

                  {peer.os === "windows" && (
                    <button
                      type="button"
                      onClick={() => {
                        sendKeyCombo([0xe2, 0x2b], "Alt + Tab");
                        setShowControlMenu(false);
                      }}
                      className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                    >
                      <Keyboard className="h-3.5 w-3.5 text-text-secondary" /> Cambiar ventana (Alt + Tab)
                    </button>
                  )}

                  <button
                    type="button"
                    onClick={() => {
                      setShowControlMenu(false);
                      if (viewOnly || !isTauriRuntime()) return;
                      void navigator.clipboard
                        .readText()
                        .then(async (txt) => {
                          if (!txt) {
                            showToast("Portapapeles vacío");
                            return;
                          }
                          const { invoke } = await import("@tauri-apps/api/core");
                          await invoke("send_text_event", { text: txt });
                          showToast(`Texto pegado en ${peer.name}`);
                        })
                        .catch(() => showToast("Sin permiso para leer el portapapeles"));
                    }}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <Clipboard className="h-3.5 w-3.5 text-text-secondary" /> Pegar texto en remoto
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      handleScreenshot();
                      setShowControlMenu(false);
                    }}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <Camera className="h-3.5 w-3.5 text-text-secondary" /> Captura de pantalla PNG
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      const next = !activeSession.recording;
                      updateSession({ recording: next });
                      showToast(next ? "Grabación iniciada" : "Grabación detenida");
                      setShowControlMenu(false);
                    }}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <span className="flex items-center gap-2">
                      <Circle className={`h-3.5 w-3.5 ${activeSession.recording ? "fill-danger text-danger" : "text-text-secondary"}`} />
                      {activeSession.recording ? "Detener grabación" : "Grabar sesión"}
                    </span>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      updateSession({ showMetrics: !activeSession.showMetrics });
                      setShowControlMenu(false);
                    }}
                    className="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-text-primary hover:bg-bg-elevated"
                  >
                    <span className="flex items-center gap-2">
                      <Activity className="h-3.5 w-3.5 text-text-secondary" /> Métricas ({METRICS_SHORTCUT})
                    </span>
                    <span className={`h-2 w-2 rounded-full ${activeSession.showMetrics ? "bg-brand" : "bg-text-disabled"}`} />
                  </button>

                  {(peer.lan_ip || peer.tailscale_ip) && (
                    <div className="mt-1.5 rounded-md border border-border-subtle bg-bg-base px-2 py-1.5 font-mono text-[10.5px] text-text-tertiary">
                      {peer.lan_ip && <div>LAN: {peer.lan_ip}</div>}
                      {peer.tailscale_ip && <div>Tailscale: {peer.tailscale_ip}</div>}
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>

          <Button
            variant="icon"
            size="sm"
            aria-label={t("session.files")}
            title="Archivos"
            onClick={() => updateSession({ showFiles: !activeSession.showFiles, showChat: false })}
            className={activeSession.showFiles ? "bg-brand-subtle text-brand" : ""}
          >
            <Folder className="h-4 w-4" />
          </Button>
          <Button
            variant="icon"
            size="sm"
            aria-label={t("session.chat")}
            title="Chat de esta sesión"
            onClick={() => updateSession({ showChat: !activeSession.showChat, showFiles: false })}
            className={activeSession.showChat ? "bg-brand-subtle text-brand" : ""}
          >
            <MessageSquare className="h-4 w-4" />
          </Button>
          <Button
            variant="icon"
            size="sm"
            aria-label={t("session.whiteboard")}
            title="Pizarra sincronizada (visible en el otro equipo)"
            onClick={() => {
              const next = !activeSession.whiteboard;
              updateSession({ whiteboard: next });
              if (!next) {
                wbStrokesRef.current = [];
                sendDrawCommand({ op: "clear" });
              }
            }}
            className={activeSession.whiteboard ? "bg-brand-subtle text-accent" : ""}
          >
            <PenTool className="h-4 w-4" />
          </Button>
          <Button
            variant="icon"
            size="sm"
            aria-label="Pantalla completa"
            title="Pantalla completa"
            onClick={() => {
              if (!isTauriRuntime()) return;
              void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
                const win = getCurrentWindow();
                const isFs = await win.isFullscreen();
                await win.setFullscreen(!isFs);
              });
            }}
          >
            <Maximize2 className="h-4 w-4" />
          </Button>

          <Button variant="danger" size="sm" onClick={handleDisconnect} className="h-7 px-2.5 text-[12px]">
            <X className="h-3.5 w-3.5" />
            {t("actions.disconnect")}
          </Button>

          {/* Native Windows caption buttons flush right */}
          {!IS_MACOS && (
            <div className="ml-1 flex h-10 items-stretch border-l border-border-subtle">
              <button
                type="button"
                aria-label="Minimizar"
                onClick={() => void winMinimize()}
                className="inline-flex h-full w-10 items-center justify-center text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
              >
                <Minus className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                aria-label="Maximizar"
                onClick={() => void winToggleMax()}
                className="inline-flex h-full w-10 items-center justify-center text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
              >
                <Square className="h-3 w-3" />
              </button>
              <button
                type="button"
                aria-label="Cerrar"
                onClick={() => void winClose()}
                className="inline-flex h-full w-10 items-center justify-center text-text-secondary hover:bg-danger hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
          )}
        </div>
      </header>

      {/* Main Session Body: Edge-to-Edge Viewport + Optional Side Panels */}
      <div className="relative flex flex-1 overflow-hidden bg-bg-sunken" onClick={() => setShowControlMenu(false)}>
        {toast && (
          <div className="absolute bottom-4 left-1/2 z-[250] -translate-x-1/2 rounded-full border border-border-strong bg-bg-overlay px-4 py-1.5 text-[13px] font-medium text-text-primary shadow-[var(--shadow-md)] backdrop-blur-md">
            {toast}
          </div>
        )}

        {viewOnly && (
          <div className="absolute left-3 top-3 z-[150] flex items-center gap-1.5 rounded-full bg-bg-overlay px-3 py-1 text-[12px] font-medium text-warning backdrop-blur-md">
            <Eye className="h-3.5 w-3.5" />
            {t("session.viewOnlyBadge")}
          </div>
        )}

        {activeSession.showMetrics && (
          <div className="absolute left-3 top-3 z-[180] w-[270px] rounded-lg border border-border-subtle bg-bg-overlay p-3 font-mono text-[12px] text-text-primary backdrop-blur-md">
            <div className="flex items-center justify-between text-brand">
              <span className="flex items-center gap-1 font-semibold">
                <Gauge className="h-3.5 w-3.5" /> {stats ? `${stats.fps.toFixed(0)} FPS` : "-- FPS"}
              </span>
              <span>{stats ? `${stats.width}×${stats.height}` : "--"}</span>
            </div>
            <div className="mt-1 text-text-secondary">
              WebCodecs GPU · {stats ? `${stats.bitrate_mbps.toFixed(1)} Mbps` : "--"} · RTT{" "}
              {stats ? `${stats.rtt_ms.toFixed(1)} ms` : "--"}
            </div>
          </div>
        )}

        {/* Synced Whiteboard floating palette (Pen, Arrow, Rect, Circle, Colors, Clear -> Live on remote!) */}
        {activeSession.whiteboard && (
          <div className="absolute bottom-4 left-4 z-[220] flex flex-wrap items-center gap-1.5 rounded-xl border border-border-strong bg-bg-overlay px-3 py-2 backdrop-blur-md">
            <span className="mr-1 text-[12px] font-semibold text-brand">Pizarra en vivo</span>
            {(
              [
                { id: "pen", label: "Lápiz", icon: PenTool },
                { id: "arrow", label: "Flecha", icon: ArrowUpRight },
                { id: "rect", label: "Rectángulo", icon: Square },
                { id: "circle", label: "Círculo", icon: Circle },
              ] as const
            ).map((tool) => {
              const Icon = tool.icon;
              return (
                <button
                  key={tool.id}
                  type="button"
                  title={tool.label}
                  onClick={() => setWbTool(tool.id)}
                  className={`rounded-md p-1.5 transition-colors ${
                    wbTool === tool.id
                      ? "bg-brand-subtle text-brand ring-1 ring-brand/40"
                      : "text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
                  }`}
                >
                  <Icon className="h-3.5 w-3.5" />
                </button>
              );
            })}
            <span className="mx-1 h-4 w-px bg-border-subtle" />
            {WB_COLORS.map((c) => (
              <button
                key={c}
                type="button"
                onClick={() => setWbColor(c)}
                style={{ backgroundColor: c }}
                className={`h-5 w-5 rounded-full transition-transform ${
                  wbColor === c ? "scale-125 ring-2 ring-text-primary" : "opacity-75 hover:opacity-100"
                }`}
                aria-label={`Color ${c}`}
              />
            ))}
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                wbStrokesRef.current = [];
                redrawWhiteboard();
                sendDrawCommand({ op: "clear" });
              }}
            >
              <Eraser className="h-3.5 w-3.5" /> Limpiar
            </Button>
          </div>
        )}

        {/* Hardware GPU WebCodecs Viewport (fills 100% height/width AnyDesk style) */}
        <div
          ref={viewportRef}
          className="relative flex flex-1 items-center justify-center overflow-hidden overscroll-none bg-black"
        >
          <canvas
            ref={videoCanvasRef}
            onMouseMove={handleMouseMove}
            onMouseDown={(e) => handleMouseBtn(e, true)}
            onMouseUp={(e) => handleMouseBtn(e, false)}
            onContextMenu={(e) => e.preventDefault()}
            className={`${canvasClass} ${hasVideo ? "block" : "hidden"}`}
          />
          {!hasVideo && (
            <div className="flex flex-col items-center gap-3 text-center">
              <Loader2 className="h-8 w-8 animate-spin text-brand" />
              <div className="text-[14px] text-text-secondary">
                Conectado a {peer.name} ({peer.ip}) — iniciando decodificador GPU WebCodecs…
              </div>
            </div>
          )}

          {activeSession.whiteboard && (
            <canvas
              ref={wbCanvasRef}
              onMouseDown={(e) => {
                const canvas = wbCanvasRef.current;
                if (!canvas) return;
                const rect = canvas.getBoundingClientRect();
                const nx = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
                const ny = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
                wbDrawingRef.current = true;
                wbStartRef.current = [nx, ny];
                wbPointsRef.current = [[nx, ny]];
              }}
              onMouseMove={(e) => {
                if (!wbDrawingRef.current || !wbStartRef.current) return;
                const canvas = wbCanvasRef.current;
                if (!canvas) return;
                const rect = canvas.getBoundingClientRect();
                const nx = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
                const ny = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
                if (wbTool === "pen") {
                  wbPointsRef.current.push([nx, ny]);
                  redrawWhiteboard({ op: "pen", color: wbColor, points: wbPointsRef.current });
                } else {
                  const [x1, y1] = wbStartRef.current;
                  redrawWhiteboard({ op: wbTool, color: wbColor, x1, y1, x2: nx, y2: ny });
                }
              }}
              onMouseUp={(e) => {
                if (!wbDrawingRef.current || !wbStartRef.current) return;
                wbDrawingRef.current = false;
                const canvas = wbCanvasRef.current;
                if (!canvas) return;
                const rect = canvas.getBoundingClientRect();
                const nx = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
                const ny = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
                let cmd: DrawCommand;
                if (wbTool === "pen") {
                  wbPointsRef.current.push([nx, ny]);
                  cmd = { op: "pen", color: wbColor, points: [...wbPointsRef.current] };
                } else {
                  const [x1, y1] = wbStartRef.current;
                  cmd = { op: wbTool, color: wbColor, x1, y1, x2: nx, y2: ny };
                }
                wbStrokesRef.current.push(cmd);
                redrawWhiteboard();
                sendDrawCommand(cmd);
                wbStartRef.current = null;
                wbPointsRef.current = [];
              }}
              onMouseLeave={() => {
                if (wbDrawingRef.current && wbTool === "pen" && wbPointsRef.current.length >= 2) {
                  const cmd: DrawCommand = { op: "pen", color: wbColor, points: [...wbPointsRef.current] };
                  wbStrokesRef.current.push(cmd);
                  sendDrawCommand(cmd);
                }
                wbDrawingRef.current = false;
                wbStartRef.current = null;
                wbPointsRef.current = [];
              }}
              className="absolute inset-0 z-[160] h-full w-full cursor-crosshair"
            />
          )}
        </div>

      {/* Real 2-Panel Bidirectional QUIC File Manager (AnyDesk style) */}
      {activeSession.showFiles && (
        <aside className="flex w-[640px] max-w-[85vw] flex-col border-l border-border-subtle bg-bg-surface">
          <div className="flex items-center justify-between border-b border-border-subtle px-4 py-3">
            <span className="text-[14px] font-semibold text-text-primary">
              Transferencia de archivos · Este equipo ↔ {peer.name}
            </span>
            <Button variant="icon" size="sm" onClick={() => updateSession({ showFiles: false })}>
              <X className="h-4 w-4" />
            </Button>
          </div>
          <div className="grid flex-1 grid-cols-2 divide-x divide-border-subtle overflow-hidden">
            {/* LEFT PANEL: LOCAL */}
            <div className="flex flex-col overflow-hidden">
              <div className="flex items-center gap-1 border-b border-border-subtle bg-bg-base px-2 py-1.5">
                <Button variant="icon" size="sm" onClick={() => void loadLocalDir(parentPathOf(localPath))}>
                  <ArrowUp className="h-3.5 w-3.5" />
                </Button>
                <span className="flex-1 truncate font-mono text-[11px] text-text-secondary" title={localPath}>
                  Local: {localPath}
                </span>
                <Button variant="icon" size="sm" onClick={() => void loadLocalDir(localPath)}>
                  <RefreshCw className={`h-3.5 w-3.5 ${filesLoading ? "animate-spin" : ""}`} />
                </Button>
              </div>
              <div className="flex-1 overflow-y-auto p-1.5">
                {localEntries.map((entry) => (
                  <div
                    key={entry.path}
                    onDoubleClick={() => {
                      if (entry.is_dir) void loadLocalDir(entry.path);
                    }}
                    className="group flex cursor-pointer items-center justify-between gap-1.5 rounded-md px-2 py-1 text-[12px] hover:bg-bg-elevated"
                  >
                    <span className="flex min-w-0 items-center gap-1.5 text-text-primary">
                      {entry.is_dir ? (
                        <Folder className="h-3.5 w-3.5 shrink-0 text-brand" />
                      ) : (
                        <FileIcon className="h-3.5 w-3.5 shrink-0 text-text-tertiary" />
                      )}
                      <span className="truncate">{entry.name}</span>
                    </span>
                    <span className="flex shrink-0 items-center gap-1">
                      <span className="font-mono text-[10px] text-text-tertiary">
                        {entry.is_dir ? "" : formatBytes(entry.size_bytes)}
                      </span>
                      {!entry.is_dir && (
                        <button
                          type="button"
                          disabled={transferBusy}
                          title={`Enviar a ${peer.name}`}
                          onClick={() => void handleUploadToRemote(entry)}
                          className="rounded p-1 text-brand opacity-70 hover:bg-brand-subtle hover:opacity-100"
                        >
                          <Upload className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </span>
                  </div>
                ))}
              </div>
            </div>

            {/* RIGHT PANEL: REMOTE */}
            <div className="flex flex-col overflow-hidden">
              <div className="flex items-center gap-1 border-b border-border-subtle bg-bg-base px-2 py-1.5">
                <Button variant="icon" size="sm" onClick={() => void loadRemoteDir(parentPathOf(remotePath))}>
                  <ArrowUp className="h-3.5 w-3.5" />
                </Button>
                <span className="flex-1 truncate font-mono text-[11px] text-brand" title={remotePath}>
                  {peer.name}: {remotePath}
                </span>
                <Button variant="icon" size="sm" onClick={() => void loadRemoteDir(remotePath)}>
                  <RefreshCw className={`h-3.5 w-3.5 ${filesLoading ? "animate-spin" : ""}`} />
                </Button>
              </div>
              <div className="flex-1 overflow-y-auto p-1.5">
                {remoteEntries.map((entry) => (
                  <div
                    key={entry.path}
                    onDoubleClick={() => {
                      if (entry.is_dir) void loadRemoteDir(entry.path);
                    }}
                    className="group flex cursor-pointer items-center justify-between gap-1.5 rounded-md px-2 py-1 text-[12px] hover:bg-bg-elevated"
                  >
                    <span className="flex min-w-0 items-center gap-1.5 text-text-primary">
                      {entry.is_dir ? (
                        <Folder className="h-3.5 w-3.5 shrink-0 text-accent" />
                      ) : (
                        <FileIcon className="h-3.5 w-3.5 shrink-0 text-text-tertiary" />
                      )}
                      <span className="truncate">{entry.name}</span>
                    </span>
                    <span className="flex shrink-0 items-center gap-1">
                      <span className="font-mono text-[10px] text-text-tertiary">
                        {entry.is_dir ? "" : formatBytes(entry.size_bytes)}
                      </span>
                      {!entry.is_dir && (
                        <button
                          type="button"
                          disabled={transferBusy}
                          title="Descargar a este equipo"
                          onClick={() => void handleDownloadFromRemote(entry)}
                          className="rounded p-1 text-accent opacity-70 hover:bg-bg-base hover:opacity-100"
                        >
                          <Download className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </aside>
      )}

      {/* Bidirectional QUIC Chat Drawer */}
      {activeSession.showChat && (
        <aside className="flex w-[340px] flex-col border-l border-border-subtle bg-bg-surface">
          <div className="flex items-center justify-between border-b border-border-subtle px-4 py-3">
            <span className="text-[14px] font-semibold text-text-primary">{t("session.chat")}</span>
            <Button variant="icon" size="sm" onClick={() => updateSession({ showChat: false })}>
              <X className="h-4 w-4" />
            </Button>
          </div>
          <div className="flex-1 space-y-2.5 overflow-y-auto p-3">
            {messages.length === 0 && (
              <div className="p-4 text-center text-[13px] text-text-tertiary">
                Chat cifrado punto a punto con {peer.name}
              </div>
            )}
            {messages.map((m, i) => (
              <div
                key={i}
                className={`max-w-[85%] rounded-lg px-3 py-2 text-[13px] ${
                  m.from === "me"
                    ? "ml-auto bg-brand-subtle text-text-primary"
                    : "bg-bg-elevated text-text-primary"
                }`}
              >
                <div>{m.text}</div>
                <div className="mt-1 text-right text-[11px] text-text-tertiary">{m.time}</div>
              </div>
            ))}
          </div>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!chatText.trim()) return;
              const txt = chatText.trim();
              setMessages((prev) => [
                ...prev,
                { from: "me", text: txt, time: new Date().toLocaleTimeString().slice(0, 5) },
              ]);
              if (isTauriRuntime()) {
                void import("@tauri-apps/api/core").then(({ invoke }) =>
                  invoke("send_chat_message", { text: txt })
                );
              }
              setChatText("");
            }}
            className="flex gap-2 border-t border-border-subtle p-3"
          >
            <input
              value={chatText}
              onChange={(e) => setChatText(e.target.value)}
              placeholder="Escribe un mensaje…"
              className="h-9 flex-1 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
            />
            <Button type="submit" variant="primary" size="sm" aria-label="Enviar">
              <Send className="h-4 w-4" />
            </Button>
          </form>
        </aside>
      )}
      </div>
    </div>
  );
}
