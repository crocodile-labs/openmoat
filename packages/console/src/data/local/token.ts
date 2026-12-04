// The run's token on the page of `openmoat serve` (ADR-157). The link carries it in the
// fragment (`#token=<64 hex>`), which a browser never sends to a server or in a
// `Referer`. The page takes it out of the address at once, so it is not left in the
// address bar or a bookmark, and keeps it in this tab's sessionStorage, so a reload of
// the same tab still works; no other tab, site or port can read it there.

const KEY = 'openmoat-serve-token';
const SHAPE = /^[0-9a-f]{64}$/;

/** What `readToken` needs of the page; the real `window` in the browser. */
export interface TokenPage {
  readonly location: { readonly hash: string; readonly pathname: string; readonly search: string };
  readonly history: { replaceState(data: unknown, unused: string, url?: string): void };
  readonly sessionStorage: Pick<Storage, 'getItem' | 'setItem'>;
}

/** The token from the link, or from this tab's earlier load; `null` when there is none. */
export function readToken(page: TokenPage): string | null {
  const fromLink = new URLSearchParams(page.location.hash.replace(/^#/, '')).get('token');
  if (fromLink !== null) {
    page.history.replaceState(null, '', `${page.location.pathname}${page.location.search}`);
    if (!SHAPE.test(fromLink)) return null;
    try {
      page.sessionStorage.setItem(KEY, fromLink);
    } catch {
      // Storage off: the token still works until this page is reloaded.
    }
    return fromLink;
  }
  try {
    const kept = page.sessionStorage.getItem(KEY);
    return kept !== null && SHAPE.test(kept) ? kept : null;
  } catch {
    return null;
  }
}
