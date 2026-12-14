import type { MouseEvent } from "react";
import { Eye, Folder, Laptop, Monitor, Star } from "lucide-react";
import { useTranslation } from "react-i18next";
import { PeerDevice } from "@/lib/tauri";
import { Button } from "./Button";
import { ConnectionBadge, StatusDot } from "./ConnectionBadge";

export function DeviceCard({
  peer,
  onConnect,
  onViewOnly,
  onFiles,
  onToggleFavorite,
  onContextMenu,
}: {
  peer: PeerDevice;
  onConnect: () => void;
  onViewOnly: () => void;
  onFiles: () => void;
  onToggleFavorite: () => void;
  onContextMenu?: (e: MouseEvent, peer: PeerDevice) => void;
}) {
  const { t } = useTranslation();

  return (
    <div
      onDoubleClick={onConnect}
      onContextMenu={(e) => {
        if (onContextMenu) {
          e.preventDefault();
          e.stopPropagation();
          onContextMenu(e, peer);
        }
      }}
      className="group relative flex h-[196px] w-[232px] cursor-pointer flex-col overflow-hidden rounded-lg border border-border-subtle bg-bg-surface transition-all duration-fast ease-standard hover:-translate-y-0.5 hover:border-border-strong hover:shadow-[var(--shadow-md)]"
    >
      {/* 16:9 thumbnail preview */}
      <div className="relative flex h-[112px] w-full items-center justify-center bg-bg-sunken">
        {peer.os === "macos" ? (
          <Laptop className="h-9 w-9 text-text-tertiary" />
        ) : (
          <Monitor className="h-9 w-9 text-text-tertiary" />
        )}
        <div className="absolute right-2.5 top-2.5">
          <StatusDot route={peer.route} />
        </div>
        <button
          type="button"
          aria-label="Favorito"
          onClick={(e) => {
            e.stopPropagation();
            onToggleFavorite();
          }}
          className="absolute left-2.5 top-2.5 rounded-md p-1 text-text-tertiary hover:text-warning"
        >
          <Star className={`h-4 w-4 ${peer.favorite ? "fill-warning text-warning" : ""}`} />
        </button>

        {/* Hover floating actions */}
        <div className="absolute inset-0 flex items-center justify-center gap-1.5 bg-bg-overlay opacity-0 backdrop-blur-sm transition-opacity duration-fast group-hover:opacity-100">
          <Button
            variant="primary"
            size="sm"
            onClick={(e) => {
              e.stopPropagation();
              onConnect();
            }}
          >
            {t("actions.connect")}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            aria-label={t("actions.viewOnly")}
            onClick={(e) => {
              e.stopPropagation();
              onViewOnly();
            }}
          >
            <Eye className="h-4 w-4" />
          </Button>
          <Button
            variant="secondary"
            size="sm"
            aria-label={t("actions.files")}
            onClick={(e) => {
              e.stopPropagation();
              onFiles();
            }}
          >
            <Folder className="h-4 w-4" />
          </Button>
        </div>
      </div>

      {/* Footer info */}
      <div className="flex flex-1 flex-col justify-between p-3">
        <div className="flex items-center justify-between gap-2">
          <span className="truncate text-[15px] font-semibold text-text-primary">{peer.name}</span>
          <span className="font-mono text-[12px] text-text-tertiary">{peer.formatted_id}</span>
        </div>
        <div>
          <ConnectionBadge route={peer.route} rttMs={peer.rtt_ms} />
        </div>
      </div>
    </div>
  );
}

export function DeviceRow({
  peer,
  onConnect,
  onViewOnly,
  onContextMenu,
}: {
  peer: PeerDevice;
  onConnect: () => void;
  onViewOnly: () => void;
  onContextMenu?: (e: MouseEvent, peer: PeerDevice) => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      onDoubleClick={onConnect}
      onContextMenu={(e) => {
        if (onContextMenu) {
          e.preventDefault();
          e.stopPropagation();
          onContextMenu(e, peer);
        }
      }}
      className="flex h-14 cursor-pointer items-center justify-between gap-4 rounded-md border border-border-subtle bg-bg-surface px-4 transition-colors duration-fast hover:border-border-strong hover:bg-bg-elevated"
    >
      <div className="flex min-w-0 items-center gap-3">
        <StatusDot route={peer.route} />
        <Monitor className="h-4 w-4 shrink-0 text-text-secondary" />
        <span className="truncate text-[14px] font-semibold text-text-primary">{peer.name}</span>
        <span className="font-mono text-[13px] text-text-tertiary">{peer.formatted_id}</span>
      </div>
      <div className="flex items-center gap-3">
        <ConnectionBadge route={peer.route} rttMs={peer.rtt_ms} />
        <Button variant="primary" size="sm" onClick={onConnect}>
          {t("actions.connect")}
        </Button>
        <Button variant="icon" size="sm" aria-label={t("actions.viewOnly")} onClick={onViewOnly}>
          <Eye className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}
