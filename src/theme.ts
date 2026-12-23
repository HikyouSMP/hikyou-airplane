// Compatibility aliases for inline styles. Palette ownership stays in CSS.
export const C = {
  // ── ベース
  bg: "var(--color-app-bg)",
  surface: "var(--color-surface)",
  surfaceHi: "var(--color-surface-hi)",
  hover: "var(--color-hover)",
  hoverLight: "var(--color-hover-light)",
  active: "var(--color-active)",

  // ── テキスト
  t1: "var(--color-t1)",   // 主テキスト
  t2: "var(--color-t2)",   // セカンダリ
  t3: "var(--color-t3)",   // ヒント

  // ── ボーダー
  b1: "var(--color-b1)",
  b2: "var(--color-b2)",

  // ── メインカラー (深碧 #174e38)
  green: "var(--color-green)",
  greenDim: "var(--color-green-dim)",
  greenBg: "var(--color-green-bg)",
  greenBdr: "var(--color-green-bdr)",
  greenGlow: "rgba(61,168,92,.36)",

  // ── エラーカラー (muted clay rose)
  danger: "var(--color-danger)",
  dangerDim: "var(--color-danger-dim)",
  dangerBg: "var(--color-danger-bg)",
  dangerBdr: "var(--color-danger-bdr)",

  // ── ローダー固有カラー
  fabric: "var(--color-fabric)",
  fabricBg: "var(--color-fabric-bg)",
  fabricBdr: "var(--color-fabric-bdr)",
  quilt: "var(--color-quilt)",
  quiltBg: "var(--color-quilt-bg)",
  quiltBdr: "var(--color-quilt-bdr)",
  neoforge: "var(--color-neoforge)",
  neoforgeBg: "var(--color-neoforge-bg)",
  neoforgeBdr: "var(--color-neoforge-bdr)",
  forge: "var(--color-forge)",
  forgeBg: "var(--color-forge-bg)",
  forgeBdr: "var(--color-forge-bdr)",
  vanilla: "var(--color-vanilla)",
  vanillaBg: "var(--color-vanilla-bg)",
  vanillaBdr: "var(--color-vanilla-bdr)",

  // ── その他
  success: "var(--color-green)",
  warning: "var(--color-warning)",

  // ── 面・コントロールの角丸
  r: 6,
} as const;
