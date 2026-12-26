package app.tailpilot

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/**
 * Android 쪽이 스스로 띄우는 글(가림 화면, 토스트)이 두 언어에서 짝이 맞는지 본다.
 * 한쪽에만 있는 이름은 한국어 화면에서 영어로 보이고, 끼워 넣는 값의 수가 다르면 그 언어에서만 글이 깨진다.
 */
class ViewerStringsTest {
  private val english = strings("src/main/res/values/viewer_strings.xml")
  private val korean = strings("src/main/res/values-ko/viewer_strings.xml")

  private fun strings(path: String): Map<String, String> =
    DocumentBuilderFactory.newInstance()
      .newDocumentBuilder()
      .parse(File(path))
      .documentElement
      .let { root -> (0 until root.childNodes.length).map(root.childNodes::item) }
      .filterIsInstance<Element>()
      .filter { it.tagName == "string" }
      .associate { it.getAttribute("name") to it.textContent }

  private fun placeholders(text: String): List<String> =
    Regex("""%\d+\$[sd]""").findAll(text).map { it.value }.sorted().toList()

  @Test
  fun everyViewerStringExistsInKoreanAndEnglish() {
    assertEquals(english.keys, korean.keys)
    assertTrue(english.isNotEmpty())
    for ((name, text) in english) {
      assertTrue(name, text.isNotBlank() && korean.getValue(name).isNotBlank())
      assertEquals(name, placeholders(text), placeholders(korean.getValue(name)))
    }
  }

  @Test
  fun theCoverSaysWhichDeviceIsBeingConnectedTo() {
    assertEquals("Connecting to %1\$s…", english["open_cover_connecting"])
    assertEquals("%1\$s에 연결하는 중…", korean["open_cover_connecting"])
  }

  @Test
  fun theCoverHasACancelButton() {
    assertEquals("Cancel", english["open_cover_cancel"])
    assertEquals("취소", korean["open_cover_cancel"])
  }

  @Test
  fun aFailedOpenFromAnotherScreenIsToldWithTheDeviceName() {
    assertEquals("Could not connect to %1\$s", english["open_failed_toast"])
    assertEquals("%1\$s에 연결하지 못했습니다", korean["open_failed_toast"])
  }

  @Test
  fun theSentencesThatNameADeviceTakeExactlyOneName() {
    // 코드는 장치 이름 하나만 넘긴다(`getString(id, name)`). 자리가 없거나 더 있으면 실행 중에 깨진다.
    for (name in listOf("open_cover_connecting", "open_failed_toast")) {
      assertEquals(name, listOf("%1\$s"), placeholders(english.getValue(name)))
      assertEquals(name, listOf("%1\$s"), placeholders(korean.getValue(name)))
    }
  }
}
