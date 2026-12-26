import type { TailscaleControls } from '../hooks/useTailscale';
import { useI18n } from '../i18n';
import { connectFailureActions, connectFailureText } from '../lib/connectFailure';
import type { ConnectFailure } from '../lib/connectFailure';
import type { Device } from '../lib/types';
import { Prose, ProseText } from './Prose';
import { TailscaleActions } from './TailscaleActions';
import { AlertIcon } from './icons';

type Props = {
  /** 알림으로 보일 실패 기록(`latestConnectFailure`). */
  failure: ConnectFailure;
  tailscale: TailscaleControls;
  /** 그 장치에 다시 연결한다. 줄의 「연결」과 같은 길을 지난다. */
  onRetry: (device: Device) => void;
  /** 그 장치의 실패 기록을 지운다(`close_viewer`). 알림은 셸이 `closed` 를 알려 오면 사라진다. */
  onClose: (deviceId: string) => void;
  onOpenExternal: (url: string) => void;
};

const NOTICE_ICON_SIZE = 18;

/**
 * 연결하지 못했을 때 목록 맨 위에 남는 알림. 무슨 일이 있었는지와 할 일을 말하고, 그 일을 하는 버튼을 낸다.
 * 잠깐 뜨는 알림(토스트)과 달리 닫거나 그 장치에 다시 연결할 때까지 남는다.
 *
 * 뜰 때 화면 읽기 프로그램에 알리는 것은 글뿐이다(`role="alert"`). 버튼까지 넣으면 버튼의 글자가 바뀔 때마다
 * (「연결」이 「연결 중…」으로) 알림 전체를 다시 읽는다. 버튼은 글 바로 뒤에 있어서 Tab 으로 닿는다.
 */
export function ConnectFailureNotice({ failure, tailscale, onRetry, onClose, onOpenExternal }: Props) {
  const { t } = useI18n();
  const { status, busy } = tailscale;

  const text = connectFailureText(t, failure);
  const context = { isLoading: tailscale.isLoading, isStartingLong: tailscale.isStartingLong };
  const actions = connectFailureActions(failure, { status, context });
  const { retryDevice } = actions;

  return (
    <section className="notice notice--danger" data-notice="connectFailed">
      <span className="notice__icon">
        <AlertIcon size={NOTICE_ICON_SIZE} />
      </span>
      <div className="notice__text" role="alert">
        <h2 className="notice__title">
          <ProseText text={text.title} />
        </h2>
        <Prose className="notice__body" text={text.body} />
      </div>
      <div className="notice__actions">
        <TailscaleActions actions={actions.tailscale} busy={busy} onCommand={tailscale.runCommand} onOpenExternal={onOpenExternal} />
        {retryDevice && (
          <button type="button" className="button" onClick={() => onRetry(retryDevice)}>
            {t('common.retry')}
          </button>
        )}
        <button type="button" className="button" onClick={() => onClose(failure.deviceId)}>
          {t('common.close')}
        </button>
      </div>
    </section>
  );
}
