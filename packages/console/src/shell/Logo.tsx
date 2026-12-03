/** OpenMoat's round crocodile-in-water mark. */
export function Logo({ size = 28 }: { readonly size?: number }) {
  return (
    <svg className="logo" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <circle className="logo-body" cx="32" cy="32" r="30" />
      <circle className="logo-eye" cx="22" cy="24" r="8" />
      <circle className="logo-eye" cx="42" cy="24" r="8" />
      <circle className="logo-pupil" cx="23" cy="25" r="4" />
      <circle className="logo-pupil" cx="43" cy="25" r="4" />
      <path className="logo-water" d="M2 40 Q12 34 22 40 T42 40 T62 40 V62 H2Z" />
    </svg>
  );
}

/** A 24×24 line icon from an SVG path. */
export function Icon({ d, size = 17 }: { readonly d: string; readonly size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}
