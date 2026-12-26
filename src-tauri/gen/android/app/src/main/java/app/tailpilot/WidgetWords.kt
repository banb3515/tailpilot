package app.tailpilot

/**
 * 위젯의 글이 낱말 가운데에서 줄이 바뀌지 않게 한다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 한글은 글자마다 줄을 바꿀 수 있다. 그래서 두 줄까지 쓰는 글이 좁은 위젯에서 「Tailscale 연결」「됨」처럼 마지막 글자만
 * 다음 줄로 넘어간다. 한글이 낀 글자 사이마다 줄 바꿈을 막는 보이지 않는 글자(낱말 잇기, U+2060)를 끼우면
 * 띄어 쓴 곳에서만 줄이 바뀐다. 낱말 하나가 한 줄보다 길면 시스템이 그 낱말만 글자에서 끊는다.
 *
 * 띄어 쓰지 않은 장치 이름(`DESKTOP-OFFICE1`)은 반대로 줄을 바꿀 곳이 없다. 두 줄이 되면 들어가는 데까지 채우고
 * 아무 글자에서나 끊겨 「DESKTOP-OF」「FICE1」이 된다(Android 14 의 글 엔진으로 그려서 보았다. 붙임표 뒤에서도 줄을
 * 바꾸지 않았다). 이음표 뒤에 보이지 않는 줄 바꿈 자리(U+200B)를 끼워 거기서 끊기게 한다([name]).
 *
 * 화면에 보이는 글에만 쓴다. 화면 낭독기가 읽는 말(`contentDescription`)에는 쓰지 않는다.
 */
internal object WidgetWords {
  private const val WORD_JOINER = '\u2060'
  private const val BREAK_SPOT = '\u200B'

  /** 이름을 잇는 글자. 그 뒤에서는 줄을 바꿔도 읽기에 어색하지 않다. */
  private const val JOINTS = "-_."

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

  /**
   * 두 줄까지 쓰는 장치 이름. [whole] 처럼 한글 낱말을 통째로 두고, 글자와 글자를 잇는 이음표(`-`, `_`, `.`) 뒤에는
   * 줄을 바꿀 수 있는 자리를 끼운다. 이름의 맨 앞이나 맨 뒤, 띄어 쓴 곳 옆의 이음표에는 끼우지 않는다.
   */
  fun name(text: String): String {
    val shown = StringBuilder(text.length * 2)
    var previous: Int? = null
    var hasWordBefore = false
    var index = 0
    while (index < text.length) {
      val point = text.codePointAt(index)
      val isWord = Character.isLetterOrDigit(point)
      when {
        previous == null -> Unit
        isWord && hasWordBefore && isJoint(previous) -> shown.append(BREAK_SPOT)
        staysTogether(previous, point) -> shown.append(WORD_JOINER)
      }
      shown.appendCodePoint(point)
      // 이음표 앞에 글자가 있었는지를 낱말(띄어 쓴 곳 사이)마다 따로 센다.
      hasWordBefore = !Character.isWhitespace(point) && (hasWordBefore || isWord)
      previous = point
      index += Character.charCount(point)
    }
    return shown.toString()
  }

  private fun isJoint(point: Int): Boolean = point < Char.MIN_SURROGATE.code && JOINTS.indexOf(point.toChar()) >= 0

  /** 띄어 쓰지 않은 두 글자 가운데 하나라도 한글이면 그 사이에서 줄을 바꾸지 않는다. */
  private fun staysTogether(before: Int, after: Int): Boolean =
    !Character.isWhitespace(before) && !Character.isWhitespace(after) && (isHangul(before) || isHangul(after))

  private fun isHangul(point: Int): Boolean = Character.UnicodeScript.of(point) == Character.UnicodeScript.HANGUL
}
