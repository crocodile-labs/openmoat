// Empty and error states (Console-States): each says what happened, what still works,
// and the one next step.

import { Component } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
import { errorKind } from '../data/ConsoleData';
import { cx } from '../lib/cx';
import { errors } from '../messages';
import { Button } from './Button';

export type StateIcon = 'clock' | 'shield' | 'machine' | 'alert';

const ICON_PATH: Record<StateIcon, string> = {
  clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2',
  shield: 'M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6zM9 12l2 2 4-4',
  machine: 'M3 4h18v12H3zM8 20h8M12 16v4',
  alert: 'M12 4l9 16H3zM12 10v4M12 17v.5',
};

export function StateGlyph({ icon, tone }: { readonly icon: StateIcon; readonly tone: 'ok' | 'warn' | 'bad' | 'info' }) {
  return (
    <span className={cx('state-icon', tone)} aria-hidden="true">
      <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        <path d={ICON_PATH[icon]} />
      </svg>
    </span>
  );
}

export interface EmptyStateProps {
  readonly icon: StateIcon;
  readonly tone: 'ok' | 'warn' | 'bad' | 'info';
  readonly title: string;
  readonly body: ReactNode;
  readonly action?: ReactNode;
  /** `dashed`: the dashed frame of an empty list inside a card. */
  readonly dashed?: boolean;
}

/** An `.empty` block: icon, title, one sentence and the next step. */
export function EmptyState({ icon, tone, title, body, action, dashed = false }: EmptyStateProps) {
  return (
    <div className={cx('empty', dashed && 'dashed')}>
      <StateGlyph icon={icon} tone={tone} />
      <h2 className="empty-title">{title}</h2>
      <p>{body}</p>
      {action}
    </div>
  );
}

/** A failed request: what happened, that machines still enforce, and "Try again". */
export function ErrorState({ error, onRetry }: { readonly error: unknown; readonly onRetry?: () => void }) {
  const text = errors[errorKind(error)];
  return (
    <div className="card state-card" role="alert">
      <p className="lbl">{errors.label}</p>
      <StateGlyph icon="alert" tone="warn" />
      <h2 className="empty-title">{text.title}</h2>
      <p className="sub">{text.body}</p>
      {onRetry && (
        <Button variant="secondary" onClick={onRetry}>
          {errors.reload}
        </Button>
      )}
    </div>
  );
}

interface BoundaryState {
  readonly failed: boolean;
}

/** Keeps a screen's crash inside the screen: the shell and the other screens keep working. */
export class ErrorBoundary extends Component<{ readonly children: ReactNode; readonly onError?: (error: unknown, info: ErrorInfo) => void }, BoundaryState> {
  override state: BoundaryState = { failed: false };

  static getDerivedStateFromError(): BoundaryState {
    return { failed: true };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    this.props.onError?.(error, info);
  }

  override render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="card state-card" role="alert">
        <StateGlyph icon="alert" tone="bad" />
        <h2 className="empty-title">{errors.crashed.title}</h2>
        <p className="sub">{errors.crashed.body}</p>
        <Button variant="secondary" onClick={() => this.setState({ failed: false })}>
          {errors.reload}
        </Button>
      </div>
    );
  }
}

/** Skeleton cards shaped like a screen's sections while its data loads. */
export function SkeletonBlock({ lines = 3, className }: { readonly lines?: number; readonly className?: string }) {
  return (
    <div className={cx('card', 'skel-block', className)} aria-hidden="true">
      {Array.from({ length: lines }, (_, i) => (
        <span key={i} className="skel" />
      ))}
    </div>
  );
}
