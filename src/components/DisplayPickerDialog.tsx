import { useCallback, useEffect, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import type { Translate } from '../i18n';
import { hostDetails } from '../lib/api';
import { toCommandError } from '../lib/errors';
import { errorDetail, errorMessage } from '../lib/errorText';
import { formatResolution } from '../lib/format';
import type { CommandError, Device, DisplayInfo, HostDetails } from '../lib/types';
import { Dialog } from './Dialog';
import { FieldError } from './FieldError';
import { DisplayIcon, Spinner } from './icons';

type Props = {
  device: Device;
  onClose: () => void;
  /** 모니터를 골랐을 때. `displayId` 가 없으면 호스트의 기본 모니터로 연결한다. */
  onChoose: (device: Device, displayId?: string) => void;
};

type LoadState =
  | { status: 'loading' }
  | { status: 'loaded'; details: HostDetails }
  | { status: 'failed'; error: CommandError };

type DisplayButtonProps = {
  display: DisplayInfo;
  onChoose: () => void;
};

function DisplayButton({ display, onChoose }: DisplayButtonProps) {
  const { t } = useI18n();
  const specs = [
    formatResolution(display.width, display.height),
    display.refreshRate === null ? null : t('displays.refreshRate', { hz: Math.round(display.refreshRate) }),
  ].filter((part): part is string => part !== null);

  return (
    <li>
      <button type="button" className="display-option" onClick={onChoose}>
        <DisplayIcon size={22} />
        <span className="display-option__text">
          <span className="display-option__name">{display.name}</span>
          <span className="display-option__specs">{specs.join(' · ')}</span>
        </span>
        <span className="display-option__badges">
          {display.primary && <span className="badge">{t('displays.primary')}</span>}
          {display.isVirtual && <span className="badge">{t('displays.virtual')}</span>}
        </span>
      </button>
    </li>
  );
}

function hostSummary(t: Translate, details: HostDetails): string {
  const parts = [
    details.version ? t('displays.hostVersion', { version: details.version }) : null,
    t('displays.connections', { count: details.connections }),
  ].filter((part): part is string => part !== null);
  return parts.join(' · ');
}

/** `host_details` 로 모니터 목록을 받아 고르게 한다. 고르면 그 모니터로 Viewer 를 연다. */
export function DisplayPickerDialog({ device, onClose, onChoose }: Props) {
  const i18n = useI18n();
  const { t } = i18n;
  const [state, setState] = useState<LoadState>({ status: 'loading' });
  const [attempt, setAttempt] = useState(0);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    let active = true;
    hostDetails(device.id)
      .then((details) => {
        if (active) setState({ status: 'loaded', details });
      })
      .catch((error: unknown) => {
        if (active) setState({ status: 'failed', error: toCommandError(error) });
      });
    return () => {
      active = false;
    };
  }, [device.id, attempt]);

  const retry = useCallback(() => {
    setState({ status: 'loading' });
    setAttempt((count) => count + 1);
  }, []);

  // 목록이 뜨면 첫 모니터로 포커스를 옮겨 바로 고를 수 있게 한다.
  useEffect(() => {
    if (state.status === 'loaded') listRef.current?.querySelector('button')?.focus();
  }, [state.status]);

  const hasNoDisplays = state.status === 'loaded' && state.details.displays.length === 0;

  return (
    <Dialog title={t('displays.title')} subtitle={device.name} onClose={onClose}>
      {/* 본문 전체를 aria-live 로 두지 않는다. 목록이 뜨면 포커스가 첫 모니터로 가고 오류는 alert 가 알리므로, 같은 내용을 두 번 읽게 된다. */}
      <div className="dialog__body">
        {state.status === 'loading' && (
          <p className="dialog__status" role="status">
            <Spinner />
            <span>{t('displays.loading')}</span>
          </p>
        )}
        {state.status === 'failed' && (
          <FieldError message={errorMessage(t, state.error)} detail={errorDetail(i18n, state.error)} />
        )}
        {hasNoDisplays && (
          <p className="dialog__text" role="status">
            {t('displays.empty')}
          </p>
        )}
        {state.status === 'loaded' && !hasNoDisplays && (
          <ul ref={listRef} className="display-options">
            {state.details.displays.map((display) => (
              <DisplayButton key={display.id} display={display} onChoose={() => onChoose(device, display.id)} />
            ))}
          </ul>
        )}
        {state.status === 'loaded' && <p className="dialog__footnote">{hostSummary(t, state.details)}</p>}
      </div>
      <div className="dialog__footer">
        <button type="button" className="button" onClick={onClose}>
          {t('common.cancel')}
        </button>
        {state.status === 'failed' && (
          <button type="button" className="button" onClick={retry}>
            {t('common.retry')}
          </button>
        )}
        {(state.status === 'failed' || hasNoDisplays) && (
          <button type="button" className="button button--primary" onClick={() => onChoose(device)}>
            {t('displays.connectDefault')}
          </button>
        )}
      </div>
    </Dialog>
  );
}
