import { AlertIcon } from './icons';

type Props = {
  /** 입력란의 `aria-describedby` 가 가리킬 id. */
  id?: string;
  message: string;
  /** 셸이 준 기술적인 설명. 작게 덧붙인다. */
  detail?: string | null;
};

const ERROR_ICON_SIZE = 14;

/** 대화상자 안의 오류 한 줄. 색만으로 알리지 않도록 경고 아이콘을 같이 둔다. */
export function FieldError({ id, message, detail }: Props) {
  return (
    <p id={id} className="field__error" role="alert">
      <AlertIcon size={ERROR_ICON_SIZE} />
      <span>
        {message}
        {detail && <span className="field__error-detail">{detail}</span>}
      </span>
    </p>
  );
}
