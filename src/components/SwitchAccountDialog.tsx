import { useRef } from 'react';
import { useI18n } from '../i18n';
import type { TailscaleAccount } from '../lib/types';
import { Dialog } from './Dialog';
import { Prose } from './Prose';

type Props = {
  account: TailscaleAccount;
  onClose: () => void;
  /** 확인했을 때. 계정을 바꾸는 일과 진행 표시는 부르는 쪽(상태 줄)이 한다. */
  onConfirm: () => void;
};

/**
 * 계정을 바꾸면 tailnet 이 달라져 열려 있는 Viewer 가 끊긴다. 열린 Viewer 가 있을 때 먼저 묻는다.
 * (docs/ARCHITECTURE.md 10절) 포커스는 「취소」에서 시작한다.
 */
export function SwitchAccountDialog({ account, onClose, onConfirm }: Props) {
  const { t } = useI18n();
  const cancelRef = useRef<HTMLButtonElement>(null);

  return (
    <Dialog
      title={t('switchAccount.title')}
      subtitle={account.detail ?? undefined}
      onClose={onClose}
      initialFocusRef={cancelRef}
    >
      <div className="dialog__body">
        <Prose className="dialog__text" text={t('switchAccount.body')} />
        <Prose className="dialog__footnote" text={t('switchAccount.target', { label: account.label })} />
      </div>
      <div className="dialog__footer">
        <button ref={cancelRef} type="button" className="button" onClick={onClose}>
          {t('common.cancel')}
        </button>
        <button type="button" className="button button--primary" onClick={onConfirm}>
          {t('switchAccount.confirm')}
        </button>
      </div>
    </Dialog>
  );
}
