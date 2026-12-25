import { useId } from 'react';
import type { ReactNode } from 'react';
import type { SetupControls } from '../hooks/useSetup';
import type { TailscaleControls } from '../hooks/useTailscale';
import { useI18n } from '../i18n';
import type { MessageKey } from '../i18n';
import { lanNoteKey, lanRequestLabel, permissionNoteKey } from '../lib/setupContent';
import type { SettingsLink, SetupFlavor, SetupItemCopy } from '../lib/setupContent';
import { isTailscaleAppMissing, summarizeTailscale, tailscaleActions } from '../lib/tailscaleView';
import type { LanDiscovery, SettingsTarget, SetupItem } from '../lib/types';
import { Prose, Steps } from './Prose';
import { StateBadge } from './StateBadge';
import { TailscaleActions } from './TailscaleActions';
import { TailscaleGlyphIcon } from './TailscaleGlyphIcon';
import { Spinner } from './icons';

type FrameProps = {
  item: SetupItem;
  copy: SetupItemCopy;
  children: ReactNode;
};

/** 항목 하나의 틀: 제목과 상태, 그리고 무엇을 위한 것인지. 나머지는 항목마다 다르다. */
function SetupItemFrame({ item, copy, children }: FrameProps) {
  const { t } = useI18n();
  const titleId = useId();

  return (
    <li className="setup-item">
      <div role="group" aria-labelledby={titleId} data-setup-item={item.id}>
        <div className="setup-item__head">
          <h3 id={titleId} className="setup-item__title">
            {t(copy.titleKey)}
          </h3>
          <StateBadge state={item.state} />
        </div>
        <Prose className="setup-item__why" text={t(copy.whyKey)} />
        {children}
      </div>
    </li>
  );
}

/** 설명 한 덩어리. 키를 여럿 주면 한 문단으로 잇고, 없는 것(`null`)은 건너뛴다. 문구 안의 줄바꿈은 문단을 가른다. */
function Line({ textKey }: { textKey: MessageKey | null | Array<MessageKey | null> }) {
  const { t } = useI18n();
  const keys = (Array.isArray(textKey) ? textKey : [textKey]).filter((key): key is MessageKey => key !== null);
  if (keys.length === 0) return null;
  return <Prose className="setup-item__line" text={keys.map((key) => t(key)).join(' ')} />;
}

/** OS 설정에서 손으로 찾아가는 경로. 설정 화면을 여는 버튼이 듣지 않을 때를 위해 항상 같이 적는다. */
function PathLine({ pathKey }: { pathKey: MessageKey | null }) {
  const { t } = useI18n();
  if (!pathKey) return null;
  return (
    <p className="setup-item__path">
      <span className="setup-item__path-label">{t('setup.path')}</span>
      <span className="setup-item__path-value">{t(pathKey)}</span>
    </p>
  );
}

type SettingsButtonProps = {
  link: SettingsLink | null;
  onOpen: (target: SettingsTarget) => void;
};

function SettingsButton({ link, onOpen }: SettingsButtonProps) {
  const { t } = useI18n();
  if (!link) return null;
  return (
    <button type="button" className="button" onClick={() => onOpen(link.target)}>
      {t(link.labelKey)}
    </button>
  );
}

type TailscaleItemProps = {
  item: SetupItem;
  copy: SetupItemCopy;
  tailscale: TailscaleControls;
  onOpenSettings: (target: SettingsTarget) => void;
  onOpenExternal: (url: string) => void;
};

