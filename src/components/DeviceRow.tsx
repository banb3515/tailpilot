import type { KeyboardEvent, MouseEvent } from 'react';
import { useI18n } from '../i18n';
import type { MessageKey, Translate } from '../i18n';
import type { Device, ViewerState } from '../lib/types';
import { isFailedMark, rowAction } from '../lib/viewerRows';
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
  /** 이 줄에 보일 Viewer 상태(`rowViewer`). 없으면 `null`. */
  viewer: ViewerState | null;
  /** 방금 추가한 장치라서 잠깐 눈에 띄게 한다. */
  isHighlighted?: boolean;
  /** 창이 하나뿐인 모바일인가. `failed` 만 남은 줄의 버튼과 메뉴가 달라진다. */
  isMobile: boolean;
  /** 「연결」을 누른 뒤 호스트의 페이지를 기다리는 중인가. 모바일에서만 참이 된다. */
  isPending: boolean;
  actions: DeviceActions;
};

type MenuContext = Pick<Props, 'device' | 'viewer' | 'isMobile' | 'isPending' | 'actions'>;

export const DEVICE_ROW_SELECTOR = '[data-device-id]';
const DEVICE_ICON_SIZE = 22;

const OS_KEYS: Record<NonNullable<Device['os']>, MessageKey> = {
  macos: 'device.os.macos',
  windows: 'device.os.windows',
  linux: 'device.os.linux',
};

function buildMenu(t: Translate, { device, viewer, isMobile, isPending, actions }: MenuContext): MenuItem[] {
  const items: MenuItem[] = [];
  // 모니터 목록은 호스트가 답해야 받을 수 있어서, 닿는 장치에만 낸다.
  if (device.status === 'online') {
    items.push({ id: 'display', label: t('menu.selectDisplay'), onSelect: () => actions.onSelectDisplay(device) });
  }
  items.push(
    { id: 'rename', label: t('menu.rename'), onSelect: () => actions.onRename(device) },
    { id: 'copy', label: t('menu.copyAddress'), onSelect: () => actions.onCopyAddress(device) },
  );
  // 기다리는 동안의 「연결 중」은 목록 화면이 스스로 보이는 것이다. 셸이 알려 준 Viewer 가 없으니 끊을 것도 없다.
  if (viewer && !isPending) {
    // 모바일의 `failed` 는 끊을 연결이 아니라 지울 표시다.
    const label = isFailedMark(viewer, isMobile) ? t('menu.clearFailure') : t('menu.disconnect');
    items.push({ id: 'disconnect', label, onSelect: () => actions.onDisconnect(device) });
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
  const { device, viewer, actions, isMobile, isPending, isHighlighted = false } = props;
  const { t } = useI18n();
  const showsWindow = rowAction(viewer, { isMobile, isPending }) === 'showWindow';
  const isReachable = device.status === 'online' || device.status === 'needsPairing';
  const actionLabel = showsWindow ? t('device.showWindow') : t('device.connect');
  const actionName = t(showsWindow ? 'device.showWindowOf' : 'device.connectTo', { name: device.name });
  const actionClass = isReachable && !showsWindow ? 'button button--tinted' : 'button';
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
        {/*
          기다리는 동안에는 눌러도 다시 보내지 않는다. 막는 곳은 `useOpenViewer` 하나다(Enter, 두 번 누르기, 대화상자도 거기를 지난다).
          진행 중이라는 것은 상태 줄의 「연결 중」과 한 번의 알림(aria-live)이 전한다. aria-busy 는 두지 않는다.
          줄에 두면 화면 읽기 프로그램이 그 줄을 가릴 수 있고, 버튼에 두면 글자가 「연결」 그대로인데도 흐려지지 않는다(base.css).
        */}
        <button
          type="button"
          className={actionClass}
          aria-label={actionName}
          aria-disabled={isPending || undefined}
          onClick={() => actions.onConnect(device)}
        >
          {actionLabel}
        </button>
        <MenuButton label={t('device.menuOf', { name: device.name })} items={buildMenu(t, props)} />
      </div>
    </li>
  );
}
