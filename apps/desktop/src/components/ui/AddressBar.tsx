import { useEffect, useRef, useState } from "react";
import { ArrowRight, Search } from "lucide-react";
import { useTranslation } from "react-i18next";
import { normalizeDeviceQuery, PeerDevice } from "@/lib/tauri";
import { Button } from "./Button";
import { ConnectionBadge } from "./ConnectionBadge";

export function AddressBar({
  peers,
  onConnect,
}: {
  peers: PeerDevice[];
  onConnect: (queryOrPeer: string | PeerDevice) => void;
}) {
  const { t } = useTranslation();
  const [value, setValue] = useState("");
  const [open, setOpen] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const norm = normalizeDeviceQuery(value).toLowerCase();
  const filtered = norm
    ? peers.filter(
        (p) =>
          p.name.toLowerCase().includes(norm) ||
          p.id.includes(norm) ||
          p.ip.includes(norm)
      )
    : [];

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = normalizeDeviceQuery(value);
    if (!cleaned) return;
    const match = peers.find(
      (p) =>
        p.id === cleaned ||
        p.name.toLowerCase() === cleaned.toLowerCase() ||
        p.ip === cleaned
    );
    onConnect(match ?? cleaned);
    setOpen(false);
  };

  return (
    <div className="relative">
      <form
        onSubmit={submit}
        className="flex h-12 items-center gap-2 rounded-lg border border-border-strong bg-bg-sunken pl-3.5 pr-1.5 transition-shadow duration-fast focus-within:border-brand focus-within:shadow-[var(--shadow-glow-brand)]"
      >
        <Search className="h-[18px] w-[18px] shrink-0 text-text-tertiary" />
        <input
          ref={inputRef}
          value={value}
          onChange={(e) => {
            setValue(e.target.value);
            setOpen(true);
          }}
          onFocus={() => setOpen(true)}
          onBlur={() => setTimeout(() => setOpen(false), 150)}
          placeholder="Código de 6 dígitos (LAN o Tailscale) o IP del equipo..."
          aria-label="Código de 6 dígitos o IP del equipo"
          className="h-full flex-1 bg-transparent text-[14px] text-text-primary placeholder:text-text-tertiary focus:outline-none"
        />
        <Button type="submit" variant="primary" size="md">
          {t("addressBar.connect")}
          <ArrowRight className="h-4 w-4" />
        </Button>
      </form>

      {open && filtered.length > 0 && (
        <div className="absolute left-0 right-0 top-[54px] z-[100] rounded-lg border border-border-subtle bg-bg-elevated p-1.5 shadow-[var(--shadow-lg)]">
          {filtered.map((peer) => (
            <button
              key={peer.id}
              type="button"
              onMouseDown={() => {
                onConnect(peer);
                setOpen(false);
              }}
              className="flex w-full items-center justify-between rounded-md px-3 py-2 text-left transition-colors hover:bg-bg-surface"
            >
              <div>
                <div className="text-[14px] font-medium text-text-primary">{peer.name}</div>
                <div className="font-mono text-[12px] text-text-tertiary">{peer.formatted_id} · {peer.ip}</div>
              </div>
              <ConnectionBadge route={peer.route} rttMs={peer.rtt_ms} />
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
