import { describe, expect, it } from 'vitest';
import { en } from '../i18n/en';
import { ko } from '../i18n/ko';
import {
  hasCtrlCmdSwap,
  hasInputSourceKey,
  hasPictureInPicture,
  hasViewerWindows,
  inputSourceKeyCopy,
  lanNoteKey,
  lanRequestLabel,
  permissionNoteKey,
  setupFlavor,
  setupItemCopy,
} from './setupContent';
import type { SetupItemCopy } from './setupContent';
import type { SetupItemId } from './types';

const ITEM_IDS: SetupItemId[] = ['tailscale', 'lanDiscovery', 'downloads', 'paste'];

function copyOf(id: SetupItemId, flavor: Parameters<typeof setupItemCopy>[1]): SetupItemCopy {
  const copy = setupItemCopy(id, flavor);
  if (!copy) throw new Error(`no copy for ${id} on ${flavor}`);
  return copy;
}

describe('setupFlavor', () => {
  it('keeps the three platforms with their own wording apart and groups the rest', () => {
    expect(setupFlavor('macos')).toBe('macos');
    expect(setupFlavor('windows')).toBe('windows');
    expect(setupFlavor('android')).toBe('android');
    expect(setupFlavor('linux')).toBe('other');
    expect(setupFlavor('ios')).toBe('other');
  });
});

describe('hasPictureInPicture', () => {
  it('is true only on Android, where the remote screen can stay in a small window', () => {
    expect(hasPictureInPicture('android')).toBe(true);

    expect(hasPictureInPicture('macos')).toBe(false);
    expect(hasPictureInPicture('windows')).toBe(false);
    expect(hasPictureInPicture('linux')).toBe(false);
    expect(hasPictureInPicture('ios')).toBe(false);
  });
});

describe('hasViewerWindows', () => {
  it('is true only where each device opens in a window of its own', () => {
    expect(hasViewerWindows('macos')).toBe(true);
    expect(hasViewerWindows('windows')).toBe(true);
    expect(hasViewerWindows('linux')).toBe(true);
    // 모바일은 WebView 하나가 목록과 원격 화면을 오간다. 창을 여는 방식을 고를 것이 없다.
    expect(hasViewerWindows('android')).toBe(false);
    expect(hasViewerWindows('ios')).toBe(false);
  });
});

describe('hasCtrlCmdSwap', () => {
  it('is true on the desktops, where the host page swaps the two keys', () => {
    expect(hasCtrlCmdSwap('macos')).toBe(true);
    expect(hasCtrlCmdSwap('windows')).toBe(true);
    expect(hasCtrlCmdSwap('linux')).toBe(true);
    // 원본은 Android 와 iPhone·iPad 에서 두 키를 바꾸지 않는다. 고를 것이 없다.
    expect(hasCtrlCmdSwap('android')).toBe(false);
    expect(hasCtrlCmdSwap('ios')).toBe(false);
  });
});

describe('hasInputSourceKey', () => {
  it('is true on Windows, which sends the key, and on a Mac, which switches while it is controlled', () => {
    expect(hasInputSourceKey('windows')).toBe(true);
    expect(hasInputSourceKey('macos')).toBe(true);

    expect(hasInputSourceKey('linux')).toBe(false);
    expect(hasInputSourceKey('android')).toBe(false);
    expect(hasInputSourceKey('ios')).toBe(false);
  });
});

describe('inputSourceKeyCopy', () => {
  it('has words of its own on a Mac, where the setting is about being controlled', () => {
    expect(inputSourceKeyCopy('macos')).toEqual({
      titleKey: 'setup.inputSourceKey.title.macos',
      hintKey: 'setup.inputSourceKey.hint.macos',
    });
    expect(inputSourceKeyCopy('windows')).toEqual({
      titleKey: 'setup.inputSourceKey.title',
      hintKey: 'setup.inputSourceKey.hint',
    });
  });
});

