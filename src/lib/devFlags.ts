// Dev-only URL flags. Always false in production builds.
const params = new URLSearchParams(window.location.search);

export const useFixtures = import.meta.env.DEV && params.get('fixtures') === '1';
export const showDebug = import.meta.env.DEV && params.get('debug') === '1';
export const showGallery = import.meta.env.DEV && params.get('gallery') === '1';
/** Dev-only overrides so screens render in a plain browser (with ?fixtures=1). */
export const viewOverride = import.meta.env.DEV ? params.get('view') : null;
