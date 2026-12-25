import { Prose } from './Prose';
import { AlertIcon } from './icons';

type Props = {
  /** 입력란의 `aria-describedby` 가 가리킬 id. */
  id?: string;
  /** 줄바꿈으로 문단을 가른 문구. 첫 문단이 무슨 일이 있었는지다. */
  message: string;
  /** 셸이 준 기술적인 설명. 작게 덧붙인다. */
  detail?: string | null;
};

const ERROR_ICON_SIZE = 14;

/** 대화상자 안의 오류. 색만으로 알리지 않도록 경고 아이콘을 같이 둔다. 무슨 일인지와 할 일은 문단을 따로 둔다. */
export function FieldError({ id, message, detail }: Props) {
  return (
    <div id={id} className="field__error" role="alert">
      <AlertIcon size={ERROR_ICON_SIZE} />
      <div className="field__error-text">
        <Prose text={message} />
        {detail && <p className="field__error-detail">{detail}</p>}
      </div>
    </div>
  );
}
