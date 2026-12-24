import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { ProviderState, TailnetInfo } from '../lib/types';
import { AlertIcon, CheckCircleIcon, CrossCircleIcon, InfoIcon, PauseCircleIcon, Spinner } from './icons';

type Props = {
  /** 아직 결과를 받지 못했으면 `null`. */
  tailnet: TailnetInfo | null;
  /** 탐색이 돌고 있는가. 결과가 없을 때 「확인 중」과 「알 수 없음」을 가른다. */
  isRefreshing: boolean;
};

type Tone = 'ok' | 'muted' | 'warning' | 'danger';

interface ChipContent {
  labelKey: MessageKey;
  tone: Tone;
  icon: ReactNode;
}

const CONTENT: Record<ProviderState['state'], ChipContent> = {
  ok: { labelKey: 'tailscale.connected', tone: 'ok', icon: <CheckCircleIcon /> },
  notRunning: { labelKey: 'tailscale.notRunning', tone: 'warning', icon: <PauseCircleIcon /> },
  notInstalled: { labelKey: 'tailscale.notInstalled', tone: 'warning', icon: <CrossCircleIcon /> },
  unsupported: { labelKey: 'tailscale.unsupported', tone: 'muted', icon: <InfoIcon /> },
  error: { labelKey: 'tailscale.error', tone: 'danger', icon: <AlertIcon /> },
};

const CHECKING: ChipContent = { labelKey: 'tailscale.checking', tone: 'muted', icon: <Spinner /> };
/** 탐색이 실패해서 상태를 한 번도 받지 못했거나, 받은 상태 값을 모를 때. */
const UNKNOWN: ChipContent = { labelKey: 'tailscale.unknown', tone: 'muted', icon: <InfoIcon /> };

function pickContent(tailnet: TailnetInfo | null, isRefreshing: boolean): ChipContent {
  // 셸이 이 빌드가 모르는 상태 값을 보내도 「상태 모름」으로 그린다.
  if (tailnet) return CONTENT[tailnet.provider.state] ?? UNKNOWN;
  return isRefreshing ? CHECKING : UNKNOWN;
}

/** Tailscale 상태. 색만으로 구분하지 않도록 아이콘 모양과 글자를 같이 쓴다. */
export function TailscaleChip({ tailnet, isRefreshing }: Props) {
  const { t } = useI18n();
  const content = pickContent(tailnet, isRefreshing);
  const suffix = tailnet?.provider.state === 'ok' ? tailnet.suffix : null;

  return (
    <p className={`chip chip--${content.tone} tailscale-chip`}>
      {content.icon}
      <span className="chip__label">{t(content.labelKey)}</span>
      {suffix && (
        <span className="chip__detail" title={suffix}>
          {suffix}
        </span>
      )}
    </p>
  );
}
