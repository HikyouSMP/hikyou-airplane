// Turns axis choices into CSS custom properties for the preview.
import type { Choices } from "./axes";

type Surface = {
  bg: string; rail: string; raised: string; raised2: string; line: string;
  text1: string; text2: string; text3: string; accent: string; accentInk: string; glow: string; danger: string; shadow: string;
};

const SURFACES: Record<"ink" | "warm" | "paper" | "dusk", Surface> = {
  ink: {
    bg: "#0f1211", rail: "#0a0c0b", raised: "#151917", raised2: "#1c211f", line: "rgba(226,236,230,.08)",
    text1: "#e6ebe8", text2: "#9aa39e", text3: "#626b66", accent: "#3ab77f", accentInk: "#03140b",
    glow: "rgba(255,212,122,.16)", danger: "#e27c6c", shadow: "none",
  },
  warm: {
    bg: "#14110e", rail: "#0e0c0a", raised: "#1c1814", raised2: "#25201a", line: "rgba(240,225,205,.08)",
    text1: "#efe7dc", text2: "#a99e90", text3: "#6f665b", accent: "#3ab77f", accentInk: "#03140b",
    glow: "rgba(255,190,110,.2)", danger: "#e48a6c", shadow: "none",
  },
  dusk: {
    bg: "#1a1716", rail: "#131110", raised: "#221e1c", raised2: "#2b2623", line: "rgba(250,230,215,.09)",
    text1: "#f1e9e3", text2: "#b3a69c", text3: "#7a6e66", accent: "#3ab77f", accentInk: "#03140b",
    glow: "rgba(255,170,110,.22)", danger: "#e88a70", shadow: "none",
  },
  paper: {
    bg: "#ffffff", rail: "#f3f4f3", raised: "#f6f7f6", raised2: "#eceeed", line: "rgba(20,30,25,.09)",
    text1: "#1d211f", text2: "#545c58", text3: "#8a918d", accent: "#16794b", accentInk: "#ffffff",
    glow: "rgba(255,190,90,.25)", danger: "#b3402e", shadow: "0 1px 2px rgba(20,30,25,.08), 0 4px 16px rgba(20,30,25,.06)",
  },
};

/** The real sky: day is paper, the hours around sunset are warm, night is ink. */
export function surfaceForHour(hour: number): keyof typeof SURFACES {
  if (hour >= 7 && hour < 16) return "paper";
  if (hour >= 16 && hour < 19) return "dusk";
  if (hour >= 5 && hour < 7) return "dusk";
  return "ink";
}

const SPACE: Record<string, number> = { tight: 0.75, standard: 1, generous: 1.5, extreme: 2.1 };

const MOTION: Record<string, { dur: string; ease: string }> = {
  quick: { dur: "120ms", ease: "cubic-bezier(0, 0, 0.2, 1)" },
  material: { dur: "320ms", ease: "cubic-bezier(0.2, 0, 0, 1)" },
  // Damped spring (stiffness ~170, damping ~18) sampled into linear().
  spring: {
    dur: "560ms",
    ease: "linear(0, 0.058 2.4%, 0.21 5%, 0.636 10.6%, 0.86 14.5%, 1.003 18.5%, 1.072 22%, 1.098 25.6%, 1.093 29.5%, 1.04 37.6%, 1.008 44.6%, 0.993 53%, 0.998 70%, 1)",
  },
  none: { dur: "0ms", ease: "linear" },
};

export function themeVars(choices: Choices, hour: number): string {
  const surfaceKey = choices.surface === "daylight" ? surfaceForHour(hour) : (choices.surface as keyof typeof SURFACES);
  const s = SURFACES[surfaceKey] ?? SURFACES.ink;
  const m = MOTION[choices.motion] ?? MOTION.material;
  const u = SPACE[choices.space] ?? 1;
  return [
    `--bg:${s.bg}`, `--rail:${s.rail}`, `--raised:${s.raised}`, `--raised-2:${s.raised2}`, `--line:${s.line}`,
    `--text-1:${s.text1}`, `--text-2:${s.text2}`, `--text-3:${s.text3}`, `--accent:${s.accent}`, `--accent-ink:${s.accentInk}`,
    `--glow:${s.glow}`, `--danger:${s.danger}`, `--shadow:${s.shadow}`,
    `--u:${u}`, `--dur:${m.dur}`, `--ease:${m.ease}`,
  ].join(";");
}
