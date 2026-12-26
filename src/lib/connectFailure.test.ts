import { describe, expect, it } from 'vitest';
import type { Locale } from '../i18n';
import { translatorFor } from '../i18n/translate';
import { makeDevice, makeFailedOpen, makeLanDevice, makeTailscaleStatus, makeViewer } from '../test/factories';
import {
  connectFailureActions,
  connectFailureKey,
  connectFailureKeys,
  connectFailureText,
  isTailscaleConnected,
  latestConnectFailure,
  tailscaleFailureIds,
} from './connectFailure';
import type { ConnectFailure } from './connectFailure';
import { DISPLAY_NAME_MAX_CHARS } from './format';
import type { TailscaleAction } from './tailscaleView';
import type { FailureReason, TailscaleStatus, ViewerState } from './types';

const desk = makeDevice({ name: 'Desk iMac' });
const lan = makeLanDevice();
const STUDIO_ID = 'https://studio.tail1234.ts.net:7443';

const IDLE = { isLoading: false, isStartingLong: false };
const STOPPED = makeTailscaleStatus({ phase: 'stopped', canConnect: true });
const VPN_OFF = makeTailscaleStatus({ phase: 'unknown', canConnect: true, vpnActive: false, vpnLooksLikeTailscale: false });
const VPN_ON = makeTailscaleStatus({ phase: 'unknown', vpnActive: true, vpnLooksLikeTailscale: true });

const REASONS: readonly FailureReason[] = ['tailscaleOff', 'nameNotFound', 'noAnswer', 'notTailRemote', 'pageFailed'];

function mapOf(...states: ViewerState[]): ReadonlyMap<string, ViewerState> {
  return new Map(states.map((state) => [state.id, state]));
}

function failureOf(reason: FailureReason, device = desk): ConnectFailure {
  return { deviceId: device.id, reason, name: device.name, device };
}

/** "connect:tailscale.action.connect" 처럼 한 줄로 줄여 비교하기 쉽게 한다. */
function brief(actions: TailscaleAction[]): string[] {
  return actions.map((action) => (action.type === 'command' ? `${action.command}:${action.labelKey}` : `link:${action.url}`));
}

function actionsFor(failure: ConnectFailure, status: TailscaleStatus | null) {
  return connectFailureActions(failure, { status, context: IDLE });
}

describe('latestConnectFailure', () => {
  it('finds nothing while no connect has failed', () => {
    const viewers = mapOf(makeViewer({ id: desk.id }), makeViewer({ id: lan.id, phase: 'opening' }));

    expect(latestConnectFailure(mapOf(), [desk], null)).toBeNull();
    expect(latestConnectFailure(viewers, [desk, lan], null)).toBeNull();
  });

  it('does not take a failed window, which has no reason, for a failed connect', () => {
    const viewers = mapOf(makeViewer({ id: desk.id, phase: 'failed' }), makeViewer({ id: lan.id, phase: 'failed', reason: null }));

    expect(latestConnectFailure(viewers, [desk, lan], null)).toBeNull();
  });

  it('gives the device, the reason and the name the record carries', () => {
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: desk.id, title: 'Renamed desk' }));

    expect(latestConnectFailure(viewers, [desk], null)).toEqual({
      deviceId: desk.id,
      reason: 'noAnswer',
      name: 'Renamed desk',
      device: desk,
    });
  });

  it.each([null, '', '   '])('uses the name in the list when the record has the title %j', (title) => {
    const viewers = mapOf(makeFailedOpen('pageFailed', { id: desk.id, title }));

    expect(latestConnectFailure(viewers, [desk], null)?.name).toBe('Desk iMac');
  });

  it('falls back to the address when neither the record nor the list has a name', () => {
    const viewers = mapOf(makeFailedOpen('pageFailed', { id: desk.id, title: null }));

    expect(latestConnectFailure(viewers, [], null)).toEqual({
      deviceId: desk.id,
      reason: 'pageFailed',
      name: 'desk.tail1234.ts.net:7443',
      device: null,
    });
  });

  it('cleans a name another machine chose before it goes into a sentence', () => {
    const hostile = `Desk\n\u202EiMac ${'W'.repeat(DISPLAY_NAME_MAX_CHARS)}`;
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: desk.id, title: hostile }));

    const name = latestConnectFailure(viewers, [desk], null)?.name ?? '';

    expect(name.startsWith('Desk iMac W')).toBe(true);
    expect(name.endsWith('…')).toBe(true);
    expect(Array.from(name)).toHaveLength(DISPLAY_NAME_MAX_CHARS + 1);
  });

  it('picks the record the shell reported last', () => {
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: desk.id }), makeFailedOpen('notTailRemote', { id: lan.id, title: 'Living room PC' }));

    expect(latestConnectFailure(viewers, [desk, lan], null)).toMatchObject({ deviceId: lan.id, reason: 'notTailRemote' });
  });

  it('passes over the record of the device the list is waiting for again', () => {
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: desk.id }), makeFailedOpen('pageFailed', { id: lan.id }));

    expect(latestConnectFailure(viewers, [desk, lan], lan.id)).toMatchObject({ deviceId: desk.id });
    expect(latestConnectFailure(mapOf(makeFailedOpen('noAnswer', { id: desk.id })), [desk], desk.id)).toBeNull();
  });

  it('keeps the record of a device the list no longer has, without the device', () => {
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: STUDIO_ID, title: 'Studio Mac' }));

    expect(latestConnectFailure(viewers, [desk], null)).toEqual({
      deviceId: STUDIO_ID,
      reason: 'noAnswer',
      name: 'Studio Mac',
      device: null,
    });
  });
});

