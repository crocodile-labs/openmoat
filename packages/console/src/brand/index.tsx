// The brand the console's parts read: the host's, checked, or OpenMoat's by default.

import { useContext } from 'react';
import { BrandContext, resolveBrand } from './brand';
import type { ResolvedBrand } from './brand';
import { defaultBrand } from './defaultBrand';

export { BRAND_TOKENS, BrandContext, brandTokens, logoSrc, resolveBrand } from './brand';
export type { BrandColor, BrandLink, BrandLogoImage, ConsoleBrand, ResolvedBrand } from './brand';
export { defaultBrand } from './defaultBrand';

const DEFAULT: ResolvedBrand = resolveBrand(undefined, defaultBrand);

/** The brand of the console this part sits in. */
export function useBrand(): ResolvedBrand {
  return useContext(BrandContext) ?? DEFAULT;
}

/** The product's name as the brand gives it, for a screen's own words ("This week OpenMoat…"). */
export function useProduct(): string {
  return useBrand().productName;
}

/** The brand's mark (the host's node, or its checked image), for a host's own pages. */
export function BrandLogo() {
  return <>{useBrand().logo}</>;
}
