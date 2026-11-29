export function BrandMark({ size = 24 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
    >
      <rect
        x="2"
        y="2"
        width="28"
        height="28"
        rx="7"
        fill="var(--fp-elevated)"
        stroke="var(--fp-border-strong)"
        strokeWidth="1.5"
      />
      <path
        d="M9.5 9.5H22.5V13H13V15.5H20V19H13V23H9.5V9.5Z"
        fill="var(--fp-primary)"
      />
      <rect x="19" y="19.5" width="3.5" height="3.5" rx="0.75" fill="var(--fp-text)" />
    </svg>
  );
}
