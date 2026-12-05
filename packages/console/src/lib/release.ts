// The current release, from the facts (ADR-160): never written by hand in a screen.
import release from '@openmoat/facts/release.json';

/** The newest release ("0.32.0"): a machine on an older one shows the newer as available. */
export const LATEST_RELEASE: string = release.version;