/** Tailscale 연결. 첫 화면의 상태 줄과 같은 상태, 같은 버튼을 보여 준다. */
export function TailscaleSetupItem({ item, copy, tailscale, onOpenSettings, onOpenExternal }: TailscaleItemProps) {
  const { t } = useI18n();
  const { status, busy } = tailscale;
  const context = { isLoading: tailscale.isLoading, isStartingLong: tailscale.isStartingLong };
  const summary = summarizeTailscale(status, context);
  // 연결돼 있으면(Android 에서는 그렇게 보이면) 연결하는 방법은 필요 없다.
  // Android 에 Tailscale 앱이 없을 때도 「앱을 열어…」는 아직 할 수 없는 일이라 설치 안내만 보인다.
  const showsHowTo = summary.tone !== 'ok' && !(status !== null && isTailscaleAppMissing(status));

  return (
    <SetupItemFrame item={item} copy={copy}>
      <p className={`setup-item__status setup-item__status--${summary.tone}`}>
        <TailscaleGlyphIcon glyph={summary.glyph} />
        <span>{t(summary.titleKey)}</span>
      </p>
      <Line textKey={summary.bodyKey} />
      {/* 연결하는 방법은 차례로 하는 일이다. 여러 줄이면 번호 목록으로 보인다. */}
      {showsHowTo && copy.fixKey && <Steps className="setup-item__steps" text={t(copy.fixKey)} />}
      <div className="setup-item__actions">
        <TailscaleActions
          actions={tailscaleActions(status, context)}
          busy={busy}
          onCommand={tailscale.runCommand}
          onOpenExternal={onOpenExternal}
        />
        <SettingsButton link={copy.settings} onOpen={onOpenSettings} />
      </div>
    </SetupItemFrame>
  );
}

type LanItemProps = {
  item: SetupItem;
  copy: SetupItemCopy;
  flavor: SetupFlavor;
  mode: LanDiscovery;
  setup: SetupControls;
};

/**
 * 같은 네트워크에서 장치 찾기. 켜기 전에는 검색을 하지 않으므로 OS 권한 창도 뜨지 않는다.
 * 여기의 버튼이 검색을 켜고 탐색을 돌리며, 그때 OS 가 묻는다. 켠 뒤에는 다시 끌 수 있다.
 */
export function LanSetupItem({ item, copy, flavor, mode, setup }: LanItemProps) {
  const { t } = useI18n();
  const isOn = mode === 'on';
  const isBusy = setup.lanBusy !== null;
  const next: LanDiscovery = isOn ? 'off' : 'on';

  return (
    <SetupItemFrame item={item} copy={copy}>
      {!isOn && <Line textKey={copy.whenKey} />}
      <Line textKey={lanNoteKey(mode, item.state, copy)} />
      <div className="setup-item__actions">
        <button
          type="button"
          className={isOn ? 'button' : 'button button--primary'}
          aria-disabled={isBusy}
          aria-busy={isBusy}
          onClick={isBusy ? undefined : () => setup.changeLanDiscovery(next)}
        >
          {isBusy && <Spinner />}
          <span>{t(isOn ? 'setup.lan.turnOff' : lanRequestLabel(flavor))}</span>
        </button>
        <SettingsButton link={copy.settings} onOpen={setup.openSettings} />
      </div>
      <PathLine pathKey={copy.pathKey} />
    </SetupItemFrame>
  );
}

type PermissionItemProps = {
  item: SetupItem;
  copy: SetupItemCopy;
  onOpenSettings: (target: SettingsTarget) => void;
};

/** OS 가 필요할 때 스스로 묻는 권한(파일 받기, 붙여넣기). 미리 요청하지 않고, 설명과 설정으로 가는 길만 둔다. */
export function PermissionSetupItem({ item, copy, onOpenSettings }: PermissionItemProps) {
  return (
    <SetupItemFrame item={item} copy={copy}>
      <Line textKey={copy.whenKey} />
      {/* 알 수 없다는 말과, 그럴 때 할 일을 한 문단으로 잇는다. */}
      <Line textKey={[permissionNoteKey(item), copy.fixKey]} />
      <div className="setup-item__actions">
        <SettingsButton link={copy.settings} onOpen={onOpenSettings} />
      </div>
      <PathLine pathKey={copy.pathKey} />
    </SetupItemFrame>
  );
}
