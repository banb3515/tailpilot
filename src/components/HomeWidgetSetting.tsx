import { useEffect, useId } from 'react';
import type { HomeWidgetControls } from '../hooks/useHomeWidget';
import { useI18n } from '../i18n';
import { Prose } from './Prose';
import { Spinner } from './icons';

type Props = {
  widget: HomeWidgetControls;
};

/**
 * 홈 화면 위젯(Android). 위젯은 Tailscale 연결 상태와 지금 연결할 수 있는 장치를 홈 화면에 보여 주고, 누르면 바로 연결한다.
 * (docs/ARCHITECTURE.md 12절) 버튼은 홈 화면에 위젯을 놓아 달라고 요청할 뿐이고, 놓을지는 홈 화면의 확인 창에서 정한다.
 * 앱의 요청을 받지 않는 홈 화면에서는 버튼을 누를 수 없게 두고 손으로 놓는 방법을 적는다.
 * 권한 항목이 아니라 앱의 기능이라 상태 표시가 없다.
 */
export function HomeWidgetSetting({ widget }: Props) {
  const { t } = useI18n();
  const noteId = useId();
  const { canPin, isAdding, load, add } = widget;
  const isUnsupported = canPin === false;
  // 아직 모를 때도 누를 수 없게 둔다. 지원하지 않는 홈 화면에 요청하면 아무 일도 일어나지 않는다.
  const isOutOfReach = canPin !== true || isAdding;

  // 이 칸이 보일 때 한 번 읽는다. 홈 화면 앱은 사용자가 바꿀 수 있어서 앱을 켤 때 읽어 두지 않는다.
  useEffect(() => {
    load();
  }, [load]);

  return (
    <div className="setup-item setup-option">
      <h3 className="setup-item__title">{t('setup.homeWidget.title')}</h3>
      <Prose className="setup-item__line" text={t('setup.homeWidget.hint')} />
      <div className="setup-item__actions">
        <button
          type="button"
          className="button"
          aria-disabled={isOutOfReach}
          aria-busy={isAdding}
          aria-describedby={isUnsupported ? noteId : undefined}
          onClick={isOutOfReach ? undefined : add}
        >
          {isAdding && <Spinner />}
          <span>{t('setup.homeWidget.add')}</span>
        </button>
      </div>
      {isUnsupported && <Prose id={noteId} className="setup-item__line" text={t('setup.homeWidget.unsupported')} />}
    </div>
  );
}