describe('connectFailureKeys', () => {
  it('names every failure record by its device and its reason, and nothing else', () => {
    const viewers = mapOf(
      makeFailedOpen('noAnswer', { id: desk.id }),
      makeViewer({ id: lan.id, phase: 'failed' }),
      makeFailedOpen('pageFailed', { id: STUDIO_ID }),
    );

    expect(connectFailureKeys(viewers, null)).toEqual([
      connectFailureKey({ deviceId: desk.id, reason: 'noAnswer' }),
      connectFailureKey({ deviceId: STUDIO_ID, reason: 'pageFailed' }),
    ]);
  });

  it('tells the same device failing for another reason apart, and another device failing for the same reason', () => {
    const first = connectFailureKey({ deviceId: desk.id, reason: 'noAnswer' });

    expect(connectFailureKey({ deviceId: desk.id, reason: 'noAnswer' })).toBe(first);
    expect(connectFailureKey({ deviceId: desk.id, reason: 'pageFailed' })).not.toBe(first);
    expect(connectFailureKey({ deviceId: STUDIO_ID, reason: 'noAnswer' })).not.toBe(first);
  });

  it('leaves out the device the list is waiting for, as the notice does', () => {
    const viewers = mapOf(makeFailedOpen('noAnswer', { id: desk.id }), makeFailedOpen('pageFailed', { id: STUDIO_ID }));

    expect(connectFailureKeys(viewers, desk.id)).toEqual([connectFailureKey({ deviceId: STUDIO_ID, reason: 'pageFailed' })]);
  });
});

describe('tailscaleFailureIds', () => {
  it('lists every device whose connect failed because Tailscale was not connected', () => {
    const viewers = mapOf(makeFailedOpen('tailscaleOff', { id: desk.id }), makeFailedOpen('tailscaleOff', { id: STUDIO_ID }));

    expect(tailscaleFailureIds(viewers, null)).toEqual([desk.id, STUDIO_ID]);
  });

  it('leaves out a record with another reason, a failed window and a viewer that is open', () => {
    const viewers = mapOf(
      makeFailedOpen('nameNotFound', { id: desk.id }),
      makeViewer({ id: lan.id, phase: 'failed' }),
      makeViewer({ id: STUDIO_ID }),
    );

    expect(tailscaleFailureIds(viewers, null)).toEqual([]);
  });

  it('leaves out the device the list is waiting for: closing its record would give that connect up', () => {
    const viewers = mapOf(makeFailedOpen('tailscaleOff', { id: desk.id }), makeFailedOpen('tailscaleOff', { id: STUDIO_ID }));

    expect(tailscaleFailureIds(viewers, desk.id)).toEqual([STUDIO_ID]);
  });
});

