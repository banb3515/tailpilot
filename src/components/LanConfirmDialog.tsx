import { useRef } from 'react';
import { useI18n } from '../i18n';
import { shortName } from '../lib/format';
import type { Device } from '../lib/types';
import { Dialog } from './Dialog';
import { Prose } from './Prose';

type Props = {
  device: Device;
  onClose: () => void;
  /** 확인했을 때. 이어서 Viewer 를 여는 일은 부르는 쪽이 한다. */
  onConfirm: () => void;
};

/**
 * 같은 네트워크 검색으로만 발견된, 저장된 적 없는 장치에 처음 연결하기 전에 주소를 보여 주고 확인을 받는다.
 * (docs/ARCHITECTURE.md 13절) 포커스는 「취소」에서 시작한다.
 */
export function LanConfirmDialog({ device, onClose, onConfirm }: Props) {
  const { t } = useI18n();
  const cancelRef = useRef<HTMLButtonElement>(null);
  // 이 이름은 그 장치가 스스로 정한 것이다. 길게 지어 아래의 주소를 화면 밖으로 밀어내지 못하게 줄여서 보여 준다.
  const name = shortName(device.name);

  return (
    <Dialog title={t('lanConfirm.title')} onClose={onClose} initialFocusRef={cancelRef}>
      <div className="dialog__body">
        <Prose className="dialog__text" text={t('lanConfirm.body', { name })} />
        <dl className="fact-list">
          <dt>{t('lanConfirm.name')}</dt>
          <dd>{name}</dd>
          <dt>{t('lanConfirm.address')}</dt>
          <dd className="fact-list__mono">{device.origin}</dd>
        </dl>
        <Prose className="dialog__footnote" text={t('lanConfirm.note')} />
      </div>
      <div className="dialog__footer">
        <button ref={cancelRef} type="button" className="button" onClick={onClose}>
          {t('common.cancel')}
        </button>
        <button type="button" className="button button--primary" onClick={onConfirm}>
          {t('lanConfirm.confirm')}
        </button>
      </div>
    </Dialog>
  );
}
