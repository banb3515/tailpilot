import type { TailscaleBusy } from '../hooks/useTailscale';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { TailscaleAction, TailscaleCommand } from '../lib/tailscaleView';
import { ExternalLink } from './ExternalLink';
import { Spinner } from './icons';

type Props = {
  /** 지금 상태에서 낼 버튼과 링크(`tailscaleActions`). 첫 버튼을 강조한다. */
  actions: TailscaleAction[];
  busy: TailscaleBusy | null;
  onCommand: (command: TailscaleCommand) => void;
  onOpenExternal: (url: string) => void;
};

/** 진행 중일 때 버튼 이름을 바꿔 보여 줄 일. 나머지는 도는 아이콘만 붙인다. */
const BUSY_LABELS: Partial<Record<TailscaleCommand, MessageKey>> = {
  connect: 'tailscale.action.connecting',
};

/**
 * Tailscale 상태마다의 행동. 첫 화면의 상태 줄과 설정 안내가 같이 쓴다.
 * 여기 있는 것은 전부 사용자가 눌렀을 때만 실행된다.
 */
export function TailscaleActions({ actions, busy, onCommand, onOpenExternal }: Props) {
  const { t } = useI18n();
  const firstCommand = actions.find((action) => action.type === 'command');

  return (
    <>
      {actions.map((action) => {
        if (action.type === 'link') {
          return <ExternalLink key={action.url} url={action.url} label={t(action.labelKey)} onOpen={onOpenExternal} />;
        }
        const isRunning = busy === action.command;
        const busyLabel = BUSY_LABELS[action.command];
        return (
          <button
            key={action.command}
            type="button"
            className={action === firstCommand ? 'button button--primary' : 'button'}
            aria-disabled={busy !== null}
            aria-busy={isRunning}
            onClick={busy === null ? () => onCommand(action.command) : undefined}
          >
            {isRunning && <Spinner />}
            <span>{t(isRunning && busyLabel ? busyLabel : action.labelKey)}</span>
          </button>
        );
      })}
    </>
  );
}