describe('connectFailureText', () => {
  const TEXTS: Record<Locale, Record<FailureReason, { title: string; body: string }>> = {
    ko: {
      tailscaleOff: {
        title: 'Tailscale 이 연결돼 있지 않아 「Desk iMac」 장치에 연결하지 못했습니다.',
        body: 'Tailscale 을 연결한 뒤 다시 시도하세요.',
      },
      nameNotFound: {
        title: '「Desk iMac」 장치의 주소를 찾지 못했습니다.',
        body: 'Tailscale 이 연결돼 있는지, 그 장치가 같은 tailnet 에 있는지 확인하세요.',
      },
      noAnswer: {
        title: '「Desk iMac」 장치가 응답하지 않습니다.',
        body: '장치가 켜져 있고 TailRemote 가 실행 중인지 확인하세요.',
      },
      notTailRemote: {
        title: '「Desk iMac」 장치의 주소에서 응답은 왔지만 TailRemote 가 아닙니다.',
        body: '그 장치에서 TailRemote 가 실행 중인지 확인하세요.',
      },
      pageFailed: {
        title: '「Desk iMac」 장치의 화면을 불러오지 못했습니다.',
        body: '잠시 뒤 다시 연결하세요. 계속되면 그 장치의 TailRemote 를 다시 시작해 보세요.',
      },
    },
    en: {
      tailscaleOff: {
        title: 'Tailscale is not connected, so “Desk iMac” could not be reached.',
        body: 'Connect Tailscale, then try again.',
      },
      nameNotFound: {
        title: 'The address of “Desk iMac” could not be found.',
        body: 'Check that Tailscale is connected and that the device is on the same tailnet.',
      },
      noAnswer: {
        title: '“Desk iMac” did not answer.',
        body: 'Check that the device is on and that TailRemote is running on it.',
      },
      notTailRemote: {
        title: 'Something answered at the address of “Desk iMac”, but it is not TailRemote.',
        body: 'Check that TailRemote is running on that device.',
      },
      pageFailed: {
        title: 'The screen of “Desk iMac” could not be loaded.',
        body: 'Try connecting again in a moment. If it keeps failing, restart TailRemote on that device.',
      },
    },
  };
  const CASES = (['ko', 'en'] as const).flatMap((locale) => REASONS.map((reason) => [locale, reason] as const));

  it.each(CASES)('says in %s what happened and what to do for %s', (locale, reason) => {
    expect(connectFailureText(translatorFor(locale), failureOf(reason))).toEqual(TEXTS[locale][reason]);
  });

  it('says that the screen could not be loaded for a reason this build does not know', () => {
    const drifted = failureOf('hostBusy' as FailureReason);

    expect(connectFailureText(translatorFor('en'), drifted)).toEqual(TEXTS.en.pageFailed);
  });
});

describe('connectFailureActions', () => {
  it.each(REASONS.filter((reason) => reason !== 'tailscaleOff'))('offers to try the device again for %s', (reason) => {
    const actions = actionsFor(failureOf(reason), STOPPED);

    expect(actions.retryDevice).toBe(desk);
    expect(actions.tailscale).toEqual([]);
  });

  it('offers what the Tailscale line offers when Tailscale is not connected, in place of trying again', () => {
    const stopped = actionsFor(failureOf('tailscaleOff'), STOPPED);
    const android = actionsFor(failureOf('tailscaleOff'), VPN_OFF);

    expect(brief(stopped.tailscale)).toEqual(['connect:tailscale.action.connect']);
    expect(stopped.retryDevice).toBeNull();
    expect(brief(android.tailscale)).toEqual(['connect:tailscale.action.requestConnect', 'openApp:tailscale.action.openApp']);
    expect(android.retryDevice).toBeNull();
  });

  it.each([makeTailscaleStatus(), VPN_ON, makeTailscaleStatus({ phase: 'starting' })])(
    'offers to try again when the Tailscale state has nothing to offer (%#)',
    (status) => {
      const actions = actionsFor(failureOf('tailscaleOff'), status);

      expect(actions.tailscale).toEqual([]);
      expect(actions.retryDevice).toBe(desk);
    },
  );

  it('cannot try again a device the list no longer has', () => {
    const gone: ConnectFailure = { ...failureOf('noAnswer'), device: null };

    expect(actionsFor(gone, STOPPED).retryDevice).toBeNull();
    expect(actionsFor({ ...gone, reason: 'tailscaleOff' }, makeTailscaleStatus()).retryDevice).toBeNull();
  });

  it('offers nothing but trying again for a device on the same network that did not answer', () => {
    // 「설정 열기」는 어느 설정인지 말하지 못하고 응답하지 않는 장치마다 뜬다. 그래서 알림에는 두지 않는다.
    const actions = actionsFor(failureOf('noAnswer', lan), makeTailscaleStatus());

    expect(actions).toEqual({ tailscale: [], retryDevice: lan });
  });
});

describe('isTailscaleConnected', () => {
  it('is true when Tailscale runs, and on Android when the VPN looks like Tailscale', () => {
    expect(isTailscaleConnected(makeTailscaleStatus())).toBe(true);
    expect(isTailscaleConnected(VPN_ON)).toBe(true);
  });

  it('is false while it is off, starting, or not known', () => {
    expect(isTailscaleConnected(STOPPED)).toBe(false);
    expect(isTailscaleConnected(VPN_OFF)).toBe(false);
    expect(isTailscaleConnected(makeTailscaleStatus({ phase: 'starting' }))).toBe(false);
    expect(isTailscaleConnected(makeTailscaleStatus({ phase: 'unknown', vpnActive: null }))).toBe(false);
    expect(isTailscaleConnected(null)).toBe(false);
  });
});
