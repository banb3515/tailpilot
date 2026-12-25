import { useRef } from 'react';
import type { SetupControls } from '../hooks/useSetup';
import type { TailscaleControls } from '../hooks/useTailscale';
import { useI18n } from '../i18n';
import {
  hasCtrlCmdSwap,
  hasHomeWidget,
  hasInputSourceKey,
  hasPictureInPicture,
  hasViewerWindows,
  setupFlavor,
  setupItemCopy,
} from '../lib/setupContent';
import type { SetupFlavor } from '../lib/setupContent';
import type { SetupItem, SetupStatus } from '../lib/types';
import { Dialog } from './Dialog';
import { FieldError } from './FieldError';
import { HomeWidgetSetting } from './HomeWidgetSetting';
import { Prose } from './Prose';
import { LanSetupItem, PermissionSetupItem, TailscaleSetupItem } from './SetupItems';
import { SwitchSetting } from './SwitchSetting';
import { ViewerWindowSetting } from './ViewerWindowSetting';
import { Spinner } from './icons';

type Props = {
  /** 처음 실행해서 저절로 뜬 것인가. 제목과 닫는 버튼의 이름이 달라진다. */
  isFirstRun: boolean;
  setup: SetupControls;
  tailscale: TailscaleControls;
  /** 장치 탐색과 모든 상태를 지금 다시 읽는다. */
  onRecheck: () => void;
  onOpenExternal: (url: string) => void;
  onClose: () => void;
};

type ItemProps = Pick<Props, 'setup' | 'tailscale' | 'onOpenExternal'> & {
  item: SetupItem;
  status: SetupStatus;
  flavor: SetupFlavor;
};

function SetupItemView({ item, status, flavor, setup, tailscale, onOpenExternal }: ItemProps) {
  const copy = setupItemCopy(item.id, flavor);
  // 이 빌드가 모르는 항목은 지어내서 설명하지 않고 건너뛴다.
  if (!copy) return null;

  if (item.id === 'tailscale') {
    return (
      <TailscaleSetupItem
        item={item}
        copy={copy}
        tailscale={tailscale}
        onOpenSettings={setup.openSettings}
        onOpenExternal={onOpenExternal}
      />
    );
  }
  if (item.id === 'lanDiscovery') {
    return <LanSetupItem item={item} copy={copy} flavor={flavor} mode={status.lanDiscovery} setup={setup} />;
  }
  return <PermissionSetupItem item={item} copy={copy} onOpenSettings={setup.openSettings} />;
}

/**
 * 「시작하기 전에」 / 「권한 및 설정」. OS 권한 창이 설명 없이 뜨지 않도록, 무엇을 위해 언제 묻는지를 먼저 보여 준다.
 * (docs/ARCHITECTURE.md 12절) 언제든 닫을 수 있고, 닫아도 앱은 그대로 쓸 수 있다.
 * 사용자가 직접 연 「권한 및 설정」에는 앱의 설정도 둔다: 데스크톱은 원격 화면 창을 여는 방식과 Ctrl 과 Cmd 맞바꾸기,
 * Windows 는 거기에 Caps Lock 으로 Mac 의 한/영 전환, Android 는 작은 창으로 계속 보기와 홈 화면 위젯 놓기.
 * 처음 실행 안내에는 넣지 않는다. 그 안내는 권한을 설명하는 자리이고, 설정은 기본값으로 시작해도 된다.
 */
export function SetupDialog({ isFirstRun, setup, tailscale, onRecheck, onOpenExternal, onClose }: Props) {
  const { t } = useI18n();
  const closeRef = useRef<HTMLButtonElement>(null);
  const { status } = setup;
  const flavor = status ? setupFlavor(status.platform) : null;
  // 앱의 설정은 사용자가 직접 연 창에서만, 그 플랫폼에 있는 것만 보인다.
  const shows = (isOnPlatform: (platform: SetupStatus['platform']) => boolean) =>
    status !== null && !isFirstRun && isOnPlatform(status.platform);
  const showsViewerWindow = shows(hasViewerWindows);
  const showsSwapCtrlCmd = shows(hasCtrlCmdSwap);
  const showsInputSourceKey = shows(hasInputSourceKey);
  const showsPictureInPicture = shows(hasPictureInPicture);
  const showsHomeWidget = shows(hasHomeWidget);
  // 처음 실행 안내는 저절로 떴으므로, 어디서 다시 볼 수 있는지를 맨 위에서 알려 준다. 닫아도 된다는 문단에 이어 붙인다.
  const intro = isFirstRun ? `${t('setup.intro')} ${t('setup.reopenHint')}` : t('setup.intro');

  return (
    <Dialog
      title={t(isFirstRun ? 'setup.title.firstRun' : 'setup.title')}
      onClose={onClose}
      initialFocusRef={closeRef}
      size="wide"
    >
      <div className="dialog__body">
        <Prose className="dialog__text" text={intro} />
        {!status && setup.isLoading && (
          <p className="dialog__status" role="status">
            <Spinner />
            <span>{t('setup.loading')}</span>
          </p>
        )}
        {!status && !setup.isLoading && <FieldError message={t('setup.loadFailed')} />}
        {/* 설정은 권한 항목보다 위에 둔다. macOS 는 항목이 넷이라, 아래에 두면 스크롤해야 보인다. */}
        {status && showsViewerWindow && (
          <ViewerWindowSetting
            mode={status.viewerWindow}
            pending={setup.viewerWindowPending}
            onChange={setup.changeViewerWindow}
          />
        )}
        {status && showsSwapCtrlCmd && (
          <SwitchSetting
            titleKey="setup.swapCtrlCmd.title"
            hintKey="setup.swapCtrlCmd.hint"
            isEnabled={status.swapCtrlCmd}
            pending={setup.swapCtrlCmdPending}
            onChange={setup.changeSwapCtrlCmd}
          />
        )}
        {status && showsInputSourceKey && (
          <SwitchSetting
            titleKey="setup.inputSourceKey.title"
            hintKey="setup.inputSourceKey.hint"
            isEnabled={status.inputSourceKey}
            pending={setup.inputSourceKeyPending}
            onChange={setup.changeInputSourceKey}
          />
        )}
        {status && showsPictureInPicture && (
          <SwitchSetting
            titleKey="setup.pictureInPicture.title"
            hintKey="setup.pictureInPicture.hint"
            isEnabled={status.pictureInPicture}
            pending={setup.pictureInPicturePending}
            onChange={setup.changePictureInPicture}
          />
        )}
        {showsHomeWidget && <HomeWidgetSetting widget={setup.homeWidget} />}
        {status && flavor && (
          <ol className="setup-items">
            {status.items.map((item) => (
              <SetupItemView
                key={item.id}
                item={item}
                status={status}
                flavor={flavor}
                setup={setup}
                tailscale={tailscale}
                onOpenExternal={onOpenExternal}
              />
            ))}
          </ol>
        )}
        {flavor === 'android' && <Prose className="dialog__footnote" text={t('setup.android.lanNote')} />}
      </div>
      <div className="dialog__footer">
        <button type="button" className="button" onClick={onRecheck}>
          {t('setup.recheck')}
        </button>
        <button ref={closeRef} type="button" className="button" onClick={onClose}>
          {t(isFirstRun ? 'setup.later' : 'setup.done')}
        </button>
      </div>
    </Dialog>
  );
}
