import { useEffect, useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useI18n } from '../i18n';
import { renameHost } from '../lib/api';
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
  /** `rename_host` 가 성공했을 때. `alias` 가 `null` 이면 별칭을 지운 것이다. */
  onRenamed: (device: Device, alias: string | null) => void;
};

const ALIAS_MAX_LENGTH = 60;

export function RenameDialog({ device, onClose, onRenamed }: Props) {
  const { t } = useI18n();
  const [value, setValue] = useState(device.alias ?? device.name);
  const [error, setError] = useState<CommandError | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const inputId = useId();
  const hintId = useId();
  const errorId = useId();

  useEffect(() => {
    inputRef.current?.select();
  }, []);

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isBusy) return;
    const alias = value.trim() || null;
    if (alias === device.alias || (device.alias === null && alias === device.name)) {
      // 바뀐 것이 없으면 셸을 부르지 않는다.
      onClose();
      return;
    }

    setIsBusy(true);
    setError(null);
    try {
      await renameHost(device.id, alias);
      onRenamed(device, alias);
    } catch (caught: unknown) {
      setError(toCommandError(caught));
      setIsBusy(false);
    }
  };

  return (
    <Dialog
      title={t('rename.title')}
      subtitle={device.hostLabel}
      onClose={onClose}
      isBusy={isBusy}
      initialFocusRef={inputRef}
    >
      <form className="dialog__form" onSubmit={handleSubmit} noValidate>
        <div className="dialog__body">
          <div className="field">
            <label className="field__label" htmlFor={inputId}>
              {t('rename.label')}
            </label>
            <input
              ref={inputRef}
              id={inputId}
              className="field__input"
              type="text"
              autoComplete="off"
              maxLength={ALIAS_MAX_LENGTH}
              value={value}
              readOnly={isBusy}
              aria-invalid={error !== null}
              aria-describedby={error ? `${hintId} ${errorId}` : hintId}
              onChange={(event) => setValue(event.target.value)}
            />
            <Prose id={hintId} className="field__hint" text={t('rename.hint')} />
            {error && <FieldError id={errorId} message={errorMessage(t, error)} />}
          </div>
        </div>
        <div className="dialog__footer">
          <button type="button" className="button" disabled={isBusy} onClick={onClose}>
            {t('common.cancel')}
          </button>
          <button type="submit" className="button button--primary" aria-disabled={isBusy} aria-busy={isBusy}>
            {isBusy && <Spinner />}
            <span>{t('rename.save')}</span>
          </button>
        </div>
      </form>
    </Dialog>
  );
}
