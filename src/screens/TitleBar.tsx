import type React from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from '@tauri-apps/api/core';
import type { Platform } from '../lib/platform';

const win = () => (isTauri() ? getCurrentWindow() : null);

function WinButton({
  label,
  onClick,
  close,
  children,
}: {
  label: string;
  onClick: () => void;
  close?: boolean;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className={`flex h-8 w-[46px] items-center justify-center text-fg transition-colors duration-100 ease-out ${close ? 'hover:bg-fg hover:text-bg' : 'hover:bg-s3'}`}
    >
      <svg
        width="10"
        height="10"
        viewBox="0 0 10 10"
        aria-hidden="true"
        fill="none"
        stroke="currentColor"
        strokeWidth="1"
      >
        {children}
      </svg>
    </button>
  );
}

/** macOS: transparent drag strip over the traffic lights. Windows: 32px bar with min/max/close on the right. */
export function TitleBar({ platform }: { platform: Platform }) {
  if (platform === 'macos') {
    return <div data-tauri-drag-region className="absolute inset-x-0 top-0 h-[52px]" />;
  }
  return (
    <div data-tauri-drag-region className="flex h-8 shrink-0 items-center justify-end border-b border-line bg-s1">
      <WinButton label="Minimize" onClick={() => win()?.minimize()}>
        <line x1="0" y1="5" x2="10" y2="5" />
      </WinButton>
      <WinButton label="Maximize" onClick={() => win()?.toggleMaximize()}>
        <rect x="0.5" y="0.5" width="9" height="9" />
      </WinButton>
      <WinButton label="Close" close onClick={() => win()?.close()}>
        <path d="M0 0 L10 10 M10 0 L0 10" />
      </WinButton>
    </div>
  );
}