describe('setupItemCopy', () => {
  it.each([
    ['macos', ['tailscale', 'lanDiscovery', 'downloads', 'paste']],
    ['windows', ['tailscale', 'lanDiscovery']],
    ['android', ['tailscale']],
    ['other', ['tailscale', 'lanDiscovery']],
  ] as const)('describes the items of %s', (flavor, expected) => {
    expect(ITEM_IDS.filter((id) => setupItemCopy(id, flavor) !== null)).toEqual(expected);
  });

  it('opens the settings page that belongs to each item', () => {
    expect(copyOf('lanDiscovery', 'macos').settings?.target).toBe('localNetwork');
    expect(copyOf('downloads', 'macos').settings?.target).toBe('filesAndFolders');
    expect(copyOf('paste', 'macos').settings?.target).toBe('paste');
    expect(copyOf('lanDiscovery', 'windows').settings?.target).toBe('firewallApps');
    expect(copyOf('tailscale', 'android').settings?.target).toBe('vpn');
    expect(copyOf('tailscale', 'macos').settings).toBeNull();
    expect(copyOf('lanDiscovery', 'other').settings).toBeNull();
  });

  it('writes out a manual path wherever a settings page is opened by a guessed link', () => {
    for (const flavor of ['macos', 'windows'] as const) {
      for (const id of ITEM_IDS) {
        const copy = setupItemCopy(id, flavor);
        if (copy?.settings) expect(copy.pathKey, `${flavor}/${id}`).not.toBeNull();
      }
    }
  });

  it('uses the system labels that were verified, in both languages', () => {
    expect(ko[copyOf('lanDiscovery', 'macos').pathKey as keyof typeof ko]).toBe(
      '시스템 설정 > 개인정보 보호 및 보안 > 로컬 네트워크',
    );
    expect(en[copyOf('lanDiscovery', 'macos').pathKey as keyof typeof en]).toBe(
      'System Settings > Privacy & Security > Local Network',
    );
    expect(ko[copyOf('downloads', 'macos').pathKey as keyof typeof ko]).toBe(
      '시스템 설정 > 개인정보 보호 및 보안 > 파일 및 폴더 > TailPilot > 다운로드',
    );
    expect(ko[copyOf('paste', 'macos').pathKey as keyof typeof ko]).toBe(
      '시스템 설정 > 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기',
    );
    expect(ko[copyOf('lanDiscovery', 'windows').pathKey as keyof typeof ko]).toBe(
      'Windows 보안 > 방화벽 및 네트워크 보호 > 방화벽에서 앱 허용 > 설정 변경',
    );
    expect(en[copyOf('lanDiscovery', 'windows').pathKey as keyof typeof en]).toBe(
      'Windows Security > Firewall & network protection > Allow an app through firewall > Change settings',
    );
  });
});

describe('same-network search wording', () => {
  it('names the button after what pressing it does on each platform', () => {
    expect(ko[lanRequestLabel('macos')]).toBe('허용 요청');
    expect(ko[lanRequestLabel('windows')]).toBe('찾기 시작');
    expect(ko[lanRequestLabel('other')]).toBe('찾기 시작');
  });

  it('describes the current state without claiming more than is known', () => {
    const mac = copyOf('lanDiscovery', 'macos');

    expect(lanNoteKey('ask', 'optional', mac)).toBeNull();
    expect(lanNoteKey('off', 'optional', mac)).toBe('setup.lan.off');
    expect(lanNoteKey('on', 'ok', mac)).toBe('setup.lan.on');
    expect(lanNoteKey('on', 'denied', mac)).toBe('setup.lan.denied.macos');
    expect(lanNoteKey('on', 'unknown', mac)).toBe('setup.lan.onUnknown');
    // 켜 두었지만 상태가 분명하지 않으면 「켜져 있다」고 단정하지 않는다.
    expect(lanNoteKey('on', 'optional', mac)).toBe('setup.lan.onUnknown');
    expect(lanNoteKey('on', 'denied', copyOf('lanDiscovery', 'windows'))).toBe('setup.lan.denied.windows');
    expect(lanNoteKey('on', 'denied', copyOf('lanDiscovery', 'other'))).toBe('setup.lan.denied.other');
  });

  it('adds the "cannot tell" note only for an unknown permission', () => {
    expect(permissionNoteKey({ id: 'downloads', state: 'unknown' })).toBe('setup.unknownNote');
    expect(permissionNoteKey({ id: 'downloads', state: 'ok' })).toBeNull();
    expect(permissionNoteKey({ id: 'paste', state: 'denied' })).toBeNull();
  });
});
