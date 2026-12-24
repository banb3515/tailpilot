// 글자를 클립보드에 넣는다. 성공 여부를 돌려주므로 실패를 사용자에게 알릴 수 있다.

function copyWithSelection(text: string): boolean {
  if (typeof document.execCommand !== 'function') return false;
  const area = document.createElement('textarea');
  area.value = text;
  area.setAttribute('readonly', '');
  area.style.position = 'fixed';
  area.style.opacity = '0';
  document.body.appendChild(area);
  area.select();
  try {
    return document.execCommand('copy');
  } catch {
    // 이 방법도 막혀 있으면 복사할 길이 없다. 호출한 쪽이 실패를 알린다.
    return false;
  } finally {
    area.remove();
  }
}

export async function copyText(text: string): Promise<boolean> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // 권한이 없거나 보안 컨텍스트가 아닐 때다. 아래의 옛 방법으로 한 번 더 해 본다.
    }
  }
  return copyWithSelection(text);
}
