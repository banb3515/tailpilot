import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { SetupState } from '../lib/types';
import { AlertIcon, CheckCircleIcon, CrossCircleIcon, HelpCircleIcon, RingIcon } from './icons';

type Props = {
  state: SetupState;
};

const BADGE_ICON_SIZE = 13;

const STATE_KEYS: Record<SetupState, MessageKey> = {
  ok: 'setup.state.ok',
  needed: 'setup.state.needed',
  optional: 'setup.state.optional',
  denied: 'setup.state.denied',
  unknown: 'setup.state.unknown',
};

const STATE_ICONS: Record<SetupState, ReactNode> = {
  ok: <CheckCircleIcon size={BADGE_ICON_SIZE} />,
  needed: <AlertIcon size={BADGE_ICON_SIZE} />,
  optional: <RingIcon size={BADGE_ICON_SIZE} />,
  denied: <CrossCircleIcon size={BADGE_ICON_SIZE} />,
  unknown: <HelpCircleIcon size={BADGE_ICON_SIZE} />,
};

/** 설정 항목의 상태. 색만으로 알리지 않도록 아이콘 모양과 글자를 같이 쓴다. */
export function StateBadge({ state }: Props) {
  const { t } = useI18n();
  // 셸이 이 빌드가 모르는 상태 값을 보내면 「확인할 수 없음」으로 그린다. 모르는 것을 「준비됨」이라 하지 않는다.
  const known: SetupState = state in STATE_KEYS ? state : 'unknown';

  return (
    <span className={`state-badge state-badge--${known}`}>
      {STATE_ICONS[known]}
      <span>{t(STATE_KEYS[known])}</span>
    </span>
  );
}
