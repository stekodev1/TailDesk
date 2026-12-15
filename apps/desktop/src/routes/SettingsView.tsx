import { useEffect, useState } from "react";
import { ArrowLeft, Check, Copy, Eye, EyeOff, KeyRound, ShieldCheck, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Toggle } from "@/components/ui/Primitives";
import i18n from "@/i18n";
import { IS_MACOS } from "@/lib/platform";
import {
  AppConfig,
  disableUnattendedPassword,
  fetchConfig,
  fetchLocalDevice,
  saveConfig,
  setUnattendedPassword,
  testSignalServer,
} from "@/lib/tauri";
import { SettingsSection, ThemeMode, useAppStore } from "@/stores/useAppStore";

const SECTIONS: readonly SettingsSection[] = [
  "general",
  "security",
  "display",
  "audio",
  "input",
  "network",
  "recording",
  "privacy",
  "advanced",
  "about",
];

function passwordStrength(pw: string): { score: number; label: string; color: string } {
  if (!pw) return { score: 0, label: "", color: "bg-border-subtle" };
  let score = 0;
  if (pw.length >= 8) score++;
  if (pw.length >= 12) score++;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) score++;
  if (/\d/.test(pw) && /[^A-Za-z0-9]/.test(pw)) score++;
  if (score <= 1) return { score: 1, label: "Débil", color: "bg-danger" };
  if (score === 2) return { score: 2, label: "Aceptable", color: "bg-warning" };
  if (score === 3) return { score: 3, label: "Fuerte", color: "bg-brand" };
  return { score: 4, label: "Muy fuerte", color: "bg-success" };
}

