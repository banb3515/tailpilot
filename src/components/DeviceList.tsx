import { useId } from 'react';
import type { ReactNode } from 'react';
import type { ViewerMap } from '../hooks/useViewers';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import type { DeviceGroup } from '../lib/deviceList';
import type { DeviceStatus } from '../lib/types';
import { DeviceRow } from './DeviceRow';
import type { DeviceActions } from './DeviceRow';
import { DotIcon, LockIcon, RingIcon, Spinner } from './icons';

type Props = {
  groups: DeviceGroup[];
  viewers: ViewerMap;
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

function DeviceGroupSection({ group, viewers, highlightedId, actions }: GroupProps) {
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
            viewer={viewers.get(device.id) ?? null}
            isHighlighted={device.id === highlightedId}
            actions={actions}
          />
        ))}
      </ul>
    </section>
  );
}

/** 상태별 묶음: 연결 가능, 인증 필요, 확인 중, 오프라인. */
export function DeviceList({ groups, viewers, highlightedId, actions }: Props) {
  return (
    <div className="device-groups">
      {groups.map((group) => (
        <DeviceGroupSection
          key={group.status}
          group={group}
          viewers={viewers}
          highlightedId={highlightedId}
          actions={actions}
        />
      ))}
    </div>
  );
}
