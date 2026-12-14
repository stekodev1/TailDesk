import { CircleOff, Network, RadioTower, ShieldCheck, WifiOff } from "lucide-react";
import { useTranslation } from "react-i18next";
import { RouteKind } from "@/lib/tauri";

export function StatusDot({
  route,
  pulse = false,
}: {
  route: RouteKind;
  pulse?: boolean;
}) {
  const color =
    route === "lan_direct"
      ? "bg-success"
      : route === "tailscale_direct"
        ? "bg-brand"
        : route === "tailscale_derp"
          ? "bg-warning"
          : "bg-text-disabled";

  return (
    <span className="relative inline-flex h-2 w-2">
      {pulse && route !== "offline" && (
        <span className={`absolute inline-flex h-full w-full animate-ping rounded-full opacity-60 ${color}`} />
      )}
      <span className={`relative inline-flex h-2 w-2 rounded-full ${color}`} />
    </span>
  );
}

export function ConnectionBadge({
  route,
  rttMs,
  unstable = false,
}: {
  route: RouteKind;
  rttMs: number | null;
  unstable?: boolean;
}) {
  const { t } = useTranslation();

  if (unstable) {
    return (
      <span className="inline-flex h-[22px] items-center gap-1 rounded-full bg-danger/15 px-2 text-[12px] font-medium text-danger">
        <WifiOff className="h-3 w-3" />
        {t("route.unstable")}
      </span>
    );
  }

  if (route === "lan_direct") {
    return (
      <span className="inline-flex h-[22px] items-center gap-1 rounded-full bg-success/15 px-2 text-[12px] font-medium text-success">
        <Network className="h-3 w-3" />
        {t("route.lan", { ms: rttMs ?? 1 })}
      </span>
    );
  }

  if (route === "tailscale_direct") {
    return (
      <span className="inline-flex h-[22px] items-center gap-1 rounded-full bg-brand-subtle px-2 text-[12px] font-medium text-brand">
        <ShieldCheck className="h-3 w-3" />
        {t("route.tailscale", { ms: rttMs ?? 12 })}
      </span>
    );
  }

  if (route === "tailscale_derp") {
    return (
      <span className="inline-flex h-[22px] items-center gap-1 rounded-full bg-warning/15 px-2 text-[12px] font-medium text-warning">
        <RadioTower className="h-3 w-3" />
        {t("route.relay", { ms: rttMs ?? 48 })}
      </span>
    );
  }

  return (
    <span className="inline-flex h-[22px] items-center gap-1 rounded-full bg-bg-elevated px-2 text-[12px] font-medium text-text-disabled">
      <CircleOff className="h-3 w-3" />
      {t("route.offline")}
    </span>
  );
}
