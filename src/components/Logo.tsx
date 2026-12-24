/** The supplied mark, redrawn small: clipboard, coral clasp and the morphing loop. */
export function Logo({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 1024 1024" aria-hidden="true">
      <rect x="150" y="120" width="620" height="800" rx="90" fill="#AFC6B2" opacity=".75" transform="rotate(-7 460 520)" />
      <rect x="190" y="130" width="640" height="800" rx="90" fill="#F7F5EF" />
      <rect x="370" y="60" width="280" height="160" rx="60" fill="#E98F72" />
      <rect x="450" y="104" width="120" height="58" rx="29" fill="#24372F" />
      <g fill="none" strokeLinecap="round" strokeWidth="46">
        <path d="M310 372H620" stroke="#AFC6B2" />
        <path d="M310 494H520" stroke="#69B8AE" />
        <path d="M310 616H440" stroke="#E98F72" />
      </g>
      <path d="M560 690a130 130 0 1 1 214 92L872 884" fill="none" stroke="#69B8AE" strokeWidth="64" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="688" cy="672" r="42" fill="#E98F72" />
    </svg>
  );
}
