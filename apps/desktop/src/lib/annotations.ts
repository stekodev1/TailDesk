export interface DrawCommand {
  op: "pen" | "arrow" | "rect" | "circle" | "clear";
  color?: string;
  x1?: number;
  y1?: number;
  x2?: number;
  y2?: number;
  points?: [number, number][];
}

export function drawCommandOnCanvas(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  cmd: DrawCommand
) {
  if (cmd.op === "clear") {
    ctx.clearRect(0, 0, w, h);
    return;
  }
  ctx.save();
  ctx.strokeStyle = cmd.color ?? "#EF4444";
  ctx.fillStyle = cmd.color ?? "#EF4444";
  ctx.lineWidth = 4;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.shadowColor = "rgba(0,0,0,0.45)";
  ctx.shadowBlur = 4;

  if (cmd.op === "pen" && cmd.points && cmd.points.length >= 2) {
    ctx.beginPath();
    ctx.moveTo(cmd.points[0][0] * w, cmd.points[0][1] * h);
    for (let i = 1; i < cmd.points.length; i++) {
      ctx.lineTo(cmd.points[i][0] * w, cmd.points[i][1] * h);
    }
    ctx.stroke();
  } else if (
    cmd.x1 !== undefined &&
    cmd.y1 !== undefined &&
    cmd.x2 !== undefined &&
    cmd.y2 !== undefined
  ) {
    const x1 = cmd.x1 * w;
    const y1 = cmd.y1 * h;
    const x2 = cmd.x2 * w;
    const y2 = cmd.y2 * h;
    if (cmd.op === "rect") {
      ctx.strokeRect(x1, y1, x2 - x1, y2 - y1);
    } else if (cmd.op === "circle") {
      const cx = (x1 + x2) / 2;
      const cy = (y1 + y2) / 2;
      const rx = Math.abs(x2 - x1) / 2;
      const ry = Math.abs(y2 - y1) / 2;
      ctx.beginPath();
      ctx.ellipse(cx, cy, Math.max(2, rx), Math.max(2, ry), 0, 0, Math.PI * 2);
      ctx.stroke();
    } else if (cmd.op === "arrow") {
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.stroke();
      const angle = Math.atan2(y2 - y1, x2 - x1);
      const head = 16;
      ctx.beginPath();
      ctx.moveTo(x2, y2);
      ctx.lineTo(
        x2 - head * Math.cos(angle - Math.PI / 6),
        y2 - head * Math.sin(angle - Math.PI / 6)
      );
      ctx.lineTo(
        x2 - head * Math.cos(angle + Math.PI / 6),
        y2 - head * Math.sin(angle + Math.PI / 6)
      );
      ctx.closePath();
      ctx.fill();
    }
  }
  ctx.restore();
}
