import type { Source } from './types';

/** Who decided, in words. */
export function sourceLabel(s: Source): string {
  switch (s.kind) {
    case 'user_click':
      return 'you, by click';
    case 'user_keyboard':
      return 'you, by keyboard';
    case 'pattern':
      return `pattern "${s.patternId.replace(/^[^:]*:/, '')}"`;
    case 'timeout_fallthrough':
      return 'no answer in time';
    case 'app_closed':
      return 'Lemnos was closed';
    case 'budget_cap':
      return 'spend cap reached';
  }
}
