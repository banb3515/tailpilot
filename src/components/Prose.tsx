import { Fragment } from 'react';
import { proseLines, prosePieces } from '../lib/prose';

// 읽는 글을 그리는 한 곳. 사전의 문구를 문단(또는 번호 목록)으로 나누고, 화면에 보이는 이름이 줄 끝에서 갈리지 않게 한다.
// 규칙은 src/lib/prose.ts 에 있다. 조각의 순서는 문구가 정하고 바뀌지 않으므로 순서를 키로 쓴다.

type TextProps = {
  text: string;
};

/** 글자만 그린다. 문단을 따로 두지 않는 자리(목록의 한 줄 등)에서 쓴다. */
export function ProseText({ text }: TextProps) {
  return (
    <>
      {prosePieces(text).map((piece, index) =>
        piece.keepTogether ? (
          <span key={index} className="keep-together">
            {piece.text}
          </span>
        ) : (
          <Fragment key={index}>{piece.text}</Fragment>
        ),
      )}
    </>
  );
}

type BlockProps = {
  /** 줄바꿈으로 문단을 가른 문구. */
  text: string;
  /** 쓰는 자리의 모양(글자 색·크기). */
  className?: string;
  /** 입력란의 `aria-describedby` 처럼 이 글을 가리킬 때 쓴다. */
  id?: string;
};

function blockClass(base: string, className: string | undefined): string {
  return className ? `${base} ${className}` : base;
}

/** 문구를 문단으로 그린다. 줄바꿈마다 문단이 하나다. 그릴 글이 없으면 아무것도 그리지 않는다. */
export function Prose({ text, className, id }: BlockProps) {
  const lines = proseLines(text);
  if (lines.length === 0) return null;

  return (
    <div id={id} className={blockClass('prose', className)}>
      {lines.map((line, index) => (
        <p key={index}>
          <ProseText text={line} />
        </p>
      ))}
    </div>
  );
}

/** 차례로 하는 일을 번호 목록으로 그린다. 한 줄이 한 단계다. 할 일이 하나뿐이면 문단으로 그린다. */
export function Steps({ text, className, id }: BlockProps) {
  const lines = proseLines(text);
  if (lines.length <= 1) return <Prose text={text} className={className} id={id} />;

  return (
    <ol id={id} className={blockClass('prose steps', className)}>
      {lines.map((line, index) => (
        <li key={index}>
          <ProseText text={line} />
        </li>
      ))}
    </ol>
  );
}
