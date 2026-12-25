import { useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useI18n } from '../i18n';
import { addHost } from '../lib/api';
import { toCommandError } from '../lib/errors';
import { errorDetail, errorMessage } from '../lib/errorText';
import { proseLines } from '../lib/prose';
import type { CommandError, Device } from '../lib/types';
import { Dialog } from './Dialog';
import { FieldError } from './FieldError';
import { Spinner } from './icons';

type Props = {
  onClose: () => void;
  /** `add_host` 가 성공했을 때. 대화상자를 닫고 새 장치를 보여 주는 일은 부모가 한다. */
  onAdded: (device: Device) => void;
};

type FieldError = { kind: 'empty' } | { kind: 'command'; error: CommandError };

const ALIAS_MAX_LENGTH = 60;

/** 장치 이름·주소·공유 URL 중 하나를 받아 `add_host` 로 넘긴다. 해석은 전부 셸이 한다. */
export function AddDeviceDialog({ onClose, onAdded }: Props) {
  const i18n = useI18n();
  const { t } = i18n;
  const [input, setInput] = useState('');
  const [alias, setAlias] = useState('');
  const [fieldError, setFieldError] = useState<FieldError | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const inputId = useId();
  const aliasId = useId();
  const hintId = useId();
  const examplesLabelId = useId();
  const errorId = useId();

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isBusy) return;
    const trimmed = input.trim();
    if (!trimmed) {
      setFieldError({ kind: 'empty' });
      inputRef.current?.focus();
      return;
    }

    setIsBusy(true);
    setFieldError(null);
    try {
      onAdded(await addHost(trimmed, alias.trim() || undefined));
    } catch (error: unknown) {
      setFieldError({ kind: 'command', error: toCommandError(error) });
      setIsBusy(false);
      inputRef.current?.focus();
    }
  };

  const errorText =
    fieldError?.kind === 'empty'
      ? t('add.emptyInput')
      : fieldError
        ? errorMessage(t, fieldError.error)
        : null;
  const detailText = fieldError?.kind === 'command' ? errorDetail(i18n, fieldError.error) : null;

  return (
    <Dialog title={t('add.title')} onClose={onClose} isBusy={isBusy} initialFocusRef={inputRef}>
      <form className="dialog__form" onSubmit={handleSubmit} noValidate>
        <div className="dialog__body">
          <div className="field">
            <label className="field__label" htmlFor={inputId}>
              {t('add.inputLabel')}
            </label>
            <input
              ref={inputRef}
              id={inputId}
              className="field__input field__input--mono"
              type="text"
              inputMode="url"
              enterKeyHint="go"
              autoComplete="off"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              placeholder={t('add.inputPlaceholder')}
              value={input}
              readOnly={isBusy}
              aria-invalid={errorText !== null}
              aria-describedby={errorText ? `${hintId} ${errorId}` : hintId}
              onChange={(event) => setInput(event.target.value)}
            />
            {/* 예는 한 줄에 하나씩 둔다. 한 줄로 이으면 좁은 화면에서 주소 한가운데서 줄이 바뀐다. */}
            <div id={hintId} className="field__hint examples">
              <span id={examplesLabelId} className="examples__label">
                {t('add.examplesLabel')}
              </span>
              <ul className="examples__list" aria-labelledby={examplesLabelId}>
                {proseLines(t('add.examples')).map((example) => (
                  <li key={example}>{example}</li>
                ))}
              </ul>
            </div>
            {errorText && <FieldError id={errorId} message={errorText} detail={detailText} />}
          </div>
          <div className="field">
            <label className="field__label" htmlFor={aliasId}>
              {t('add.aliasLabel')}
            </label>
            <input
              id={aliasId}
              className="field__input"
              type="text"
              autoComplete="off"
              maxLength={ALIAS_MAX_LENGTH}
              placeholder={t('add.aliasPlaceholder')}
              value={alias}
              readOnly={isBusy}
              onChange={(event) => setAlias(event.target.value)}
            />
          </div>
        </div>
        <div className="dialog__footer">
          <button type="button" className="button" disabled={isBusy} onClick={onClose}>
            {t('common.cancel')}
          </button>
          <button type="submit" className="button button--primary" aria-disabled={isBusy} aria-busy={isBusy}>
            {isBusy && <Spinner />}
            <span>{isBusy ? t('add.submitting') : t('add.submit')}</span>
          </button>
        </div>
      </form>
    </Dialog>
  );
}
