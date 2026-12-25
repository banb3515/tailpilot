import { useI18n } from '../i18n';
import type { AppInfo } from '../lib/types';
import { ShieldIcon } from './icons';

type Props = {
  /** 아직 받지 못했으면 `null`. 자리는 그대로 두고 글자만 비운다. */
  appInfo: AppInfo | null;
  /** 「권한 및 설정」 안내를 연다. 처음 실행 때 본 내용에, 데스크톱에서는 원격 화면 창 설정이 더해진다. */
  onOpenSetup: () => void;
};

const SETUP_ICON_SIZE = 14;

export function Footer({ appInfo, onOpenSetup }: Props) {
  const { t } = useI18n();

  return (
    <footer className="app-footer">
      <button type="button" className="app-footer__link" onClick={onOpenSetup}>
        <ShieldIcon size={SETUP_ICON_SIZE} />
        <span>{t('footer.setup')}</span>
      </button>
      <span className="app-footer__version">
        {appInfo ? t('footer.version', { version: appInfo.version }) : t('app.name')}
      </span>
      {appInfo && <span className="app-footer__tested">{t('footer.tested', { version: appInfo.testedUpstream })}</span>}
    </footer>
  );
}
