import { useEffect, useRef } from "react";
import { DrawCommand, drawCommandOnCanvas } from "@/lib/annotations";
import { isTauriRuntime } from "@/lib/tauri";

export function AnnotationOverlay() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const historyRef = useRef<DrawCommand[]>([]);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";

    const resize = () => {
      const c = canvasRef.current;
      if (!c) return;
      c.width = window.innerWidth;
      c.height = window.innerHeight;
      const ctx = c.getContext("2d");
      if (!ctx) return;
      for (const cmd of historyRef.current) {
        drawCommandOnCanvas(ctx, c.width, c.height, cmd);
      }
    };
    resize();
    window.addEventListener("resize", resize);

    let unlisten: (() => void) | null = null;
    if (isTauriRuntime()) {
      void import("@tauri-apps/api/event").then(async ({ listen }) => {
        unlisten = await listen<string>("host-annotation", (ev) => {
          try {
            const cmd = JSON.parse(ev.payload) as DrawCommand;
            if (cmd.op === "clear") {
              historyRef.current = [];
            } else {
              historyRef.current.push(cmd);
            }
            const c = canvasRef.current;
            const ctx = c?.getContext("2d");
            if (c && ctx) {
              drawCommandOnCanvas(ctx, c.width, c.height, cmd);
            }
          } catch {
            // ignore malformed payload
          }
        });
      });
    }

    return () => {
      window.removeEventListener("resize", resize);
      unlisten?.();
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      className="pointer-events-none fixed inset-0 h-screen w-screen bg-transparent"
    />
  );
}
