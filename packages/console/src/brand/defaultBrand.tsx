// OpenMoat's own brand: its mark, and its name and links from `spec/facts/brand.json`, the
// one source of them (ADR-160). A host passes its own `brand` (see `ConsoleBrand`); every
// shell part reads the brand from context and names no product of its own.

import facts from '@openmoat/facts/brand.json';
import type { ConsoleBrand } from './brand';

/** OpenMoat's round crocodile-in-water mark, drawn with the logo tokens. */
function OpenMoatMark() {
  return (
    <svg className="logo" width="28" height="28" viewBox="0 0 64 64" aria-hidden="true">
      <circle className="logo-body" cx="32" cy="32" r="30" />
      <circle className="logo-eye" cx="22" cy="24" r="8" />
      <circle className="logo-eye" cx="42" cy="24" r="8" />
      <circle className="logo-pupil" cx="23" cy="25" r="4" />
      <circle className="logo-pupil" cx="43" cy="25" r="4" />
      <path className="logo-water" d="M2 40 Q12 34 22 40 T42 40 T62 40 V62 H2Z" />
    </svg>
  );
}

export const defaultBrand: ConsoleBrand = {
  productName: facts.product,
  logo: <OpenMoatMark />,
  docsUrl: facts.urls.docs,
  supportUrl: facts.urls.issues,
  // A host that runs a status page or has legal pages passes them; OpenMoat's own are the
  // Cloud app's to pass.
  statusUrl: null,
  legal: [],
};
