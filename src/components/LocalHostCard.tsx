import { useId, useRef } from 'react';
import type { ReactNode } from 'react';
import { useKeepFocusInRegion } from '../hooks/useKeepFocusInRegion';
import type { LocalHostControls } from '../hooks/useLocalHost';
import { useI18n } from '../i18n';
import { isHttpsUrl } from '../lib/links';
import {
  localHostCardPhase,
  localHostIssueText,
  localHostStatusKey,
  showsUncheckedHint,
  startFailureDetail,
} from '../lib/localHostView';
import type { LocalHostCardPhase } from '../lib/localHostView';
import type { AppInfo, LocalHostStatus, TailscalePhase } from '../lib/types';
import { ExternalLink } from './ExternalLink';
import { ProseText } from './Prose';
import { AlertIcon, CheckCircleIcon, InfoIcon, PauseCircleIcon, Spinner } from './icons';

type Props = {
  localHost: LocalHostControls;
  /** 「이 Mac」, 「이 PC」처럼 부르는 데 쓴다. 아직 모르면 `null`. */
  platform: AppInfo['platform'] | null;
  /** 위쪽 상태 줄이 보여 주는 Tailscale 단계. 준비 상태를 읽지 못한 까닭을 댈 수 있는지 가리는 데 쓴다. 모르면 `null`. */
  tailscalePhase: TailscalePhase | null;
  onOpenExternal: (url: string) => void;
};

const PHASE_ICONS: Record<LocalHostCardPhase, ReactNode> = {
  notInstalled: <InfoIcon />,
  stopped: <PauseCircleIcon />,
  starting: <Spinner />,
  running: <CheckCircleIcon />,
  runningWithIssues: <AlertIcon />,
  // 준비됐다는 표시(초록 체크)도, 문제가 있다는 표시(경고)도 아니다. 떠 있다는 것만 안다.
  runningUnchecked: <InfoIcon />,
  needsAttention: <AlertIcon />,
};

/** 호스트는 떠 있는데 확인할 것이 있는 단계. 문제를 줄로 적고 「TailRemote 열기」를 낸다. */
function hasIssuesToShow(phase: LocalHostCardPhase): boolean {
  return phase === 'needsAttention' || phase === 'runningWithIssues';
}

/** 호스트가 떠 있는 단계. 버전을 같이 보여 준다. */
function isUp(phase: LocalHostCardPhase): boolean {
  return phase === 'running' || phase === 'runningWithIssues' || phase === 'runningUnchecked';
}

type ActionProps = Props & {
  phase: LocalHostCardPhase;
  status: LocalHostStatus;
};

function LocalHostAction({ phase, status, localHost, onOpenExternal }: ActionProps) {
  const { t } = useI18n();

  if (phase === 'notInstalled' && isHttpsUrl(status.downloadUrl)) {
    // 내려받기와 설치는 하지 않는다. 안내 주소만 기본 브라우저로 연다.
    return <ExternalLink url={status.downloadUrl} label={t('localHost.download')} onOpen={onOpenExternal} />;
  }
  if (phase === 'stopped') {
    return (
      <button type="button" className="button button--tinted" aria-label={t('localHost.startLabel')} onClick={localHost.start}>
        {t('localHost.start')}
      </button>
    );
  }
  if (hasIssuesToShow(phase)) {
    return (
      <button
        type="button"
        className="button"
        aria-disabled={localHost.isOpening}
        onClick={localHost.isOpening ? undefined : localHost.open}
      >
        {t('localHost.open')}
      </button>
    );
  }
  return null;
}

/**
 * 이 기기에 설치된 TailRemote 호스트(이 기기를 제어당하게 하는 쪽)의 상태 한 줄. (docs/ARCHITECTURE.md 11절)
 * 꺼져 있으면 켤 수 있다. 끄기는 없고, 이 기기의 공유 주소와 접속 코드는 보여 주지 않는다.
 */
export function LocalHostCard(props: Props) {
  const { localHost, platform, tailscalePhase } = props;
  const i18n = useI18n();
  const { t } = i18n;
  const headingId = useId();
  // 「시작」은 누르면 사라지고 「TailRemote 열기」는 문제가 풀리면 사라진다. 그때 포커스를 이 줄에 남긴다.
  const sectionRef = useRef<HTMLElement>(null);
  useKeepFocusInRegion(sectionRef);
  const { status } = localHost;
  const phase = localHostCardPhase(status, localHost.isStarting);
  if (!status || !phase) return null;

  const showsAdminHint = status.needsAdminApproval && (phase === 'stopped' || phase === 'starting');
  const failure = phase === 'stopped' || phase === 'notInstalled' ? localHost.startFailure : null;
  const failureDetail = failure ? startFailureDetail(i18n, failure.detail) : null;
  const issues = hasIssuesToShow(phase) ? status.issues : [];
  const version = isUp(phase) ? status.version : null;

  return (
    <section ref={sectionRef} className={`local-host local-host--${phase}`} aria-labelledby={headingId} tabIndex={-1}>
      <h2 id={headingId} className="local-host__label">
        {t('localHost.title')}
      </h2>
      <div className="local-host__body">
        <p className="local-host__status">
          <span className="local-host__icon">{PHASE_ICONS[phase]}</span>
          {/* 글자는 한 덩어리로 묶는다. 좁은 화면에서 줄이 바뀌어도 아이콘 옆에서 바뀐다. */}
          <span>
            {t(localHostStatusKey(phase, platform))}{' '}
            {version && <span className="local-host__version">{t('localHost.version', { version })}</span>}
          </span>
        </p>
        {showsAdminHint && <p className="local-host__hint">{t('localHost.adminHint')}</p>}
        {showsUncheckedHint(phase, tailscalePhase) && <p className="local-host__hint">{t('localHost.uncheckedHint')}</p>}
        {issues.length > 0 && (
          <ul className="local-host__issues">
            {issues.map((issue, index) => (
              // 같은 종류의 문제가 둘 올 수 있어 순서를 키에 섞는다. 목록은 통째로 바뀌므로 순서가 곧 정체다.
              <li key={`${issue.kind}-${index}`}>
                <ProseText text={localHostIssueText(i18n, issue)} />
              </li>
            ))}
          </ul>
        )}
        {failure && (
          <p className="local-host__error" role="alert">
            <AlertIcon size={14} />
            <span>
              {t('localHost.startFailed')}
              {failureDetail && <span className="local-host__error-detail">{failureDetail}</span>}
            </span>
          </p>
        )}
      </div>
      <div className="local-host__actions">
        <LocalHostAction {...props} phase={phase} status={status} />
      </div>
    </section>
  );
}
