import { useI18n } from '../i18n';
import type { AppInfo } from '../lib/types';

type Props = {
  /** 아직 받지 못했으면 `null`. 자리는 그대로 두고 글자만 비운다. */
  appInfo: AppInfo | null;
};

export function Footer({ appInfo }: Props) {
  const { t } = useI18n();

  return (
    <footer className="app-footer">
      <span>{appInfo ? t('footer.version', { version: appInfo.version }) : t('app.name')}</span>
      {appInfo && <span>{t('footer.tested', { version: appInfo.testedUpstream })}</span>}
    </footer>
  );
}
