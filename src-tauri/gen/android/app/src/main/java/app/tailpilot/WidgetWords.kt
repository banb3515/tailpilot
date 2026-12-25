package app.tailpilot

/**
 * 위젯의 정해진 글이 낱말 가운데에서 줄이 바뀌지 않게 한다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 한글은 글자마다 줄을 바꿀 수 있다. 그래서 두 줄까지 쓰는 글이 좁은 위젯에서 「Tailscale 연결」「됨」처럼 마지막 글자만
 * 다음 줄로 넘어간다. 한글이 낀 글자 사이마다 줄 바꿈을 막는 보이지 않는 글자(낱말 잇기, U+2060)를 끼우면
 * 띄어 쓴 곳에서만 줄이 바뀐다. 낱말 하나가 한 줄보다 길면 시스템이 그 낱말만 글자에서 끊는다.
 *
 * 화면에 보이는 글에만 쓴다. 화면 낭독기가 읽는 말(`contentDescription`)에는 쓰지 않는다.
 */
internal object WidgetWords {
  private const val WORD_JOINER = '\u2060'

  /**
   * [text] 에서 한글이 낀 낱말의 글자 사이를 잇는다. 띄어 쓴 곳은 그대로 둔다.
   * 한글이 없는 낱말(로마자, 숫자)은 손대지 않는다. 본디 가운데에서 줄이 바뀌지 않고, 끼우면 글자 사이의 간격 맞춤만 흐트러진다.
   */
  fun whole(text: String): String {
    val joined = StringBuilder(text.length * 2)
    var previous: Int? = null
    var index = 0
    while (index < text.length) {
      val point = text.codePointAt(index)
      if (previous != null && staysTogether(previous, point)) joined.append(WORD_JOINER)
      joined.appendCodePoint(point)
      previous = point
      index += Character.charCount(point)
    }
    return joined.toString()
  }

  /** 띄어 쓰지 않은 두 글자 가운데 하나라도 한글이면 그 사이에서 줄을 바꾸지 않는다. */
  private fun staysTogether(before: Int, after: Int): Boolean =
    !Character.isWhitespace(before) && !Character.isWhitespace(after) && (isHangul(before) || isHangul(after))

  private fun isHangul(point: Int): Boolean = Character.UnicodeScript.of(point) == Character.UnicodeScript.HANGUL
}
