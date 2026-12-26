import { useId } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { ViewerWindowMode } from '../lib/types';
import { Prose } from './Prose';

/** 보여 줄 순서. 어느 쪽이 골라져 있는지는 셸이 알려 준 값이 정한다(고른 적이 없으면 최대화). */
const CHOICES: ReadonlyArray<{ mode: ViewerWindowMode; labelKey: MessageKey }> = [
  { mode: 'fullscreen', labelKey: 'setup.viewerWindow.fullscreen' },
  { mode: 'maximized', labelKey: 'setup.viewerWindow.maximized' },
  { mode: 'window', labelKey: 'setup.viewerWindow.window' },
];

type Props = {
  /** 저장돼 있는 값. */
  mode: ViewerWindowMode;
  /** 저장하는 중이면 마지막으로 고른 값. 저장이 끝나기 전에도 고른 쪽을 보여 준다. */
  pending: ViewerWindowMode | null;
  onChange: (mode: ViewerWindowMode) => void;
};

/**
 * 원격 화면 창을 여는 방식(데스크톱). 고르면 바로 저장하고, 다음에 여는 창부터 쓰인다. (docs/ARCHITECTURE.md 12절)
 * 권한 항목이 아니라 앱의 설정이라 상태 표시가 없다. 라디오는 브라우저의 것을 그대로 쓴다.
 * 화살표 키로 옮기고 글자를 눌러 고르는 동작을 따로 만들지 않아도 된다.
 */
export function ViewerWindowSetting({ mode, pending, onChange }: Props) {
  const { t } = useI18n();
  const titleId = useId();
  const hintId = useId();
  const groupName = useId();
  const shown = pending ?? mode;

  return (
    <div className="setup-item setup-option">
      <h3 id={titleId} className="setup-item__title">
        {t('setup.viewerWindow.title')}
      </h3>
      <div className="setup-option__choices" role="radiogroup" aria-labelledby={titleId} aria-describedby={hintId}>
        {CHOICES.map((choice) => (
          <label key={choice.mode} className="setup-option__choice">
            <input
              type="radio"
              name={groupName}
              value={choice.mode}
              checked={shown === choice.mode}
              onChange={() => onChange(choice.mode)}
            />
            <span>{t(choice.labelKey)}</span>
          </label>
        ))}
      </div>
      <Prose id={hintId} className="setup-item__line" text={t('setup.viewerWindow.hint')} />
    </div>
  );
}
