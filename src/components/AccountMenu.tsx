import { useI18n } from '../i18n';
import { currentAccountLabel } from '../lib/tailscaleView';
import type { TailscaleAccount, TailscaleStatus } from '../lib/types';
import { MenuButton } from './MenuButton';
import type { MenuItem } from './MenuButton';
import { ChevronDownIcon } from './icons';

type Props = {
  status: TailscaleStatus;
  /** 다른 일이 진행 중이면 참. 메뉴를 열지 않는다. */
  isDisabled: boolean;
  /** 지금 쓰는 계정이 아닌 것을 골랐을 때. 확인을 받고 바꾸는 일은 부르는 쪽이 한다. */
  onChoose: (account: TailscaleAccount) => void;
};

/** Tailscale 계정 고르기. 계정마다 이름과 tailnet 을 보여 주고, 지금 쓰는 계정에 표시를 한다. */
export function AccountMenu({ status, isDisabled, onChoose }: Props) {
  const { t } = useI18n();
  const current = currentAccountLabel(status);
  const items: MenuItem[] = status.accounts.map((account) => ({
    id: account.id,
    label: account.label,
    detail: account.detail,
    isChecked: account.current,
    onSelect: () => {
      if (!account.current) onChoose(account);
    },
  }));

  return (
    <MenuButton
      label={current ? t('tailscale.account.menu', { label: current }) : t('tailscale.account.choose')}
      items={items}
      buttonClassName="button account-trigger"
      isDisabled={isDisabled}
    >
      <span className="account-trigger__label">{current ?? t('tailscale.account.choose')}</span>
      <ChevronDownIcon size={14} />
    </MenuButton>
  );
}
