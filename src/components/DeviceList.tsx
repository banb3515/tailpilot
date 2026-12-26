import { useId } from 'react';
import type { ReactNode } from 'react';
import type { ViewerMap } from '../hooks/useViewers';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { DeviceGroup } from '../lib/deviceList';
import type { DeviceStatus } from '../lib/types';
import { rowViewer } from '../lib/viewerRows';
import { DeviceRow } from './DeviceRow';
import type { DeviceActions } from './DeviceRow';
import { DotIcon, LockIcon, RingIcon, Spinner } from './icons';

type Props = {
  groups: DeviceGroup[];
  /** 셸이 알려 준 Viewer 상태. */
  viewers: ViewerMap;
  /**
   * 목록 화면이 스스로 「연결 중」을 지어 보이는 장치의 id(`ownPendingId`). 없으면 `null`. 모바일에서만 값이 있다.
   * 「연결」을 누른 장치라도, 셸이 그 장치를 확인하는 중(`opening`)이라고 알려 온 뒤로는 `null` 이다.
   * 그때부터 그 줄은 `viewers` 에 실린 셸의 상태를 그대로 보인다.
   */
  pendingId: string | null;
  /** 창이 하나뿐인 모바일인가. */
  isMobile: boolean;
  /** 방금 추가해서 잠깐 강조할 장치의 id. */
  highlightedId: string | null;
  actions: DeviceActions;
};

const GROUP_KEYS: Record<DeviceStatus, MessageKey> = {
  online: 'group.online',
  needsPairing: 'group.needsPairing',
  probing: 'group.probing',
  offline: 'group.offline',
};

const GROUP_ICONS: Record<DeviceStatus, ReactNode> = {
  online: <DotIcon />,
  needsPairing: <LockIcon />,
  probing: <Spinner />,
  offline: <RingIcon />,
};

type GroupProps = Omit<Props, 'groups'> & {
  group: DeviceGroup;
};

function DeviceGroupSection({ group, viewers, pendingId, isMobile, highlightedId, actions }: GroupProps) {
  const { t } = useI18n();
  const headingId = useId();

  return (
    <section className={`device-group device-group--${group.status}`} aria-labelledby={headingId}>
      <h2 id={headingId} className="device-group__heading">
        <span className="device-group__icon">{GROUP_ICONS[group.status]}</span>
        <span>{t(GROUP_KEYS[group.status])}</span>
        <span className="device-group__count">{t('group.count', { count: group.devices.length })}</span>
      </h2>
      <ul className="device-list">
        {group.devices.map((device) => (
          <DeviceRow
            key={device.id}
            device={device}
            viewer={rowViewer(viewers, pendingId, device.id)}
            isHighlighted={device.id === highlightedId}
            isMobile={isMobile}
            isPending={device.id === pendingId}
            actions={actions}
          />
        ))}
      </ul>
    </section>
  );
}

/** 상태별 묶음: 연결 가능, 인증 필요, 확인 중, 오프라인. */
export function DeviceList({ groups, viewers, pendingId, isMobile, highlightedId, actions }: Props) {
  return (
    <div className="device-groups">
      {groups.map((group) => (
        <DeviceGroupSection
          key={group.status}
          group={group}
          viewers={viewers}
          pendingId={pendingId}
          isMobile={isMobile}
          highlightedId={highlightedId}
          actions={actions}
        />
      ))}
    </div>
  );
}
