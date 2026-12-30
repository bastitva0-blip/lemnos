import {
  ActivityLine,
  Beacon,
  Button,
  CommandBlock,
  EmptyState,
  Kbd,
  NavItem,
  RiskBadge,
  SectionLabel,
  SessionRow,
  SpendBar,
  StatusGlyph,
  type SessionRowData,
} from './components/ui';
import { sessions, totals } from './fixtures/sessions';

// Dev-only component gallery (?gallery=1): every component, light and dark side by side.
const rows: SessionRowData[] = sessions.map((s) => ({
  id: s.id,
  name: s.project,
  model: s.model,
  status: s.status,
  lastAction: s.lastAction,
  costUsd: s.costUsd,
  contextPct: s.contextPct,
  secondsAgo: s.lastActivitySecAgo,
  activity: s.activity,
}));
const waiting = sessions.find((s) => s.approval)!;

function Panel({ theme }: { theme: 'light' | 'dark' }) {
  return (
    <section data-theme={theme} className="flex-1 space-y-8 bg-bg p-6 text-fg">
      <h1 className="text-title font-semibold capitalize">{theme}</h1>

      <div>
        <SectionLabel>Popover</SectionLabel>
        <div className="w-[380px] space-y-3 rounded-lg border border-line p-3 shadow-pop">
          <SpendBar spent={totals.todayUsd} cap={totals.dailyCapUsd} />
          <div className="divide-y divide-line">
            {rows.map((r) => (
              <SessionRow key={r.id} s={r} />
            ))}
          </div>
        </div>
      </div>

      <div>
        <SectionLabel>Status glyphs</SectionLabel>
        <div className="flex items-center gap-4">
          {(['waiting', 'running', 'idle', 'done', 'error'] as const).map((s) => (
            <span key={s} className="flex items-center gap-1 text-small">
              <StatusGlyph state={s} /> {s}
            </span>
          ))}
          <Beacon state="idle" size={32} />
          <Beacon state="running" size={32} />
          <Beacon state="waiting" size={32} />
        </div>
      </div>

      <div>
        <SectionLabel>Buttons</SectionLabel>
        <div className="flex items-center gap-2">
          <Button variant="primary" hint={<Kbd action="approve" platform="macos" />}>
            Approve
          </Button>
          <Button variant="secondary" hint={<Kbd action="deny" platform="macos" />}>
            Deny
          </Button>
          <Button variant="tertiary">Inspect</Button>
          <Button variant="primary" size="popover" hint={<Kbd action="approve" platform="windows" />}>
            Approve
          </Button>
          <Button variant="secondary" disabled>
            Disabled
          </Button>
        </div>
      </div>

      <div>
        <SectionLabel>Risk and command</SectionLabel>
        <div className="flex flex-col items-start gap-2">
          <RiskBadge level="low" reason="Read-only command" />
          <RiskBadge level={waiting.approval!.risk} reason={waiting.approval!.reason} />
          <RiskBadge level="high" reason="Rewrites or discards git history" />
          <CommandBlock command={waiting.approval!.command} />
        </div>
      </div>

      <div>
        <SectionLabel>Activity</SectionLabel>
        <div className="w-[300px] space-y-2">
          <ActivityLine samples={sessions[1].activity} height={20} />
          <ActivityLine samples={sessions[3].activity} state="idle" />
          <ActivityLine samples={sessions[4].activity} state="error" />
        </div>
      </div>

      <div>
        <SectionLabel>Navigation</SectionLabel>
        <div className="w-[200px] space-y-1 bg-s1 p-2">
          <NavItem selected count={totals.sessions}>
            Sessions
          </NavItem>
          <NavItem count={totals.waiting} invertCount>
            Approvals
          </NavItem>
          <NavItem>Costs</NavItem>
          <NavItem>Settings</NavItem>
        </div>
      </div>

      <div>
        <SectionLabel>Empty state</SectionLabel>
        <EmptyState
          title="No sessions yet"
          body="Start Claude Code in any project and it appears here."
          action={<Button variant="tertiary">Rescan</Button>}
        />
      </div>
    </section>
  );
}

export default function Gallery() {
  return (
    <div className="flex min-h-full overflow-auto">
      <Panel theme="light" />
      <Panel theme="dark" />
    </div>
  );
}
