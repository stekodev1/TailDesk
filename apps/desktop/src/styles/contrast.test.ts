import { describe, expect, it } from "vitest";

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "");
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastRatio(fg: string, bg: string): number {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

describe("Section 13.2 & 13.12 WCAG AA design token contrast", () => {
  it("dark theme primary/secondary text and brand controls meet WCAG AA", () => {
    // Primary & secondary text on base/surface >= 4.5:1
    expect(contrastRatio("#E8ECF4", "#0B0E14")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#E8ECF4", "#121722")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#A3ADC2", "#0B0E14")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#A3ADC2", "#121722")).toBeGreaterThanOrEqual(4.5);
    // Primary button text (--on-brand on --brand) >= 4.5:1
    expect(contrastRatio("#04201C", "#2DD4BF")).toBeGreaterThanOrEqual(4.5);
    // Semantic indicators on dark surface >= 3.0:1
    expect(contrastRatio("#2DD4BF", "#121722")).toBeGreaterThanOrEqual(3.0);
    expect(contrastRatio("#22C55E", "#121722")).toBeGreaterThanOrEqual(3.0);
    expect(contrastRatio("#F5B544", "#121722")).toBeGreaterThanOrEqual(3.0);
    expect(contrastRatio("#F05252", "#121722")).toBeGreaterThanOrEqual(3.0);
  });

  it("light theme primary/secondary text and brand controls meet WCAG AA", () => {
    expect(contrastRatio("#0E1320", "#F6F8FB")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#0E1320", "#FFFFFF")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#4B5568", "#F6F8FB")).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio("#4B5568", "#FFFFFF")).toBeGreaterThanOrEqual(4.5);
    // Primary button (--on-brand on --brand) >= 3.0:1 (large/bold UI)
    expect(contrastRatio("#FFFFFF", "#0D9488")).toBeGreaterThanOrEqual(3.5);
  });
});
