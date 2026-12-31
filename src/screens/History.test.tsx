import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { fixturePastDetail, fixturePastSessions } from '../fixtures/snapshot';
import { matches } from '../lib/past';
import { History } from './History';

describe('History', () => {
  const now = Date.now();
  const list = fixturePastSessions(now);

  it('lists current and older sessions, newest first', () => {
    const html = renderToStaticMarkup(<History list={list} now={now} onOpen={() => {}} />);
    expect(html).toContain('First cut of vector tiles');
    expect(html.indexOf('Stream large CSV imports')).toBeLessThan(html.indexOf('First cut of vector tiles'));
  });

  it('searches name, project, model and outcome', () => {
    const titles = (q: string) => list.filter((s) => matches(s, q)).map((s) => s.id);
    expect(titles('geo')).toEqual(expect.arrayContaining(['p-tiles-v1']));
    expect(titles('HAIKU')).toContain('p-i18n');
    expect(titles('error')).toContain('p-flaky-e2e');
    expect(titles('no such thing')).toEqual([]);
  });

  it('has no detail once the transcript is gone', () => {
    expect(fixturePastDetail('p-rate-limit', now)).toBeNull();
    expect(fixturePastDetail('p-csv-import', now)?.session.title).toBe('Stream large CSV imports');
  });
});
