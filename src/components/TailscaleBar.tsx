import { useId, useRef, useState } from 'react';
import { useKeepFocusInRegion } from '../hooks/useKeepFocusInRegion';
import type { TailscaleControls } from '../hooks/useTailscale';
import { useI18n } from '../i18n';
import { readableShellText } from '../lib/shellText';
import { canShowAccountMenu, summarizeTailscale, tailscaleActions } from '../lib/tailscaleView';
import type { TailscaleSummary } from '../lib/tailscaleView';
import type { AppInfo, TailscaleAccount } from '../lib/types';
import { AccountMenu } from './AccountMenu';
import { Prose, Steps } from './Prose';
import { TailscaleActions } from './TailscaleActions';
import { TailscaleGlyphIcon } from './TailscaleGlyphIcon';

type Props = {
  tailscale: TailscaleControls;
  /** Android 에서는 계정 메뉴 대신 Tailscale 앱에서 바꾸는 방법을 글로 안내한다. 아직 모르면 `null`. */
  platform: AppInfo['platform'] | null;
  /** 상태에 tailnet 이름이 없을 때 대신 보여 줄 이름(탐색이 알려준 MagicDNS 접미사). */
  fallbackTailnet: string | null;
  /** 다른 계정을 골랐을 때. 열린 Viewer 가 있으면 먼저 확인을 받는 일은 부르는 쪽이 한다. */
  onSwitchAccount: (account: TailscaleAccount) => void;
  onOpenExternal: (url: string) => void;
};

const STATUS_ICON_SIZE = 18;

const SWITCHING: TailscaleSummary = {
  tone: 'muted',
  glyph: 'spinner',
  titleKey: 'tailscale.account.switching',
  bodyKey: null,
};

/**
 * 이 기기의 Tailscale 상태 한 줄과, 그 상태에서 할 수 있는 일. (docs/ARCHITECTURE.md 10절)
 * 아무것도 자동으로 하지 않는다. 연결, 계정 전환, 앱 열기는 모두 버튼을 눌렀을 때만 한다.
 */
export function TailscaleBar({ tailscale, platform, fallbackTailnet, onSwitchAccount, onOpenExternal }: Props) {
  const { locale, t } = useI18n();
  const [isDetailOpen, setIsDetailOpen] = useState(false);
  const [isGuideOpen, setIsGuideOpen] = useState(false);
  const detailId = useId();
  const guideId = useId();
  // 「연결」처럼 누른 결과로 사라지는 버튼이 포커스를 갖고 있었다면, 포커스를 이 줄에 남긴다.
  const sectionRef = useRef<HTMLElement>(null);
  useKeepFocusInRegion(sectionRef);

  const { status, busy } = tailscale;
  const context = { isLoading: tailscale.isLoading, isStartingLong: tailscale.isStartingLong };
  const isSwitching = busy === 'switch';
  const summary = isSwitching ? SWITCHING : summarizeTailscale(status, context);
  const actions = isSwitching ? [] : tailscaleActions(status, context);
  const tailnetName = status?.phase === 'running' && !isSwitching ? (status.tailnet ?? fallbackTailnet) : null;
  // 설명은 대개 Tailscale 이 준 영어 문구지만, 읽지 못한 까닭은 셸이 한국어로 쓴다. 읽을 수 있는 것만 「자세히」로 낸다.
  const detail = readableShellText(locale, status?.detail);
  // Tailscale 앱이 없으면 계정을 바꾸는 방법도 쓸모가 없다. 설치 안내만 남긴다.
  const hasAccountGuide = platform === 'android' && status !== null && status.installed;

  return (
    <section ref={sectionRef} className={`ts-bar ts-bar--${summary.tone}`} aria-label={t('tailscale.region')} tabIndex={-1}>
      <span className="ts-bar__icon">
        <TailscaleGlyphIcon glyph={summary.glyph} size={STATUS_ICON_SIZE} />
      </span>
      <div className="ts-bar__text">
        <p className="ts-bar__title">
          <span>{t(summary.titleKey)}</span>
          {tailnetName && (
            <span className="ts-bar__tailnet" title={tailnetName}>
              {tailnetName}
            </span>
          )}
        </p>
        {summary.bodyKey && <Prose className="ts-bar__body" text={t(summary.bodyKey)} />}
        {isDetailOpen && detail && (
          <p id={detailId} className="ts-bar__detail">
            {detail}
          </p>
        )}
        {isGuideOpen && hasAccountGuide && (
          <div id={guideId} className="ts-bar__guide">
            <Prose className="ts-bar__body" text={t('tailscale.account.guide')} />
            <Steps className="ts-bar__body" text={t('tailscale.account.guide.steps')} />
          </div>
        )}
      </div>
      <div className="ts-bar__actions">
        <TailscaleActions actions={actions} busy={busy} onCommand={tailscale.runCommand} onOpenExternal={onOpenExternal} />
        {canShowAccountMenu(status) && platform !== 'android' && (
          <AccountMenu status={status} isDisabled={busy !== null} onChoose={onSwitchAccount} />
        )}
        {hasAccountGuide && (
          <button
            type="button"
            className="button button--quiet"
            aria-expanded={isGuideOpen}
            aria-controls={isGuideOpen ? guideId : undefined}
            onClick={() => setIsGuideOpen((open) => !open)}
          >
            {t('tailscale.account.guide.toggle')}
          </button>
        )}
        {detail && (
          <button
            type="button"
            className="button button--quiet"
            aria-expanded={isDetailOpen}
            aria-controls={isDetailOpen ? detailId : undefined}
            onClick={() => setIsDetailOpen((open) => !open)}
          >
            {t('tailscale.detail.toggle')}
          </button>
        )}
      </div>
    </section>
  );
}
