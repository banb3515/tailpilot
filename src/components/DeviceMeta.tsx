import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import type { Translate } from '../i18n';
import { formatRelativeTime, networkPathInfo, streamSummary } from '../lib/format';
import type { NetworkPathKind } from '../lib/format';
import type { Device, ViewerState } from '../lib/types';
import { AlertIcon, DirectIcon, DotIcon, LanIcon, LockIcon, PulseIcon, RelayIcon, RingIcon, Spinner } from './icons';

type Props = {
  device: Device;
  /** 이 앱이 이 장치에 열어 둔 Viewer. 없으면 `null`. */
  viewer: ViewerState | null;
};

const PATH_ICONS: Record<NetworkPathKind, ReactNode> = {
  direct: <DirectIcon />,
  relay: <RelayIcon />,
  lan: <LanIcon />,
  unknown: <PulseIcon />,
};

function pathLabel(t: Translate, kind: NetworkPathKind): string | null {
  if (kind === 'direct') return t('path.direct');
  if (kind === 'relay') return t('path.relay');
  if (kind === 'lan') return t('path.lan');
  return null;
}

/** 닿는 장치: "직접 연결 · 39ms" 처럼 경로와 지연 시간을 잇는다. */
function ReachablePresence({ device }: { device: Device }) {
  const { t } = useI18n();
  const path = networkPathInfo(device);
  const parts = [
    pathLabel(t, path.kind),
    device.latencyMs === null ? null : t('path.latency', { ms: Math.round(device.latencyMs) }),
  ].filter((part): part is string => part !== null);
  if (parts.length === 0) return null;

  const title = path.region ? t('path.relayRegion', { region: path.region }) : undefined;
  return (
    <span className="meta-item" title={title}>
      {PATH_ICONS[path.kind]}
      <span className="meta-item__text">{parts.join(' · ')}</span>
    </span>
  );
}

function OfflinePresence({ device }: { device: Device }) {
  const { t, locale } = useI18n();
  const when = device.lastSeen ? formatRelativeTime(device.lastSeen, locale, Date.now()) : null;
  const text = when ? `${t('device.offline')} · ${t('device.lastSeen', { when })}` : t('device.offline');
  return (
    <span className="meta-item">
      <RingIcon />
      <span className="meta-item__text">{text}</span>
    </span>
  );
}

function Presence({ device }: { device: Device }) {
  const { t } = useI18n();
  if (device.status === 'probing') {
    return (
      <span className="meta-item">
        <Spinner />
        <span className="meta-item__text">{t('device.checking')}</span>
      </span>
    );
  }
  if (device.status === 'offline') return <OfflinePresence device={device} />;
  return <ReachablePresence device={device} />;
}

function ViewerSession({ viewer }: { viewer: ViewerState }) {
  const { t } = useI18n();
  switch (viewer.phase) {
    case 'connected': {
      const summary = streamSummary(viewer);
      return (
        <span className="meta-item meta-item--connected">
          <DotIcon />
          <span className="meta-item__text">
            <strong>{t('viewer.connected')}</strong>
            {summary && <span className="meta-item__detail"> · {summary}</span>}
          </span>
        </span>
      );
    }
    case 'opening':
    case 'connecting':
      return (
        <span className="meta-item">
          <Spinner />
          <span className="meta-item__text">{t('viewer.connecting')}</span>
        </span>
      );
    case 'auth':
      return (
        <span className="meta-item meta-item--attention">
          <LockIcon />
          <span className="meta-item__text">{t('viewer.auth')}</span>
        </span>
      );
    case 'failed':
      return (
        <span className="meta-item meta-item--danger">
          <AlertIcon />
          <span className="meta-item__text">{t('viewer.failed')}</span>
        </span>
      );
    case 'closed':
      return null;
  }
}

function Session({ device, viewer }: Props) {
  const { t } = useI18n();
  if (viewer) return <ViewerSession viewer={viewer} />;
  if (device.status === 'needsPairing') {
    return (
      <span className="meta-item meta-item--attention" title={t('device.needsCodeHint')}>
        <LockIcon />
        <span className="meta-item__text">{t('device.needsCode')}</span>
      </span>
    );
  }
  if (device.viewing) {
    return (
      <span className="meta-item">
        <DotIcon />
        <span className="meta-item__text">{t('viewer.elsewhere')}</span>
      </span>
    );
  }
  return null;
}

/**
 * 줄의 상태 두 가지: 장치에 닿는 길과 이 앱의 연결 상태.
 * 넓은 화면에서는 오른쪽에 위아래로, 좁은 화면에서는 이름 아래에 한 줄씩 놓인다(배치는 CSS 가 한다).
 */
export function DeviceMeta({ device, viewer }: Props) {
  return (
    <div className="device__meta">
      <div className="device__presence">
        <Presence device={device} />
      </div>
      <div className="device__session">
        <Session device={device} viewer={viewer} />
      </div>
    </div>
  );
}