export function SettingsView() {
  const { t } = useTranslation();
  const {
    theme,
    language,
    localDevice,
    config,
    settingsSection,
    setSettingsSection,
    setTheme,
    setLanguage,
    setConfig,
    setLocalDevice,
    setRoute,
  } = useAppStore();

  const [draftName, setDraftName] = useState(config.device_name);
  const [captureShortcuts, setCaptureShortcuts] = useState(true);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [copiedFp, setCopiedFp] = useState(false);
  const [srvTestMsg, setSrvTestMsg] = useState<string | null>(null);
  const [srvTesting, setSrvTesting] = useState(false);

  // Unattended password form
  const [pw, setPw] = useState("");
  const [pwConfirm, setPwConfirm] = useState("");
  const [showPw, setShowPw] = useState(false);
  const [pwError, setPwError] = useState<string | null>(null);
  const [pwSaving, setPwSaving] = useState(false);

  useEffect(() => {
    void fetchConfig().then((cfg) => {
      setConfig(cfg);
      setDraftName(cfg.device_name);
    });
  }, [setConfig]);

  const flashSaved = (msg = "Cambios guardados en config.toml") => {
    setSavedNotice(msg);
    setTimeout(() => setSavedNotice(null), 2400);
  };

  const persist = async (next: AppConfig, msg?: string) => {
    setConfig(next);
    await saveConfig(next);
    flashSaved(msg);
  };

  const changeLang = (lng: "es" | "en") => {
    setLanguage(lng);
    void i18n.changeLanguage(lng);
    void persist({ ...config, ui: { ...config.ui, language: lng } });
  };

  const changeTheme = (nextTheme: ThemeMode) => {
    setTheme(nextTheme);
    void persist({ ...config, ui: { ...config.ui, theme: nextTheme } });
  };

  const saveDeviceName = async () => {
    const trimmed = draftName.trim();
    if (!trimmed) return;
    await persist({ ...config, device_name: trimmed }, "Nombre del equipo actualizado");
    const dev = await fetchLocalDevice();
    setLocalDevice(dev);
  };

  const handleSavePassword = async () => {
    setPwError(null);
    if (pw.length < 8) {
      setPwError("La contraseña debe tener al menos 8 caracteres.");
      return;
    }
    if (pw !== pwConfirm) {
      setPwError("Las contraseñas no coinciden.");
      return;
    }
    setPwSaving(true);
    try {
      await setUnattendedPassword(pw);
      const updated = await fetchConfig();
      setConfig(updated);
      setPw("");
      setPwConfirm("");
      flashSaved("Contraseña de acceso desatendido guardada (Argon2id)");
    } catch (e) {
      setPwError(String(e));
    } finally {
      setPwSaving(false);
    }
  };

  const handleDisablePassword = async () => {
    setPwSaving(true);
    try {
      await disableUnattendedPassword();
      const updated = await fetchConfig();
      setConfig(updated);
      flashSaved("Acceso desatendido desactivado");
    } finally {
      setPwSaving(false);
    }
  };

  const copyFingerprint = async () => {
    try {
      await navigator.clipboard.writeText(localDevice.fingerprint);
      setCopiedFp(true);
      setTimeout(() => setCopiedFp(false), 1800);
    } catch {
      // ignore
    }
  };

  const strength = passwordStrength(pw);

  return (
    <div className="flex flex-1 overflow-hidden bg-bg-base">
      <nav className="flex w-[220px] shrink-0 flex-col border-r border-border-subtle bg-bg-surface p-3">
        <Button variant="ghost" size="sm" className="mb-3 justify-start" onClick={() => setRoute("home")}>
          <ArrowLeft className="h-4 w-4" />
          {t("settings.backHome")}
        </Button>
        <div className="space-y-0.5">
          {SECTIONS.map((s) => (
            <button
              key={s}
              type="button"
              onClick={() => setSettingsSection(s)}
              className={`w-full rounded-md px-3 py-2 text-left text-[14px] font-medium transition-colors ${
                settingsSection === s
                  ? "bg-brand-subtle text-brand"
                  : "text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
              }`}
            >
              {t(`settings.${s}`)}
            </button>
          ))}
        </div>
      </nav>

      <main className="flex-1 overflow-y-auto p-6">
        <div className="max-w-[740px] space-y-6">
          <div className="flex items-center justify-between gap-4">
            <h1 className="text-[24px] font-semibold text-text-primary">
              {t(`settings.${settingsSection}`)}
            </h1>
            {savedNotice && (
              <span className="inline-flex items-center gap-1.5 rounded-full border border-success/40 bg-success/10 px-3 py-1 text-[12px] font-medium text-success">
                <Check className="h-3.5 w-3.5" />
                {savedNotice}
              </span>
            )}
          </div>

          {settingsSection === "general" && (
            <div className="divide-y divide-border-subtle rounded-lg border border-border-subtle bg-bg-surface px-4">
              <div className="flex min-h-[60px] flex-wrap items-center justify-between gap-3 py-3">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">Nombre de este equipo</div>
                  <div className="text-[13px] text-text-secondary">
                    Visible para otros dispositivos en tu red
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    value={draftName}
                    onChange={(e) => setDraftName(e.target.value)}
                    className="h-9 w-52 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary outline-none focus:border-border-focus"
                  />
                  <Button variant="primary" size="sm" onClick={() => void saveDeviceName()}>
                    Guardar
                  </Button>
                </div>
              </div>

              <div className="flex min-h-[56px] items-center justify-between py-3">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">{t("settings.theme")}</div>
                  <div className="text-[13px] text-text-secondary">Oscuro por defecto</div>
                </div>
                <select
                  value={theme}
                  onChange={(e) => changeTheme(e.target.value as ThemeMode)}
                  className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                >
                  <option value="dark">{t("settings.themeDark")}</option>
                  <option value="light">{t("settings.themeLight")}</option>
                  <option value="system">{t("settings.themeSystem")}</option>
                </select>
              </div>

              <div className="flex min-h-[56px] items-center justify-between py-3">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">{t("settings.language")}</div>
                  <div className="text-[13px] text-text-secondary">Español / English</div>
                </div>
                <select
                  value={language}
                  onChange={(e) => changeLang(e.target.value as "es" | "en")}
                  className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                >
                  <option value="es">Español</option>
                  <option value="en">English</option>
                </select>
              </div>

              <div className="py-3">
                <Toggle
                  checked={config.ui.minimize_to_tray}
                  onChange={(v) => void persist({ ...config, ui: { ...config.ui, minimize_to_tray: v } })}
                  label={IS_MACOS ? "Mantener en la barra de menús" : "Minimizar a la bandeja del sistema"}
                  description={
                    IS_MACOS
                      ? "Mantener TailDesk activo en la barra superior de macOS para recibir conexiones"
                      : "Mantener TailDesk en segundo plano en la bandeja de Windows para recibir conexiones"
                  }
                />
              </div>
            </div>
          )}

          {settingsSection === "security" && (
            <div className="space-y-4">
              {/* Unattended Password Card */}
              <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <KeyRound className="h-5 w-5 text-brand" />
                    <div>
                      <div className="text-[15px] font-semibold text-text-primary">
                        Contraseña de acceso desatendido
                      </div>
                      <div className="text-[12px] text-text-secondary">
                        Protege este equipo con hash Argon2id y bloqueo anti fuerza bruta (5 intentos)
                      </div>
                    </div>
                  </div>
                  <span
                    className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[12px] font-medium ${
                      config.security.unattended_enabled
                        ? "bg-success/15 text-success"
                        : "bg-bg-elevated text-text-tertiary"
                    }`}
                  >
                    <span
                      className={`h-2 w-2 rounded-full ${
                        config.security.unattended_enabled ? "bg-success" : "bg-text-disabled"
                      }`}
                    />
                    {config.security.unattended_enabled ? "Protegido con contraseña" : "Sin contraseña"}
                  </span>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">
                      Nueva contraseña (mín. 8 caracteres)
                    </label>
                    <div className="relative">
                      <input
                        type={showPw ? "text" : "password"}
                        value={pw}
                        onChange={(e) => setPw(e.target.value)}
                        placeholder="••••••••••••"
                        className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken pl-3 pr-9 text-[13px] text-text-primary outline-none focus:border-border-focus"
                      />
                      <button
                        type="button"
                        onClick={() => setShowPw((s) => !s)}
                        className="absolute right-2.5 top-1/2 -translate-y-1/2 text-text-tertiary hover:text-text-primary"
                        aria-label="Mostrar contraseña"
                      >
                        {showPw ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                      </button>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">
                      Confirmar contraseña
                    </label>
                    <input
                      type={showPw ? "text" : "password"}
                      value={pwConfirm}
                      onChange={(e) => setPwConfirm(e.target.value)}
                      placeholder="••••••••••••"
                      className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary outline-none focus:border-border-focus"
                    />
                  </div>
                </div>

                {pw.length > 0 && (
                  <div className="space-y-1">
                    <div className="flex gap-1.5">
                      {[1, 2, 3, 4].map((lvl) => (
                        <div
                          key={lvl}
                          className={`h-1.5 flex-1 rounded-full transition-colors ${
                            lvl <= strength.score ? strength.color : "bg-bg-elevated"
                          }`}
                        />
                      ))}
                    </div>
                    <div className="text-[11px] text-text-tertiary">Seguridad: {strength.label}</div>
                  </div>
                )}

                {pwError && <div className="text-[13px] text-danger">{pwError}</div>}

                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={pwSaving || pw.length === 0}
                    onClick={() => void handleSavePassword()}
                  >
                    <ShieldCheck className="h-4 w-4" />
                    {config.security.unattended_enabled ? "Actualizar contraseña" : "Activar contraseña"}
                  </Button>
                  {config.security.unattended_enabled && (
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={pwSaving}
                      onClick={() => void handleDisablePassword()}
                    >
                      <Trash2 className="h-4 w-4 text-danger" />
                      Quitar contraseña
                    </Button>
                  )}
                </div>
              </div>

              {/* Incoming Policy & Fingerprint */}
              <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="text-[14px] font-medium text-text-primary">
                      Política de conexiones entrantes
                    </div>
                    <div className="text-[13px] text-text-secondary">
                      Controla quién puede conectarse a este equipo en todo momento
                    </div>
                  </div>
                  <select
                    value={config.security.incoming_policy}
                    onChange={(e) =>
                      void persist({
                        ...config,
                        security: {
                          ...config.security,
                          incoming_policy: e.target.value as AppConfig["security"]["incoming_policy"],
                        },
                      })
                    }
                    className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                  >
                    <option value="accepting">Aceptando conexiones</option>
                    <option value="unattended_only">Solo acceso desatendido (con contraseña)</option>
                    <option value="blocked">Bloqueado (no permitir conexiones)</option>
                  </select>
                </div>

                <div className="border-t border-border-subtle pt-4">
                  <Toggle
                    checked={config.security.show_active_border}
                    onChange={(v) =>
                      void persist({
                        ...config,
                        security: { ...config.security, show_active_border: v },
                      })
                    }
                    label="Mostrar borde de sesión activa"
                    description="Borde de 2 px alrededor de la pantalla cuando alguien te está viendo"
                  />
                </div>

                <div className="border-t border-border-subtle pt-4">
                  <div className="text-[13px] text-text-secondary">Huella Ed25519 de este equipo</div>
                  <div className="mt-1 flex items-center justify-between gap-2 rounded-md border border-border-subtle bg-bg-sunken px-3 py-2">
                    <span className="font-mono text-[15px] font-semibold text-brand">
                      {localDevice.fingerprint}
                    </span>
                    <Button variant="ghost" size="sm" onClick={() => void copyFingerprint()}>
                      {copiedFp ? <Check className="h-4 w-4 text-success" /> : <Copy className="h-4 w-4" />}
                      {copiedFp ? "Copiada" : "Copiar"}
                    </Button>
                  </div>
                </div>
              </div>
            </div>
          )}

          {settingsSection === "display" && (
            <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">Preset de calidad</div>
                  <div className="text-[13px] text-text-secondary">
                    Equilibrio entre nitidez y latencia por defecto
                  </div>
                </div>
                <select
                  value={config.video.preset}
                  onChange={(e) =>
                    void persist({
                      ...config,
                      video: { ...config.video, preset: e.target.value as AppConfig["video"]["preset"] },
                    })
                  }
                  className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                >
                  <option value="speed">Velocidad (mínima latencia)</option>
                  <option value="balanced">Equilibrado</option>
                  <option value="quality">Calidad máxima</option>
                </select>
              </div>

              <div className="flex items-center justify-between border-t border-border-subtle pt-4">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">Códec preferido</div>
                  <div className="text-[13px] text-text-secondary">Automático negocia el mejor disponible</div>
                </div>
                <select
                  value={config.video.preferred_codec}
                  onChange={(e) =>
                    void persist({
                      ...config,
                      video: {
                        ...config.video,
                        preferred_codec: e.target.value as AppConfig["video"]["preferred_codec"],
                      },
                    })
                  }
                  className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                >
                  <option value="auto">Automático</option>
                  <option value="h264">H.264 (OpenH264 / NVENC)</option>
                  <option value="hevc">H.265 / HEVC</option>
                  <option value="av1">AV1</option>
                </select>
              </div>

              <div className="border-t border-border-subtle pt-4">
                <Toggle
                  checked={config.video.vsync}
                  onChange={(v) => void persist({ ...config, video: { ...config.video, vsync: v } })}
                  label="VSync (FIFO)"
                  description="Desactivado por defecto para mínima latencia"
                />
              </div>

              <div className="border-t border-border-subtle pt-4">
                <Toggle
                  checked={config.video.show_remote_cursor}
                  onChange={(v) =>
                    void persist({ ...config, video: { ...config.video, show_remote_cursor: v } })
                  }
                  label="Mostrar cursor remoto"
                  description="Renderizar el puntero del equipo remoto durante la sesión"
                />
              </div>
            </div>
          )}

          {settingsSection === "network" && (
            <div className="space-y-4">
              {/* Self-hosted Signaling Server (Section 7.3-J & Section 17) */}
              <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
                <div>
                  <div className="text-[15px] font-semibold text-text-primary">
                    Servidor propio (ID global + TURN)
                  </div>
                  <div className="text-[13px] text-text-secondary">
                    Conecta por ID de 9 dígitos desde cualquier red o déjalo vacío para modo directo LAN/Tailscale
                  </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">Modo de conexión</label>
                    <select
                      value={config.server?.mode ?? "auto"}
                      onChange={(e) =>
                        void persist({
                          ...config,
                          server: {
                            ...(config.server ?? { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false }),
                            mode: e.target.value as AppConfig["server"]["mode"],
                          },
                        })
                      }
                      className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                    >
                      <option value="auto">Automático (Directo + Servidor)</option>
                      <option value="direct_only">Solo modo directo (LAN / Tailscale)</option>
                      <option value="server_only">Solo servidor (ID + Relay)</option>
                    </select>
                  </div>
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">Puerto</label>
                    <input
                      type="number"
                      value={config.server?.port ?? 443}
                      onChange={(e) =>
                        void persist({
                          ...config,
                          server: {
                            ...(config.server ?? { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false }),
                            port: Number(e.target.value) || 443,
                          },
                        })
                      }
                      className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 font-mono text-[13px] text-text-primary"
                    />
                  </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">Host / Dominio del servidor</label>
                    <input
                      value={config.server?.host ?? ""}
                      onChange={(e) =>
                        void persist({
                          ...config,
                          server: {
                            ...(config.server ?? { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false }),
                            host: e.target.value,
                          },
                        })
                      }
                      placeholder="taildesk.tudominio.es (vacío = solo directo)"
                      className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 font-mono text-[13px] text-text-primary"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="text-[12px] font-medium text-text-secondary">Clave pública del servidor (Ed25519)</label>
                    <input
                      value={config.server?.pubkey ?? ""}
                      onChange={(e) =>
                        void persist({
                          ...config,
                          server: {
                            ...(config.server ?? { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false }),
                            pubkey: e.target.value,
                          },
                        })
                      }
                      placeholder="Base64 Ed25519 pubkey"
                      className="h-9 w-full rounded-md border border-border-strong bg-bg-sunken px-3 font-mono text-[13px] text-text-primary"
                    />
                  </div>
                </div>

                <Toggle
                  checked={config.server?.insecure_dev ?? false}
                  onChange={(v) =>
                    void persist({
                      ...config,
                      server: {
                        ...(config.server ?? { mode: "auto", host: "", pubkey: "", port: 443, insecure_dev: false }),
                        insecure_dev: v,
                      },
                    })
                  }
                  label="Modo desarrollo local (sin TLS)"
                  description="Solo para probar con deploy/docker-compose.dev.yml en localhost o LAN"
                />

                <div className="flex flex-wrap items-center gap-3 pt-1">
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={srvTesting}
                    onClick={async () => {
                      setSrvTesting(true);
                      setSrvTestMsg(null);
                      try {
                        const res = await testSignalServer(
                          config.server?.host ?? "",
                          config.server?.port ?? 443,
                          config.server?.insecure_dev ?? false
                        );
                        setSrvTestMsg(res);
                      } catch (e) {
                        setSrvTestMsg(String(e));
                      } finally {
                        setSrvTesting(false);
                      }
                    }}
                  >
                    {srvTesting ? "Probando…" : "Probar conexión"}
                  </Button>
                  {srvTestMsg && (
                    <span className="font-mono text-[12px] text-brand">{srvTestMsg}</span>
                  )}
                </div>
              </div>

              <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="text-[14px] font-medium text-text-primary">Alcance de escucha directo</div>
                    <div className="text-[13px] text-text-secondary">
                      Las IPs públicas de Internet se bloquean siempre automáticamente
                    </div>
                  </div>
                  <select
                    value={config.network.listen_scope}
                    onChange={(e) =>
                      void persist({
                        ...config,
                        network: {
                          ...config.network,
                          listen_scope: e.target.value as AppConfig["network"]["listen_scope"],
                        },
                      })
                    }
                    className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                  >
                    <option value="both">Tailscale y LAN privada</option>
                    <option value="tailscale_only">Solo Tailscale (100.64.0.0/10)</option>
                    <option value="lan_only">Solo red local (LAN)</option>
                  </select>
                </div>

                <div className="border-t border-border-subtle pt-4">
                  <Toggle
                    checked={config.network.prefer_lan}
                    onChange={(v) =>
                      void persist({ ...config, network: { ...config.network, prefer_lan: v } })
                    }
                    label="Preferir LAN directa sobre Tailscale"
                    description="Happy eyeballs paralelo cuando ambos equipos están en la misma red local"
                  />
                </div>

                <div className="border-t border-border-subtle pt-4 font-mono text-[13px] text-text-secondary">
                  Puerto QUIC/UDP activo: <span className="text-brand">{config.network.port}</span> · TLS 1.3 obligatorio
                </div>
              </div>
            </div>
          )}

          {settingsSection === "audio" && (
            <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
              <Toggle
                checked={config.audio.enabled_by_default}
                onChange={(v) =>
                  void persist({ ...config, audio: { ...config.audio, enabled_by_default: v } })
                }
                label="Activar audio remoto al conectar"
                description="Captura de audio del sistema en baja latencia (Opus 48 kHz)"
              />
            </div>
          )}

          {settingsSection === "input" && (
            <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[14px] font-medium text-text-primary">Modo de teclado</div>
                  <div className="text-[13px] text-text-secondary">
                    Traducido envía Unicode exacto (ñ, @, á); Físico envía scancodes directos
                  </div>
                </div>
                <select
                  value={config.keyboard?.mode ?? "translated"}
                  onChange={(e) =>
                    void persist({
                      ...config,
                      keyboard: {
                        ...(config.keyboard ?? { mode: "translated", map_cmd_ctrl: true }),
                        mode: e.target.value as "translated" | "physical",
                      },
                    })
                  }
                  className="h-9 rounded-md border border-border-strong bg-bg-sunken px-3 text-[13px] text-text-primary"
                >
                  <option value="translated">Traducido (recomendado ES/Intl)</option>
                  <option value="physical">Físico (scancodes)</option>
                </select>
              </div>

              <div className="border-t border-border-subtle pt-4">
                <Toggle
                  checked={config.keyboard?.map_cmd_ctrl ?? true}
                  onChange={(v) =>
                    void persist({
                      ...config,
                      keyboard: {
                        ...(config.keyboard ?? { mode: "translated", map_cmd_ctrl: true }),
                        map_cmd_ctrl: v,
                      },
                    })
                  }
                  label="Mapear Cmd ↔ Ctrl entre macOS y Windows"
                  description="Traduce atajos comunes (copiar, pegar, deshacer) automáticamente"
                />
              </div>

              <div className="border-t border-border-subtle pt-4">
                <Toggle
                  checked={captureShortcuts}
                  onChange={setCaptureShortcuts}
                  label="Capturar atajos del sistema"
                  description={
                    IS_MACOS
                      ? "Envía ⌘ Cmd, ⌘+Tab y atajos de macOS al equipo remoto mientras la sesión tiene el foco"
                      : "Envía Win, Alt+Tab y Ctrl+Esc al equipo remoto mientras la sesión tiene el foco"
                  }
                />
              </div>
            </div>
          )}

          {settingsSection === "privacy" && (
            <div className="space-y-4 rounded-lg border border-border-subtle bg-bg-surface p-5">
              <Toggle
                checked={config.security.allow_privacy_mode}
                onChange={(v) =>
                  void persist({
                    ...config,
                    security: { ...config.security, allow_privacy_mode: v },
                  })
                }
                label="Permitir modo privacidad"
                description="Oscurecer la pantalla física del host durante sesiones remotas"
              />
              <div className="border-t border-border-subtle pt-3 text-[13px] text-text-secondary">
                TailDesk no envía telemetría, analíticas ni tráfico a servidores de terceros. Toda la configuración y claves permanecen localmente en tu equipo.
              </div>
            </div>
          )}

          {settingsSection === "about" && (
            <div className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-5 text-[14px]">
              <div className="text-[16px] font-semibold text-text-primary">
                {localDevice.app_name} v{localDevice.version}
              </div>
              <div className="text-text-secondary">
                Escritorio remoto P2P de baja latencia · 100% gratuito, ilimitado y open-source.
              </div>
              <div className="font-mono text-[12px] text-text-tertiary">
                Motor Rust + QUIC (TLS 1.3) + OpenH264/NVENC + Argon2id + Tauri 2 · Licencia MIT / Apache-2.0
              </div>
            </div>
          )}

          {(settingsSection === "recording" || settingsSection === "advanced") && (
            <div className="rounded-lg border border-border-subtle bg-bg-surface p-5 text-[14px] text-text-secondary">
              Configuración de {t(`settings.${settingsSection}`)} guardada automáticamente en{" "}
              <span className="font-mono text-text-primary">config.toml</span>.
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
