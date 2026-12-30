import { Button, EmptyState } from '../components/ui';
import { rescan } from '../lib/ipc';
import { logPaths, supportedAgents } from '../lib/agents';
import { detectPlatform } from '../lib/platform';
import type { ListState } from '../lib/listState';
import type { Snapshot } from '../lib/types';

export function ListPlaceholder({ state }: { state: Exclude<ListState, 'list'> }) {
  const paths = logPaths(detectPlatform()).join(', ');
  if (state === 'loading') {
    return <p className="py-12 text-center text-small text-fg2">Reading agent logs…</p>;
  }
  if (state === 'no-logs') {
    return (
      <EmptyState
        title="No agent logs found"
        body={`Lemnos looks for ${supportedAgents()} logs in ${paths}. Run an agent once, then rescan.`}
        action={
          <Button variant="tertiary" onClick={() => rescan()}>
            Rescan
          </Button>
        }
      />
    );
  }
  return <EmptyState title="No sessions this week" body="Start a coding agent in any project and it appears here." />;
}

/** Problems reading the logs that do not stop the list: unreadable folders, unknown lines. */
export function LogWarnings({ snap }: { snap: Snapshot }) {
  const { unreadable, skippedLines } = snap.debug;
  if (unreadable.length === 0 && skippedLines === 0) return null;
  return (
    <div className="space-y-1 border-b border-line pb-3 text-small text-fg2">
      {unreadable.length > 0 && (
        <p>
          Cannot read {unreadable.length === 1 ? 'one folder' : `${unreadable.length} folders`} (permission denied):{' '}
          <span className="font-mono text-mono-sm">{unreadable.slice(0, 3).join(', ')}</span>
        </p>
      )}
      {skippedLines > 0 && (
        <p>
          {skippedLines} log {skippedLines === 1 ? 'line was' : 'lines were'} in a format Lemnos does not recognise and
          were skipped.
        </p>
      )}
    </div>
  );
}
