import { ArrowLeft, Moon, Sun } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { ConnectionBadge, StatusDot } from "@/components/ui/ConnectionBadge";
import { DeviceCard } from "@/components/ui/DeviceCard";
import { LogoMark, Wordmark } from "@/components/ui/Logo";
import { IdDisplay, Kbd, Toggle } from "@/components/ui/Primitives";
import { DEMO_PEERS } from "@/lib/tauri";
import { useAppStore } from "@/stores/useAppStore";

export function DesignCatalogView() {
  const { theme, setTheme, setRoute } = useAppStore();

  return (
    <div className="flex-1 overflow-y-auto bg-bg-base p-6">
      <div className="mx-auto max-w-4xl space-y-8">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <Button variant="ghost" size="sm" onClick={() => setRoute("home")}>
              <ArrowLeft className="h-4 w-4" /> Volver
            </Button>
            <h1 className="text-[24px] font-semibold text-text-primary">Catálogo de diseño (`/_design`)</h1>
          </div>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
          >
            {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            Tema {theme === "dark" ? "claro" : "oscuro"}
          </Button>
        </div>

        <section className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-5">
          <h2 className="text-[16px] font-semibold">Identidad y botones</h2>
          <div className="flex flex-wrap items-center gap-3">
            <LogoMark className="h-8 w-8" />
            <Wordmark className="text-xl" />
            <Button variant="primary">Conectar</Button>
            <Button variant="secondary">Secundario</Button>
            <Button variant="ghost">Ghost</Button>
            <Button variant="danger">Desconectar</Button>
            <Button variant="primary" loading>
              Conectando
            </Button>
          </div>
        </section>

        <section className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-5">
          <h2 className="text-[16px] font-semibold">Estados semánticos de conexión (13.2)</h2>
          <div className="flex flex-wrap items-center gap-3">
            <ConnectionBadge route="lan_direct" rttMs={2} />
            <ConnectionBadge route="tailscale_direct" rttMs={14} />
            <ConnectionBadge route="tailscale_derp" rttMs={48} />
            <ConnectionBadge route="tailscale_derp" rttMs={220} unstable />
            <ConnectionBadge route="offline" rttMs={null} />
            <StatusDot route="lan_direct" pulse />
            <Kbd>Ctrl+L</Kbd>
          </div>
        </section>

        <section className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-5">
          <h2 className="text-[16px] font-semibold">IdDisplay, Toggle y DeviceCard</h2>
          <div className="max-w-xs">
            <IdDisplay formattedId="482 913 077" />
          </div>
          <div className="max-w-sm">
            <Toggle checked={true} onChange={() => {}} label="Acceso desatendido" description="SPAKE2 + Argon2id" />
          </div>
          <div className="flex flex-wrap gap-4 pt-2">
            {DEMO_PEERS.slice(0, 2).map((p) => (
              <DeviceCard
                key={p.id}
                peer={p}
                onConnect={() => {}}
                onViewOnly={() => {}}
                onFiles={() => {}}
                onToggleFavorite={() => {}}
              />
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
