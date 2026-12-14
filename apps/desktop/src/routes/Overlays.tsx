import { useEffect, useState } from "react";
import { MessageSquare, Settings, ShieldAlert, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { LogoMark } from "@/components/ui/Logo";
import { Toggle } from "@/components/ui/Primitives";
import { useAppStore } from "@/stores/useAppStore";

export function IncomingRequestDialog() {
  const { t } = useTranslation();
  const { incomingPeer, setIncomingPeer, acceptIncoming } = useAppStore();
  const [seconds, setSeconds] = useState(30);
  const [permInput, setPermInput] = useState(true);
  const [permClip, setPermClip] = useState(true);
  const [permFiles, setPermFiles] = useState(true);
  const [permAudio, setPermAudio] = useState(false);

  useEffect(() => {
    if (!incomingPeer) return;
    setSeconds(30);
    const id = setInterval(() => {
      setSeconds((s) => {
        if (s <= 1) {
          setIncomingPeer(null);
          return 0;
        }
        return s - 1;
      });
    }, 1000);
    return () => clearInterval(id);
  }, [incomingPeer, setIncomingPeer]);

  if (!incomingPeer) return null;

  return (
    <div className="fixed inset-0 z-[300] flex items-center justify-center bg-bg-overlay backdrop-blur-sm">
      <div className="w-[440px] rounded-xl border border-border-subtle bg-bg-elevated p-6 shadow-[var(--shadow-lg)]">
        <div className="text-center">
          <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-brand-subtle text-[22px] font-bold text-brand">
            {incomingPeer.name.slice(0, 1).toUpperCase()}
          </div>
          <h2 className="mt-3 text-[20px] font-semibold text-text-primary">
            {t("incoming.wantsToConnect", { name: incomingPeer.name })}
          </h2>
          <p className="mt-1 text-[13px] text-text-secondary">
            {incomingPeer.tailscale_user ?? "LAN"} · {incomingPeer.ip}
          </p>
          <p className="mt-1 font-mono text-[12px] text-text-tertiary">
            Huella: {incomingPeer.fingerprint}
          </p>
        </div>

        {incomingPeer.route === "tailscale_derp" && (
          <div className="mt-4 flex items-center gap-2 rounded-md bg-warning/15 px-3 py-2 text-[12px] text-warning">
            <ShieldAlert className="h-4 w-4 shrink-0" />
            Conexión vía relay DERP
          </div>
        )}

        <div className="mt-5 space-y-3 border-t border-border-subtle pt-4">
          <div className="text-[11px] font-semibold uppercase tracking-[0.06em] text-text-tertiary">
            {t("incoming.permissions")}
          </div>
          <Toggle checked={true} onChange={() => {}} disabled label={t("incoming.permView")} />
          <Toggle checked={permInput} onChange={setPermInput} label={t("incoming.permInput")} />
          <Toggle checked={permClip} onChange={setPermClip} label={t("incoming.permClipboard")} />
          <Toggle checked={permFiles} onChange={setPermFiles} label={t("incoming.permFiles")} />
          <Toggle checked={permAudio} onChange={setPermAudio} label={t("incoming.permAudio")} />
        </div>

        <div className="mt-6 grid grid-cols-2 gap-3">
          <Button variant="secondary" size="lg" className="justify-center" onClick={() => setIncomingPeer(null)}>
            {t("actions.reject")}
          </Button>
          <Button variant="primary" size="lg" className="justify-center" onClick={acceptIncoming}>
            {t("actions.accept")} (0:{seconds.toString().padStart(2, "0")})
          </Button>
        </div>
      </div>
    </div>
  );
}

export function ActiveHostIndicator() {
  const { t } = useTranslation();
  const { activeIncomingHost, disconnectIncomingHost } = useAppStore();
  if (!activeIncomingHost) return null;

  return (
    <div className="fixed bottom-4 right-4 z-[400] flex h-14 items-center gap-3 rounded-xl border border-brand bg-bg-overlay px-3 shadow-[var(--shadow-lg)] backdrop-blur-md">
      <div className="flex h-8 w-8 items-center justify-center rounded-full bg-brand-subtle text-[13px] font-bold text-brand">
        {activeIncomingHost.name.slice(0, 1).toUpperCase()}
      </div>
      <div className="text-[13px]">
        <div className="font-semibold text-text-primary">{activeIncomingHost.name}</div>
        <div className="font-mono text-[11px] text-success">● Activa</div>
      </div>
      <Button variant="icon" size="sm" aria-label="Permisos">
        <Settings className="h-4 w-4" />
      </Button>
      <Button variant="icon" size="sm" aria-label="Chat">
        <MessageSquare className="h-4 w-4" />
      </Button>
      <Button variant="danger" size="sm" onClick={disconnectIncomingHost}>
        <X className="h-4 w-4" />
        {t("actions.disconnect")}
      </Button>
    </div>
  );
}

export function OnboardingDialog() {
  const { t } = useTranslation();
  const { showOnboarding, setShowOnboarding, localDevice } = useAppStore();
  const [step, setStep] = useState(0);
  if (!showOnboarding) return null;

  return (
    <div className="fixed inset-0 z-[300] flex items-center justify-center bg-bg-overlay backdrop-blur-sm">
      <div className="flex h-[460px] w-[640px] flex-col justify-between rounded-xl border border-border-subtle bg-bg-elevated p-8 shadow-[var(--shadow-lg)]">
        <div>
          <div className="flex items-center gap-2">
            {[0, 1, 2].map((i) => (
              <span
                key={i}
                className={`h-2 rounded-full transition-all ${
                  i === step ? "w-6 bg-brand" : "w-2 bg-border-strong"
                }`}
              />
            ))}
          </div>

          {step === 0 && (
            <div className="mt-10 text-center">
              <LogoMark className="mx-auto h-16 w-16" />
              <h1 className="mt-4 text-[32px] font-bold leading-10 text-text-primary">
                {t("app.tagline")}
              </h1>
              <p className="mx-auto mt-2 max-w-md text-[14px] text-text-secondary">
                Escritorio remoto directo sobre LAN y Tailscale, cifrado de extremo a extremo y sin servidores de terceros.
              </p>
            </div>
          )}

          {step === 1 && (
            <div className="mt-8 space-y-4">
              <h2 className="text-[20px] font-semibold text-text-primary">Nombre y red</h2>
              <input
                defaultValue={localDevice.device_name}
                className="h-10 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[14px] text-text-primary"
              />
              <div className="rounded-md border border-border-subtle bg-bg-surface p-3 text-[13px] text-success">
                ✓ Escucha restringida a Tailscale y LAN privada (nunca IP pública)
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="mt-8 space-y-4">
              <h2 className="text-[20px] font-semibold text-text-primary">Acceso desatendido (opcional)</h2>
              <p className="text-[13px] text-text-secondary">
                Autenticación SPAKE2 + Argon2id: tu contraseña nunca viaja por la red.
              </p>
              <input
                type="password"
                placeholder="Contraseña (mín. 10 caracteres)"
                className="h-10 w-full rounded-md border border-border-strong bg-bg-sunken px-3 text-[14px] text-text-primary"
              />
            </div>
          )}
        </div>

        <div className="flex justify-between">
          <Button variant="ghost" onClick={() => setShowOnboarding(false)}>
            Saltar
          </Button>
          {step < 2 ? (
            <Button variant="primary" onClick={() => setStep(step + 1)}>
              {step === 0 ? "Empezar" : "Siguiente"}
            </Button>
          ) : (
            <Button variant="primary" onClick={() => setShowOnboarding(false)}>
              Terminar
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
