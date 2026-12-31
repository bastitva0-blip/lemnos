import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { fixtureSnapshot } from '../fixtures/snapshot';
import { AutostartToggle } from './Settings';
import { FirstRun } from './FirstRun';

describe('first run', () => {
  it('starts at step 1 and lists the log folders it found', () => {
    const snap = fixtureSnapshot();
    snap.debug = { ...snap.debug, roots: ['C:\\Users\\me\\.claude\\projects'], missingRoots: [] };
    const html = renderToStaticMarkup(<FirstRun snap={snap} onDone={() => {}} />);
    expect(html).toContain('Step 1 of 3');
    expect(html).toContain('C:\\Users\\me\\.claude\\projects');
    expect(html).toContain('Skip');
  });

  it('says so when no logs exist yet', () => {
    const snap = fixtureSnapshot();
    snap.debug = { ...snap.debug, roots: ['/x'], missingRoots: ['/x'] };
    expect(renderToStaticMarkup(<FirstRun snap={snap} onDone={() => {}} />)).toContain('No Claude Code logs yet');
  });

  it('start at login renders unchecked when off', () => {
    const html = renderToStaticMarkup(<AutostartToggle value={false} onChange={() => {}} />);
    expect(html).not.toContain('checked');
  });
});
