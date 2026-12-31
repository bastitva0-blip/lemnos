import type React from 'react';
import { ago, ctx, usd } from '../../lib/format';
import type { RiskLevel, Status } from '../../lib/types';
import { ActivityLine } from './ActivityLine';
import { Button } from './Button';
import { Kbd } from './Kbd';
import { RiskBadge } from './RiskBadge';
import { StatusGlyph } from './StatusGlyph';

export interface SessionRowData {
  id: string;
  name: string;
  /** Project folder, shown after the name. */
  folder: string | null;
  model: string | null;
  status: Status;
  lastAction: string | null;
  costUsd: number | null;
  contextPct: number | null;
  secondsAgo: number;
  activity: number[];
  /** The session's agent can answer approvals; Approve/Deny render only then. */
  canApprove: boolean;
  /** The pending permission request, when waiting. */
  approvalId: number | null;
  /** Requests queued behind this one in the same session. */
  moreWaiting: number;
  risk: { level: RiskLevel; reason: string } | null;
}

export function SessionRow({
  s,
  size = 'popover',
  onApprove,
  onDeny,
  onInspect,
  onOpen,
}: {
  s: SessionRowData;
  size?: 'popover' | 'window';
  onApprove?: () => void;
  onDeny?: () => void;
  onInspect?: () => void;
  /** Makes the whole row a button, e.g. to open the session. */
  onOpen?: () => void;
}) {
  const waiting = s.status === 'waiting';
  const muted = s.status === 'done' ? 'text-fg2' : '';
  return (
    <div
      className={`rounded-lg px-3 py-3 ${waiting ? 'inverted' : ''} ${muted} ${onOpen && !waiting ? 'cursor-default transition-colors duration-100 ease-out hover:bg-s2' : ''}`}
      {...(onOpen && {
        role: 'button',
        tabIndex: 0,
        'aria-label': `${s.name}, ${s.status}`,
        onClick: onOpen,
        onKeyDown: (e: React.KeyboardEvent) => {
          if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) {
            e.preventDefault();
            onOpen();
          }
        },
      })}
    >
      <div className="flex items-center gap-2">
        <StatusGlyph state={s.status} size={16} />
        <span className="min-w-0 truncate text-heading font-semibold">{s.name}</span>
        {s.folder && <span className="shrink-0 text-small text-fg2">{s.folder}</span>}
        {s.model && <span className="font-mono text-mono-sm text-fg2">{s.model}</span>}
        <span className="ml-auto font-mono text-mono tabular-nums">{s.costUsd === null ? '—' : usd(s.costUsd)}</span>
      </div>
      <div className="mt-1 flex items-center gap-2 pl-6 text-small text-fg2">
        <span className="min-w-0 truncate">
          {waiting && s.risk && (
            <span className="mr-2" title={s.risk.reason}>
              <RiskBadge level={s.risk.level} />
            </span>
          )}
          {waiting && s.moreWaiting > 0 && <span className="mr-2">+{s.moreWaiting} more</span>}
          {s.status === 'error' && <span className="underline">Error</span>}
          {s.status === 'error' && s.lastAction ? ' · ' : null}
          {s.lastAction}
        </span>
        <span className="ml-auto shrink-0 font-mono text-mono-sm tabular-nums">
          {s.contextPct !== null && `${ctx(s.contextPct)} · `}
          {ago(s.secondsAgo)}
        </span>
      </div>
      {(s.status === 'running' || s.status === 'error') && (
        <div className="mt-2 pl-6">
          <ActivityLine
            samples={s.activity}
            state={s.status === 'error' ? 'error' : 'live'}
            height={size === 'popover' ? 16 : 20}
          />
        </div>
      )}
      {waiting && s.canApprove && (
        <div className="mt-3 flex items-center gap-2 pl-6" onClick={(e) => e.stopPropagation()}>
          {/* High-risk requests need a click; the keyboard shortcut skips them. */}
          <Button
            variant="primary"
            size={size}
            onClick={onApprove}
            hint={s.risk?.level === 'high' ? undefined : <Kbd action="approve" />}
          >
            Approve
          </Button>
          <Button variant="secondary" size={size} onClick={onDeny}>
            Deny
          </Button>
          <Button variant="tertiary" size={size} onClick={onInspect} className="ml-auto">
            Inspect
          </Button>
        </div>
      )}
    </div>
  );
}
