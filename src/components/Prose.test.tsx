import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Prose, ProseText, Steps } from './Prose';

const texts = (elements: Iterable<Element>) => Array.from(elements, (element) => element.textContent);

describe('Prose', () => {
  it('draws one paragraph for every line of the message', () => {
    const { container } = render(<Prose text={'첫 문단입니다.\n둘째 문단입니다. 두 문장입니다.'} />);

    const block = container.firstElementChild;
    expect(block?.tagName).toBe('DIV');
    expect(block).toHaveClass('prose');
    expect(texts(block?.children ?? [])).toEqual(['첫 문단입니다.', '둘째 문단입니다. 두 문장입니다.']);
    expect(Array.from(block?.children ?? [], (child) => child.tagName)).toEqual(['P', 'P']);
  });

  it('carries the class and the id of the place it is used in, so that a field can point to it', () => {
    const { container } = render(<Prose id="hint-1" className="field__hint" text="비워 두면 장치가 알려준 이름을 씁니다." />);

    const block = container.firstElementChild;
    expect(block).toHaveAttribute('id', 'hint-1');
    expect(block).toHaveClass('prose', 'field__hint');
    expect(block?.querySelectorAll('p')).toHaveLength(1);
  });

  it('draws nothing for an empty message', () => {
    const { container } = render(<Prose text={' \n '} />);

    expect(container).toBeEmptyDOMElement();
  });

  it('keeps a UI name and the particle after it on one line without changing the words', () => {
    const sentence = '창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.';
    const { container } = render(<Prose text={sentence} />);

    const paragraph = container.querySelector('p');
    expect(paragraph).toHaveTextContent(sentence, { normalizeWhitespace: false });
    expect(texts(paragraph?.querySelectorAll('.keep-together') ?? [])).toEqual(['「권한 및 설정」에서']);
  });
});

describe('Steps', () => {
  it('numbers the lines of a message as steps', () => {
    const { container } = render(<Steps text={'Tailscale 앱을 엽니다.\n같은 계정으로 로그인합니다.\n연결을 켭니다.'} />);

    const list = container.firstElementChild;
    expect(list?.tagName).toBe('OL');
    expect(list).toHaveClass('prose', 'steps');
    expect(texts(list?.querySelectorAll(':scope > li') ?? [])).toEqual([
      'Tailscale 앱을 엽니다.',
      '같은 계정으로 로그인합니다.',
      '연결을 켭니다.',
    ]);
  });

  it('is a plain paragraph when there is only one thing to do', () => {
    const { container } = render(<Steps className="setup-item__line" text="Tailscale 앱에서 연결을 켜 주세요." />);

    expect(container.querySelector('ol')).not.toBeInTheDocument();
    const block = container.firstElementChild;
    expect(block).toHaveClass('prose', 'setup-item__line');
    expect(texts(block?.querySelectorAll('p') ?? [])).toEqual(['Tailscale 앱에서 연결을 켜 주세요.']);
  });

  it('keeps UI names together inside a step', () => {
    const { container } = render(<Steps text={'현재 계정을 누릅니다.\n바꿀 계정이나 「Add another account」를 누릅니다.'} />);

    expect(texts(container.querySelectorAll('li .keep-together'))).toEqual(['「Add another account」를']);
  });
});

describe('ProseText', () => {
  it('draws the words without a paragraph of its own', () => {
    const { container } = render(
      <li>
        <ProseText text="TailRemote 를 열고 「허용」을 누르세요." />
      </li>,
    );

    const item = container.querySelector('li');
    expect(item?.querySelector('p')).not.toBeInTheDocument();
    expect(item).toHaveTextContent('TailRemote 를 열고 「허용」을 누르세요.', { normalizeWhitespace: false });
    // 로마자 낱말 뒤에 띄어 쓴 조사도 그 낱말과 한 줄에 묶인다.
    expect(texts(item?.querySelectorAll('.keep-together') ?? [])).toEqual(['TailRemote 를', '「허용」을']);
  });
});
