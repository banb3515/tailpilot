import { useId } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import { Prose } from './Prose';

type Props = {
  titleKey: MessageKey;
  /** 무엇을 하는 설정인지. 스위치의 설명으로도 읽힌다. */
  hintKey: MessageKey;
  /** 저장돼 있는 값. */
  isEnabled: boolean;
  /** 저장하는 중이면 마지막으로 고른 값. 저장이 끝나기 전에도 고른 쪽을 보여 준다. */
  pending: boolean | null;
  onChange: (isEnabled: boolean) => void;
};

/**
 * 켜고 끄는 앱 설정 하나. 작은 창으로 계속 보기(Android), Ctrl 과 Cmd 맞바꾸기(데스크톱),
 * Caps Lock 으로 Mac 의 한/영 전환(Windows)이 이 모양이다. (docs/ARCHITECTURE.md 12절)
 * 바꾸면 바로 저장한다. 권한 항목이 아니라 앱의 설정이라 상태 표시가 없다.
 * 스위치는 브라우저의 체크박스를 그대로 쓴다. 스페이스로 바꾸고, 제목을 눌러도 바뀐다.
 */
export function SwitchSetting({ titleKey, hintKey, isEnabled, pending, onChange }: Props) {
  const { t } = useI18n();
  const inputId = useId();
  const hintId = useId();
  const isShownOn = pending ?? isEnabled;

  return (
    <div className="setup-item setup-option">
      <div className="setup-switch">
        <h3 className="setup-item__title">
          <label htmlFor={inputId}>{t(titleKey)}</label>
        </h3>
        <input
          id={inputId}
          className="setup-switch__input"
          type="checkbox"
          role="switch"
          checked={isShownOn}
          aria-describedby={hintId}
          onChange={(event) => onChange(event.target.checked)}
        />
      </div>
      <Prose id={hintId} className="setup-item__line" text={t(hintKey)} />
    </div>
  );
}
