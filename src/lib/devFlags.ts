// Dev-only URL flags. Always false in production builds.
const params = new URLSearchParams(window.location.search);

export const useFixtures = import.meta.env.DEV && params.get('fixtures') === '1';
export const showDebug = import.meta.env.DEV && params.get('debug') === '1';
