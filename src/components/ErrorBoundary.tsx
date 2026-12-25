import { Component } from 'react';
import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import { Prose } from './Prose';
import { AlertIcon } from './icons';

type BoundaryProps = {
  /** 오류가 났을 때 대신 그릴 화면. */
  fallback: (error: Error) => ReactNode;
  children: ReactNode;
};

type BoundaryState = {
  error: Error | null;
};

const CRASH_ICON_SIZE = 32;

/**
 * 그리는 중에 난 오류를 잡아 빈 창 대신 안내 화면을 보여 준다.
 * React 는 오류 경계를 함수 컴포넌트로 만들 방법을 주지 않아서, 이 컴포넌트만 클래스로 둔다.
 * 잡힌 오류는 React 가 콘솔에 남기므로 여기서 따로 기록하지 않는다.
 */
export class ErrorBoundary extends Component<BoundaryProps, BoundaryState> {
  state: BoundaryState = { error: null };

  static getDerivedStateFromError(thrown: unknown): BoundaryState {
    return { error: thrown instanceof Error ? thrown : new Error(String(thrown)) };
  }

  render(): ReactNode {
    const { error } = this.state;
    return error ? this.props.fallback(error) : this.props.children;
  }
}

type CrashScreenProps = {
  error: Error;
};

/** 화면을 그리지 못했을 때의 안내. 원인 문구를 보여 주고 다시 불러오게 한다. */
export function CrashScreen({ error }: CrashScreenProps) {
  const { t } = useI18n();

  return (
    <main className="crash">
      <section className="empty empty--danger" role="alert">
        <span className="empty__icon">
          <AlertIcon size={CRASH_ICON_SIZE} />
        </span>
        <h1 className="empty__title">{t('crash.title')}</h1>
        <Prose className="empty__body" text={t('crash.body')} />
        {error.message && <p className="empty__detail">{error.message}</p>}
        <div className="notice__actions">
          <button type="button" className="button button--primary" onClick={() => window.location.reload()}>
            {t('crash.reload')}
          </button>
        </div>
      </section>
    </main>
  );
}
