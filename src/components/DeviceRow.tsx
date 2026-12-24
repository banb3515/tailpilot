import type { KeyboardEvent, MouseEvent } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey, Translate } from '../i18n';
import type { Device, ViewerState } from '../lib/types';
import { DeviceMeta } from './DeviceMeta';
import { MenuButton } from './MenuButton';
import type { MenuItem } from './MenuButton';
import { DeviceIcon } from './icons';

export interface DeviceActions {
  /** Viewer 를 열거나 이미 열린 창을 앞으로 가져온다. */
  onConnect: (device: Device) => void;
  onSelectDisplay: (device: Device) => void;
  onRename: (device: Device) => void;
  onCopyAddress: (device: Device) => void;
  onRemove: (device: Device) => void;
  onDisconnect: (device: Device) => void;
}

type Props = {
  device: Device;
  /** 이 앱이 이 장치에 열어 둔 Viewer. 없으면 `null`. */
  viewer: ViewerState | null;
  /** 방금 추가한 장치라서 잠깐 눈에 띄게 한다. */
  isHighlighted?: boolean;
  actions: DeviceActions;
};

export const DEVICE_ROW_SELECTOR = '[data-device-id]';
const DEVICE_ICON_SIZE = 22;

const OS_KEYS: Record<NonNullable<Device['os']>, MessageKey> = {
  macos: 'device.os.macos',
  windows: 'device.os.windows',
  linux: 'device.os.linux',
};

function buildMenu(t: Translate, { device, viewer, actions }: Pick<Props, 'device' | 'viewer' | 'actions'>): MenuItem[] {
  const items: MenuItem[] = [];
  // 모니터 목록은 호스트가 답해야 받을 수 있어서, 닿는 장치에만 낸다.
  if (device.status === 'online') {
    items.push({ id: 'display', label: t('menu.selectDisplay'), onSelect: () => actions.onSelectDisplay(device) });
  }
  items.push(
    { id: 'rename', label: t('menu.rename'), onSelect: () => actions.onRename(device) },
    { id: 'copy', label: t('menu.copyAddress'), onSelect: () => actions.onCopyAddress(device) },
  );
  if (viewer) {
    items.push({ id: 'disconnect', label: t('menu.disconnect'), onSelect: () => actions.onDisconnect(device) });
  }
  if (device.saved) {
    items.push({ id: 'remove', label: t('menu.remove'), isDanger: true, onSelect: () => actions.onRemove(device) });
  }
  return items;
}

/** 위·아래 방향키로 옆 줄로 옮겨 간다. 묶음이 달라도 화면에 보이는 순서를 따른다. */
function focusSiblingRow(current: HTMLElement, step: number): void {
  const rows = Array.from(document.querySelectorAll<HTMLElement>(DEVICE_ROW_SELECTOR));
  rows[rows.indexOf(current) + step]?.focus();
}

export function DeviceRow(props: Props) {
  const { device, viewer, actions, isHighlighted = false } = props;
  const { t } = useI18n();
  const hasViewer = viewer !== null;
  const isReachable = device.status === 'online' || device.status === 'needsPairing';
  const actionLabel = hasViewer ? t('device.showWindow') : t('device.connect');
  const actionName = t(hasViewer ? 'device.showWindowOf' : 'device.connectTo', { name: device.name });
  const actionClass = isReachable && !hasViewer ? 'button button--tinted' : 'button';
  const rowClass = `device device--${device.status}${isHighlighted ? ' device--highlighted' : ''}`;
  // 형식으로는 항상 있는 키지만, 셸이 이 빌드가 모르는 OS 값을 보내면 없다. 그때는 OS 표시를 뺀다.
  const osKey: MessageKey | undefined = device.os ? OS_KEYS[device.os] : undefined;

  const handleKeyDown = (event: KeyboardEvent<HTMLLIElement>) => {
    // 줄 안의 버튼이나 메뉴에서 올라온 키는 그쪽이 처리한다.
    if (event.target !== event.currentTarget) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      actions.onConnect(device);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      focusSiblingRow(event.currentTarget, event.key === 'ArrowDown' ? 1 : -1);
    }
  };

  const handleDoubleClick = (event: MouseEvent<HTMLLIElement>) => {
    if (event.target instanceof Element && event.target.closest('button, [role="menu"]')) return;
    actions.onConnect(device);
  };

  return (
    <li
      className={rowClass}
      data-device-id={device.id}
      tabIndex={0}
      aria-keyshortcuts="Enter"
      onKeyDown={handleKeyDown}
      onDoubleClick={handleDoubleClick}
    >
      <span className="device__icon">
        <DeviceIcon deviceType={device.deviceType} size={DEVICE_ICON_SIZE} />
      </span>
      <div className="device__identity">
        <h3 className="device__name" title={device.name}>
          {device.name}
        </h3>
        {osKey && <span className="device__os">{t(osKey)}</span>}
        <span className="device__host" title={device.origin}>
          {device.hostLabel}
        </span>
      </div>
      <DeviceMeta device={device} viewer={viewer} />
      <div className="device__actions">
        <button
          type="button"
          className={actionClass}
          aria-label={actionName}
          onClick={() => actions.onConnect(device)}
        >
          {actionLabel}
        </button>
        <MenuButton label={t('device.menuOf', { name: device.name })} items={buildMenu(t, props)} />
      </div>
    </li>
  );
}
