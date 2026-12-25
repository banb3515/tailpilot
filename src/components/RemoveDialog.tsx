import { useRef, useState } from 'react';
import { useI18n } from '../i18n';
import { removeHost } from '../lib/api';
import { toCommandError } from '../lib/errors';
import { errorMessage } from '../lib/errorText';
import type { CommandError, Device } from '../lib/types';
import { Dialog } from './Dialog';
import { FieldError } from './FieldError';
import { Prose } from './Prose';
import { Spinner } from './icons';

type Props = {
  device: Device;
  onClose: () => void;
  /** `remove_host` 가 성공했을 때. */
  onRemoved: (device: Device) => void;
};

/** 저장된 장치를 지우기 전에 한 번 묻는다. 포커스는 「취소」에서 시작한다. */
export function RemoveDialog({ device, onClose, onRemoved }: Props) {
  const { t } = useI18n();
  const [error, setError] = useState<CommandError | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const cancelRef = useRef<HTMLButtonElement>(null);

  const handleConfirm = async () => {
    if (isBusy) return;
    setIsBusy(true);
    setError(null);
    try {
      await removeHost(device.id);
      onRemoved(device);
    } catch (caught: unknown) {
      setError(toCommandError(caught));
      setIsBusy(false);
    }
  };

  return (
    <Dialog
      title={t('remove.title')}
      subtitle={device.hostLabel}
      onClose={onClose}
      isBusy={isBusy}
      initialFocusRef={cancelRef}
    >
      <div className="dialog__body">
        <Prose className="dialog__text" text={t('remove.body', { name: device.name })} />
        {error && <FieldError message={errorMessage(t, error)} />}
      </div>
      <div className="dialog__footer">
        <button ref={cancelRef} type="button" className="button" disabled={isBusy} onClick={onClose}>
          {t('common.cancel')}
        </button>
        <button
          type="button"
          className="button button--danger"
          aria-disabled={isBusy}
          aria-busy={isBusy}
          onClick={handleConfirm}
        >
          {isBusy && <Spinner />}
          <span>{t('remove.confirm')}</span>
        </button>
      </div>
    </Dialog>
  );
}
