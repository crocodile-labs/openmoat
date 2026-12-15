// White-label branding: what a host passes to put its own name, mark, links and colours
// on the console, checked before any of it reaches the page. The shell reads the
// resolved brand from `BrandContext` and names no product itself; OpenMoat's values are
// the default (`defaultBrand`).
//
// Nothing in a brand is ever HTML: the product name and link labels are rendered as text,
// a logo URL must be this origin's (or a base64 image `data:` URL the host opts in to),
// links must be https, and a colour must be a #rgb or #rrggbb value, written onto the
// shell's wrapper as one of a fixed list of tokens.

import { createContext } from 'react';
import type { ReactNode } from 'react';
import { externalHref, sameOriginHref } from '../lib/href';

/** A logo from an address: this origin's, or a base64 image `data:` URL the host vouches for. */
export interface BrandLogoImage {
  readonly src: string;
  /** Allow `src` to be a `data:image/...;base64,` URL (the host vouches for its content). */
  readonly allowDataUrl?: boolean;
}

/** The colours a brand may set: each is one or more `@openmoat/ui` tokens on the shell's wrapper. */
export type BrandColor = 'accent' | 'accentStrong' | 'onAccent' | 'sidebar' | 'navSelected' | 'navHover' | 'focus';

export const BRAND_TOKENS: Readonly<Record<BrandColor, readonly string[]>> = {
  accent: ['--accent', '--button'],
  accentStrong: ['--accent-strong', '--button-hover'],
  onAccent: ['--on-button'],
  sidebar: ['--sidebar'],
  navSelected: ['--nav-selected', '--sidebar-selected'],
  navHover: ['--nav-hover', '--sidebar-hover'],
  focus: ['--focus'],
};

export interface BrandLink {
  readonly label: string;
  readonly href: string;
}

export interface ConsoleBrand {
  /** The product's name, as text ("OpenMoat"). */
  readonly productName: string;
  /** A React node the host drew itself, or an image address (checked, see `BrandLogoImage`). */
  readonly logo?: ReactNode | BrandLogoImage;
  /** Documentation: the help icon and the local menu's Help go here. https only. */
  readonly docsUrl?: string | null;
  readonly supportUrl?: string | null;
  readonly statusUrl?: string | null;
  readonly legal?: readonly BrandLink[];
  /** Colours, each a #rgb or #rrggbb value; the theme's own tokens otherwise. */
  readonly colors?: Partial<Readonly<Record<BrandColor, string>>>;
}

/** A brand after its checks: every field present, every link and colour safe to use. */
export interface ResolvedBrand {
  readonly productName: string;
  readonly logo: ReactNode;
  readonly docsUrl: string | null;
  readonly supportUrl: string | null;
  readonly statusUrl: string | null;
  readonly legal: readonly BrandLink[];
  /** Token name → colour, for the shell's wrapper. */
  readonly tokens: Readonly<Record<string, string>>;
}

const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;
const DATA_IMAGE = /^data:image\/(?:png|gif|jpeg|webp|svg\+xml);base64,[A-Za-z0-9+/]+={0,2}$/;
const MAX_NAME = 60;

function isImage(logo: unknown): logo is BrandLogoImage {
  return typeof logo === 'object' && logo !== null && 'src' in logo && typeof (logo as { src: unknown }).src === 'string';
}

/** The logo image's address after its check, or null. */
export function logoSrc(logo: BrandLogoImage): string | null {
  const same = sameOriginHref(logo.src);
  if (same !== null) return same;
  return logo.allowDataUrl === true && DATA_IMAGE.test(logo.src) ? logo.src : null;
}

/** A brand's checked colours as token assignments. */
export function brandTokens(colors: ConsoleBrand['colors']): Record<string, string> {
  const out: Record<string, string> = {};
  if (!colors) return out;
  for (const key of Object.keys(BRAND_TOKENS) as BrandColor[]) {
    const value = colors[key];
    if (typeof value !== 'string' || !HEX.test(value)) continue;
    for (const token of BRAND_TOKENS[key]) out[token] = value;
  }
  return out;
}

/**
 * The brand the console runs with: the host's, field by field over `fallback`, each
 * checked. A field that fails its check falls back to nothing (a link, a logo, a colour),
 * never to the raw value.
 */
export function resolveBrand(brand: ConsoleBrand | undefined, fallback: ConsoleBrand): ResolvedBrand {
  const b = brand ?? fallback;
  const rawName = typeof b.productName === 'string' ? b.productName.replace(/\s+/g, ' ').trim() : '';
  const productName = rawName === '' ? fallback.productName : rawName.slice(0, MAX_NAME);
  let logo: ReactNode = null;
  if (isImage(b.logo)) {
    const src = logoSrc(b.logo);
    logo = src === null ? null : <img className="logo" src={src} alt="" width={28} height={28} />;
  } else if (b.logo !== undefined) {
    logo = b.logo;
  }
  const legal = (b.legal ?? []).flatMap((l) => {
    const href = externalHref(l.href);
    return href !== null && typeof l.label === 'string' && l.label.trim() !== '' ? [{ label: l.label, href }] : [];
  });
  return {
    productName,
    logo,
    docsUrl: externalHref(b.docsUrl),
    supportUrl: externalHref(b.supportUrl),
    statusUrl: externalHref(b.statusUrl),
    legal,
    tokens: brandTokens(b.colors),
  };
}

export const BrandContext = createContext<ResolvedBrand | null>(null);
