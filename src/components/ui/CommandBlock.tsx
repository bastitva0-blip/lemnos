import { useState } from 'react';
import { Button } from './Button';

export function CommandBlock({ command }: { command: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () =>
    navigator.clipboard.writeText(command).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 1200);
    });
  return (
    <div className="flex items-center gap-2 rounded-md bg-s2 py-1 pl-3 pr-1">
      <code className="min-w-0 flex-1 overflow-x-auto whitespace-pre py-1 font-mono text-mono">{command}</code>
      <Button variant="tertiary" size="popover" onClick={copy} aria-label="Copy command">
        {copied ? 'Copied' : 'Copy'}
      </Button>
    </div>
  );
}
