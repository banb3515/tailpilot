import { useI18n } from '../i18n';
import type { AppInfo, TailnetInfo } from '../lib/types';
import { TailscaleChip } from './TailscaleChip';
import { AppMark, PlusIcon, RefreshIcon, Spinner } from './icons';

type Props = {
  tailnet: TailnetInfo | null;
  isRefreshing: boolean;
  /** 단축키 표기를 플랫폼에 맞추는 데 쓴다. 아직 모르면 `null`. */
  platform: AppInfo['platform'] | null;
  onRefresh: () => void;
  onAddDevice: () => void;
};

function shortcutHint(platform: AppInfo['platform'] | null, key: string): string | null {
  if (platform === 'android' || platform === 'ios' || platform === null) return null;
  return platform === 'macos' ? `⌘${key}` : `Ctrl+${key}`;
}

function withHint(label: string, hint: string | null): string {
  return hint ? `${label} (${hint})` : label;
}

export function Header({ tailnet, isRefreshing, platform, onRefresh, onAddDevice }: Props) {
  const { t } = useI18n();
  const refreshLabel = isRefreshing ? t('header.refreshing') : t('header.refresh');

  return (
    <header className="app-header">
      <div className="app-header__brand">
        <AppMark />
        <h1 className="app-header__title">{t('app.name')}</h1>
      </div>
      <TailscaleChip tailnet={tailnet} isRefreshing={isRefreshing} />
      <div className="app-header__actions">
        <button
          type="button"
          className="icon-button"
          aria-label={refreshLabel}
          aria-busy={isRefreshing}
          aria-disabled={isRefreshing}
          title={withHint(refreshLabel, shortcutHint(platform, 'R'))}
          onClick={isRefreshing ? undefined : onRefresh}
        >
          {isRefreshing ? <Spinner /> : <RefreshIcon />}
        </button>
        <button
          type="button"
          className="button button--primary"
          title={withHint(t('header.addDevice'), shortcutHint(platform, 'N'))}
          onClick={onAddDevice}
        >
          <PlusIcon />
          <span>{t('header.addDevice')}</span>
        </button>
      </div>
    </header>
  );
}
