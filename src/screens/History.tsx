import { useState } from 'react';
import { usd, when } from '../lib/format';
import { matches, outcome } from '../lib/past';
import type { PastSession } from '../lib/types';

/** Every session Lemnos has seen, from its own index, newest first. */
export function History({
  list,
  now,
  onOpen,
}: {
  list: PastSession[] | undefined;
  now: number;
  onOpen: (id: string) => void;
}) {
  const [query, setQuery] = useState('');
  if (list === undefined) return null;
  const shown = list.filter((s) => matches(s, query));
  return (
    <div className="space-y-6">
      <div className="flex items-baseline justify-between gap-4">
        <h1 className="text-heading font-medium">History</h1>
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search name, project or model"
          aria-label="Search history"
          className="w-64 rounded-md border border-line bg-bg px-2 py-1 text-body placeholder:text-fg3"
        />
      </div>
      {list.length === 0 ? (
        <p className="text-small text-fg2">No sessions yet. Lemnos lists every session it reads, from today on.</p>
      ) : shown.length === 0 ? (
        <p className="text-small text-fg2">No sessions match “{query.trim()}”.</p>
      ) : (
        <table className="w-full text-left text-body">
          <thead className="text-small text-fg2">
            <tr className="border-b border-line">
              <th className="py-2 pr-4 font-normal">Session</th>
              <th className="py-2 pr-4 font-normal">Project</th>
              <th className="py-2 pr-4 font-normal">Model</th>
              <th className="py-2 pr-4 font-normal">Started</th>
              <th className="py-2 pr-4 font-normal">Last active</th>
              <th className="py-2 pr-4 text-right font-normal">Cost</th>
              <th className="py-2 font-normal">Outcome</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((s) => (
              <tr key={s.id} className="border-b border-line hover:bg-s1">
                <td className="max-w-[18rem] py-2 pr-4">
                  <button
                    type="button"
                    onClick={() => onOpen(s.id)}
                    className="-my-2 w-full truncate py-2 text-left font-medium"
                  >
                    {s.title ?? 'Untitled session'}
                  </button>
                </td>
                <td className="py-2 pr-4 text-fg2">{s.projectName ?? '—'}</td>
                <td className="py-2 pr-4 text-fg2">{s.modelFamily ?? '—'}</td>
                <td className="whitespace-nowrap py-2 pr-4 text-fg2">{when(s.startedAt, now)}</td>
                <td className="whitespace-nowrap py-2 pr-4 text-fg2">{when(s.lastActivityAt, now)}</td>
                <td className="py-2 pr-4 text-right font-mono text-mono tabular-nums">
                  {s.costUsd === null ? '—' : usd(s.costUsd)}
                </td>
                <td className="py-2">{outcome[s.status]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="text-small text-fg2">
        Kept in Lemnos's own index, so sessions stay listed after Claude Code deletes old logs.
      </p>
    </div>
  );
}
