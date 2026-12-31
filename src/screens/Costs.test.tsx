import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { fixturePrefs } from '../fixtures/sessions';
import { fixtureSnapshot } from '../fixtures/snapshot';
import { Bars, Costs } from './Costs';
import { Budget } from './Preferences';

describe('costs screen', () => {
  it('shows the three totals and this month by project and model', () => {
    const html = renderToStaticMarkup(<Costs snap={fixtureSnapshot()} />);
    for (const s of ['$11.04', '$58.90', '$214.60', 'pixel-synth', '$52.40', 'Opus', '$121.45']) {
      expect(html).toContain(s);
    }
    expect(html).toContain('Your subscription price is not included');
    expect(html).not.toContain('Totals are incomplete');
  });

  it('names the models it could not price', () => {
    const snap = fixtureSnapshot();
    snap.totals.incomplete = true;
    snap.costs.unpricedModels = ['claude-new-9'];
    expect(renderToStaticMarkup(<Costs snap={snap} />)).toContain('no price for claude-new-9');
  });

  it('shows a per-day trend on This month with today marked', () => {
    const html = renderToStaticMarkup(<Costs snap={fixtureSnapshot()} />);
    expect(html).toContain('Spend per day this month');
    expect(html).toContain('2026-12-31 (today): $11.04');
  });

  it('scales bars to the largest item', () => {
    const html = renderToStaticMarkup(
      <Bars
        label="x"
        items={[
          { name: 'a', usd: 4 },
          { name: 'b', usd: 1 },
        ]}
      />,
    );
    expect(html).toContain('width:100%');
    expect(html).toContain('width:25%');
  });
});

describe('budget settings', () => {
  it('calls a subscription budget API-equivalent and explains auto-deny', () => {
    const html = renderToStaticMarkup(<Budget prefs={fixturePrefs} save={() => {}} />);
    expect(html).toContain('API-equivalent budget');
    expect(html).toContain('It cannot stop a session');
    expect(html).not.toMatch(/type="checkbox"[^>]*checked/);
  });
});
