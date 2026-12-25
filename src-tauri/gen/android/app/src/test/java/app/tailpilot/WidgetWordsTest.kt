package app.tailpilot

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 위젯의 정해진 글이 낱말 가운데에서 줄이 바뀌지 않게 하는 규칙. */
class WidgetWordsTest {
  private val joiner = "\u2060"

  @Test
  fun aKoreanWordIsNotSplitBetweenItsSyllables() {
    // 2x1 칸의 위젯에서 「Tailscale 연결」「됨」으로 끊기던 글이다.
    assertEquals("Tailscale 연${joiner}결${joiner}됨", WidgetWords.whole("Tailscale 연결됨"))
  }

  @Test
  fun aLineCanStillBreakAtEverySpace() {
    val whole = WidgetWords.whole("장치 목록을 불러옵니다")

    assertEquals("장${joiner}치 목${joiner}록${joiner}을 불${joiner}러${joiner}옵${joiner}니${joiner}다", whole)
    assertFalse(whole.contains(" $joiner") || whole.contains("$joiner "))
  }

  @Test
  fun lettersAndDigitsNextToHangulStayWithIt() {
    assertEquals("장${joiner}치 5${joiner}대", WidgetWords.whole("장치 5대"))
    assertEquals("PC${joiner}에 연${joiner}결", WidgetWords.whole("PC에 연결"))
  }

  @Test
  fun textWithoutHangulIsLeftAsItIs() {
    // 로마자는 낱말 가운데에서 줄이 바뀌지 않는다. 손대면 글자 사이의 간격 맞춤만 흐트러진다.
    for (text in listOf("Tailscale not installed", "Open TailPilot to load your devices", "18:40", "")) {
      assertEquals(text, WidgetWords.whole(text))
    }
  }

  @Test
  fun aCharacterOutsideTheBasicPlaneIsNotCutInHalf() {
    // 한글 옆의 그림 글자(두 칸짜리 문자)는 통째로 붙는다.
    assertEquals("집$joiner\uD83D\uDCBB", WidgetWords.whole("집\uD83D\uDCBB"))
  }

  @Test
  fun theTextsThatCanTakeTwoLinesAreShownThroughIt() {
    // 두 줄까지 쓰는 정해진 글: 가장 작은 위젯의 상태 줄, 장치가 없을 때의 제목과 작은 글.
    val compact = File("src/main/java/app/tailpilot/WidgetCompact.kt").readText()
    val panel = File("src/main/java/app/tailpilot/WidgetPanel.kt").readText()

    assertTrue(compact.contains("setTextViewText(R.id.widget_tiny_state, WidgetWords.whole(state))"))
    assertTrue(panel.contains("setTextViewText(R.id.widget_notice_title, WidgetWords.whole(title))"))
    assertTrue(panel.contains("setTextViewText(R.id.widget_notice_hint, WidgetWords.whole(hint))"))
  }

  @Test
  fun whatAScreenReaderReadsKeepsThePlainText() {
    // 보이지 않는 글자는 화면에 보이는 글에만 끼운다. 낭독기가 읽는 말에는 넣지 않는다.
    for (name in listOf("WidgetCompact.kt", "WidgetPanel.kt")) {
      val described =
        File("src/main/java/app/tailpilot/$name").readLines().filter { it.contains("setContentDescription(") }

      assertTrue(name, described.isNotEmpty())
      assertTrue(name, described.none { it.contains("WidgetWords") })
    }
  }
}
