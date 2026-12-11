// Empty and error states: each says what happened, what still works,
// and the one next step.

import { Component } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
import { errorKind } from '../data/ConsoleData';
import { cx } from '../lib/cx';
import { errors } from '../messages';
import { Button } from './Button';
import { IconTile } from './Parts';

// The empty state is one component, in Parts.tsx; it is exported from here too.
export { EmptyState } from './Parts';
export type { EmptyStateProps } from './Parts';

/** A failed request: what happened, that machines still enforce, and "Try again". */
export function ErrorState({ error, onRetry }: { readonly error: unknown; readonly onRetry?: () => void }) {
  const text = errors[errorKind(error)];
  return (
    <div className="card state-card" role="alert">
      <p className="lbl">{errors.label}</p>
      <IconTile icon="alert" tone="review" large />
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
        <IconTile icon="alert" tone="deny" large />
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
