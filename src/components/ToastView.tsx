import { useI18n } from '../i18n';
import type { Toast } from '../hooks/useToast';
import { Prose } from './Prose';
import { AlertIcon, CheckCircleIcon, CloseIcon } from './icons';

type Props = {
  toast: Toast | null;
  onDismiss: () => void;
};

/** 알림 자리는 항상 그려 둔다. 비어 있던 aria-live 영역에 글자가 들어와야 읽어 주기 때문이다. */
export function ToastView({ toast, onDismiss }: Props) {
  const { t } = useI18n();

  return (
    <div className="toast-region" role="status" aria-live="polite">
      {toast && (
        <div key={toast.id} className={`toast toast--${toast.tone}`}>
          {toast.tone === 'danger' ? <AlertIcon /> : <CheckCircleIcon />}
          <Prose className="toast__text" text={toast.text} />
          <button type="button" className="icon-button icon-button--small" aria-label={t('toast.dismiss')} onClick={onDismiss}>
            <CloseIcon size={14} />
          </button>
        </div>
      )}
    </div>
  );
}
