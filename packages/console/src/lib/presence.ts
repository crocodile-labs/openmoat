// A popup's close animation (a menu, a picker's list): when it closes it stays on the
// page for its 100ms fade, marked `data-state="closed"` (which @openmoat/ui draws as the
// fade and which takes no clicks), then leaves. Where nothing animates (the person asked
// for reduced motion, or the browser has no Web Animations, as in tests) it leaves at
// once. Focus goes back to the opener when it closes, not when it leaves, so the fade
// never holds the keyboard.

import { useEffect, useState } from 'react';
import type { AnimationEvent } from 'react';

/** Longest a closing popup waits for its fade before it leaves anyway (the fade is 100ms). */
const EXIT_LIMIT_MS = 250;

export interface Presence {
  /** Whether to render the popup: while open, and while its close fade plays. */
  readonly mounted: boolean;
  /** Spread on the popup's root: its `data-state` and the end of its fade. */
  readonly props: {
    readonly 'data-state': 'open' | 'closed';
    readonly onAnimationEnd: (e: AnimationEvent<HTMLElement>) => void;
  };
}

function closeAnimates(): boolean {
  if (typeof window === 'undefined' || typeof Element.prototype.getAnimations !== 'function') return false;
  return !(window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false);
}

export function usePresence(open: boolean): Presence {
  const [closing, setClosing] = useState(false);
  const [was, setWas] = useState(open);
  // Adjusting state while rendering (React's pattern for state derived from a prop): the
  // render that closes it already draws the fade.
  if (open !== was) {
    setWas(open);
    setClosing(!open && closeAnimates());
  }

  useEffect(() => {
    if (!closing) return;
    const t = setTimeout(() => setClosing(false), EXIT_LIMIT_MS);
    return () => clearTimeout(t);
  }, [closing]);

  return {
    mounted: open || closing,
    props: {
      'data-state': open ? 'open' : 'closed',
      onAnimationEnd: (e) => {
        if (e.target === e.currentTarget && !open) setClosing(false);
      },
    },
  };
}
