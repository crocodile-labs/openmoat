// The checks every address the shell gets from its host passes before it becomes a link.
// A workspace-menu row, a workspace's address, the bell or a New item may only point
// inside the host's own origin; documentation and support links may point anywhere on
// https. Anything else (`javascript:`, `data:`, another origin, a protocol-relative
// `//evil.example`) is dropped, and the row with it.

/** The page's origin, or null outside a browser. */
function pageOrigin(): string | null {
  return typeof window === 'undefined' ? null : window.location.origin;
}

/**
 * `href` as a path inside this origin (`/acme-labs/members?x=1#y`), or null when it
 * leaves it. A path that starts with one `/` is kept as it is; a full URL is kept only
 * when its origin is the page's.
 */
export function sameOriginHref(href: string | null | undefined): string | null {
  if (typeof href !== 'string' || href === '') return null;
  // Control characters and backslashes are how browsers are talked into another host.
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f\\]/.test(href)) return null;
  if (href.startsWith('/') && !href.startsWith('//')) return href;
  const origin = pageOrigin();
  if (origin === null) return null;
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if ((url.protocol !== 'https:' && url.protocol !== 'http:') || url.origin !== origin) return null;
  return `${url.pathname}${url.search}${url.hash}`;
}

/** `href` when it is an https address (or http on loopback, for a local host), else null. */
export function externalHref(href: string | null | undefined): string | null {
  if (typeof href !== 'string' || href === '') return null;
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f\\]/.test(href)) return null;
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.protocol === 'https:') return url.href;
  if (url.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) return url.href;
  return null;
}

/**
 * `page` (`solutions/mcp-servers/`) under the brand's checked documentation address, or
 * the start page without one; null when the brand has no documentation. Screens name a
 * page, never a site, so a host's own brand moves every help link with it.
 */
export function docsHref(docsUrl: string | null, page = ''): string | null {
  if (docsUrl === null) return null;
  return externalHref(`${docsUrl.endsWith('/') ? docsUrl : `${docsUrl}/`}${page.replace(/^\/+/, '')}`);
}
