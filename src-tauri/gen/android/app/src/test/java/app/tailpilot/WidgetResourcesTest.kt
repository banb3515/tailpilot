package app.tailpilot

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/**
 * 위젯의 자원이 두 언어, 두 모드에서 짝이 맞는지 본다. 위젯은 홈 화면이 그리므로 글과 색을 자원으로만 정한다.
 * 한쪽에만 있는 이름은 다른 쪽에서 엉뚱한 값(영어, 밝은 모드의 색)으로 보인다.
 */
class WidgetResourcesTest {
  private fun values(path: String, tag: String): Map<String, String> =
    DocumentBuilderFactory.newInstance()
      .newDocumentBuilder()
      .parse(File(path))
      .documentElement
      .let { root -> (0 until root.childNodes.length).map(root.childNodes::item) }
      .filterIsInstance<Element>()
      .filter { it.tagName == tag }
      .associate { it.getAttribute("name") to it.textContent }

  private fun placeholders(text: String): List<String> =
    Regex("""%\d+\$[sd]""").findAll(text).map { it.value }.sorted().toList()

  @Test
  fun everyWidgetStringExistsInKoreanAndEnglish() {
    val english = values("src/main/res/values/widget_strings.xml", "string")
    val korean = values("src/main/res/values-ko/widget_strings.xml", "string")

    assertEquals(english.keys, korean.keys)
    assertTrue(english.isNotEmpty())
    for ((name, text) in english) {
      assertTrue(name, text.isNotBlank() && korean.getValue(name).isNotBlank())
      // 끼워 넣는 값의 수가 다르면 한쪽 언어에서만 글이 깨진다.
      assertEquals(name, placeholders(text), placeholders(korean.getValue(name)))
    }
  }

  @Test
  fun theAgreedSentencesAreUsedAsTheyAre() {
    val english = values("src/main/res/values/widget_strings.xml", "string")
    val korean = values("src/main/res/values-ko/widget_strings.xml", "string")

    // 데스크톱의 메뉴(Dock, 트레이)가 빈 목록에 쓰는 문장과 같다.
    assertEquals("No devices to connect to", english["widget_empty"])
    assertEquals("연결할 수 있는 장치가 없습니다", korean["widget_empty"])
  }

  @Test
  fun everyWidgetColourHasALightAndADarkValue() {
    val light = values("src/main/res/values/widget_colors.xml", "color")
    val dark = values("src/main/res/values-night/widget_colors.xml", "color")

    assertEquals(light.keys, dark.keys)
    // 글자는 모드마다 바탕과 반대쪽 밝기여야 읽힌다.
    assertTrue(light.getValue("widget_text_primary") != dark.getValue("widget_text_primary"))
    assertTrue(light.getValue("widget_surface") != dark.getValue("widget_surface"))
  }

  @Test
  fun theCornerUsesTheSystemRadiusWhereTheSystemHasOne() {
    val before = values("src/main/res/values/widget_dimens.xml", "dimen")
    val since12 = values("src/main/res/values-v31/widget_dimens.xml", "dimen")

    assertEquals("26dp", before["widget_radius"])
    assertEquals("@android:dimen/system_app_widget_background_radius", since12["widget_radius"])
  }

  @Test
  fun theCountedHeightsAreTheOnesTheLayoutsUse() {
    val dimens = values("src/main/res/values/widget_dimens.xml", "dimen").mapValues { it.value.removeSuffix("dp").toInt() }
    val chrome = listOf("widget_panel_top", "widget_header_height", "widget_body_top", "widget_panel_bottom")

    // 어긋나면 타일의 줄 수를 잘못 세어 맨 아래 타일이 잘려 보인다.
    assertEquals(WidgetPlans.TILE_HEIGHT_DP, dimens["widget_tile_height"])
    assertEquals(WidgetPlans.TILE_GAP_DP, dimens["widget_tile_gap"])
    assertEquals(WidgetPlans.PANEL_CHROME_DP, chrome.sumOf(dimens::getValue))
    assertEquals(WidgetPlans.STRIP_PADDING_DP, 2 * dimens.getValue("widget_side"))
  }

  @Test
  fun bothHeadersStartWhereTheTilesStart() {
    // 넓은 머리글의 표시도, 좁은 머리글의 상태 점도 타일의 왼쪽 끝(카드에서 12dp)에 맞춘다.
    val side = values("src/main/res/values/widget_dimens.xml", "dimen").getValue("widget_side")
    val views = elements(layout("widget_panel")).associateBy { it.getAttribute("android:id").removePrefix("@+id/") }
    for (id in listOf("widget_identity", "widget_status")) {
      val view = views.getValue(id)
      val header = view.parentNode as Element
      assertEquals(id, number(side), dp(header, "android:paddingStart") + dp(view, "android:paddingStart"))
    }
  }

  @Test
  fun everyTileStyleHasItsOwnLayoutThatCanGrow() {
    val layouts = TileStyle.values().associateWith(WidgetLooks::tileLayout)

    assertEquals(layouts.size, layouts.values.toSet().size)
    assertEquals(TILE_LAYOUTS.keys, layouts.keys)
    for ((style, name) in TILE_LAYOUTS) {
      val root = layout(name)
      val ids = elements(root).map { it.getAttribute("android:id") }
      // 높이는 내용에 맞추고, 가장 낮은 높이를 올려서 키운다. 높이를 못박아 두면 목록 서비스가 올린 높이가 듣지 않는다.
      assertEquals(name, "wrap_content", root.getAttribute("android:layout_height"))
      assertEquals(name, "@dimen/widget_tile_height", root.getAttribute("android:minHeight"))
      // 목록 서비스는 어느 모양에나 같은 id 로 그림, 이름, OS 이름을 넣는다.
      for (id in listOf("widget_tile", "widget_tile_os", "widget_tile_name", "widget_tile_os_name")) {
        assertTrue("$style $id", ids.contains("@+id/$id"))
      }
    }
  }

  @Test
  fun theHeightsALookIsChosenByAreTheOnesItsLayoutNeeds() {
    // 모양을 고를 때 세는 높이(WidgetTiles.metrics): 글자 크기는 레이아웃의 것이고, 글자를 따라 늘지 않는 높이는
    // 위아래 8dp 씩과 글 사이의 틈, 쌓는 타일은 거기에 OS 그림과 그 아래의 틈을 더한 것이다.
    val styles = document("src/main/res/values/widget_styles.xml").documentElement
    for ((style, name) in TILE_LAYOUTS) {
      val byId = elements(layout(name)).associateBy { it.getAttribute("android:id").removePrefix("@+id/") }
      val nameView = byId.getValue("widget_tile_name")
      val osView = byId.getValue("widget_tile_os_name")
      val metrics = WidgetTiles.metrics(style)
      val isStacked = layout(name).getAttribute("android:orientation") == "vertical"
      val picture = if (isStacked) attribute(styles, byId.getValue("widget_tile_os"), "android:layout_height") + dp(nameView, "android:layout_marginTop") else 0

      assertEquals("$style name", metrics.nameSp, attribute(styles, nameView, "android:textSize"))
      assertEquals("$style os", metrics.osSp, attribute(styles, osView, "android:textSize"))
      assertEquals("$style fixed", metrics.fixedDp, 2 * TILE_MIN_PADDING_DP + dp(osView, "android:layout_marginTop") + picture)
      assertEquals(style == TileStyle.STACKED, isStacked)
    }
  }

  @Test
  fun theGroundIsOpaqueAndTextReadsOnItInBothModes() {
    for (file in listOf("src/main/res/values/widget_colors.xml", "src/main/res/values-night/widget_colors.xml")) {
      val colours = values(file, "color")
      // 비치는 바탕이면 배경 화면에 따라 글자의 대비가 달라진다.
      for (ground in listOf("widget_surface", "widget_tile", "widget_accent_tint")) {
        assertTrue("$file $ground", colours.getValue(ground).startsWith("#FF"))
      }
      val pairs =
        listOf(
          "widget_text_primary" to "widget_surface",
          "widget_text_primary" to "widget_tile",
          "widget_text_secondary" to "widget_surface",
          "widget_text_secondary" to "widget_tile",
          "widget_accent" to "widget_accent_tint",
          "widget_warning" to "widget_surface",
          "widget_on_accent" to "widget_accent",
        )
      for ((text, ground) in pairs) {
        val ratio = contrast(colours.getValue(text), colours.getValue(ground))
        assertTrue("$file: $text on $ground is $ratio", ratio >= MIN_TEXT_CONTRAST)
      }
    }
  }

  @Test
  fun everyOsHasItsOwnPictureAndTheShortcutUsesTheSameOne() {
    val pictures =
      listOf("macos", "windows", "linux", "unknown").associateWith { os ->
        pathData(File("src/main/res/drawable/ic_widget_os_$os.xml").readText())
      }

    assertEquals(pictures.size, pictures.values.toSet().size)
    for ((os, paths) in pictures) {
      assertTrue(os, paths.isNotEmpty())
      // 앱 바로 가기의 그림은 옅은 원(첫 조각) 위에 같은 선을 놓은 것이다.
      val shortcut = pathData(File("src/main/res/drawable/ic_shortcut_os_$os.xml").readText())
      assertEquals(os, paths, shortcut.drop(1))
    }
  }

  @Test
  fun thePreviewIsBuiltFromTheSamePartsAsTheWidget() {
    val preview = File("src/main/res/layout/widget_preview.xml").readText()
    val tile = File("src/main/res/layout/widget_tile.xml").readText()

    // 미리 보기는 실제 타일을 그대로 쓰지 못한다(글을 따로 넣어야 한다). 같은 모양(styles)을 쓰는지만 본다.
    for (style in listOf("Widget.tailpilot.Tile", "Widget.tailpilot.Badge", "Widget.tailpilot.Text.Name", "Widget.tailpilot.Text.Secondary")) {
      assertTrue(style, preview.contains("@style/$style\""))
      assertTrue(style, tile.contains("@style/$style\""))
    }
  }

  private fun document(path: String) = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File(path))

  private fun layout(name: String): Element = document("src/main/res/layout/$name.xml").documentElement

  /** [root] 와 그 아래의 요소 전부. */
  private fun elements(root: Element): List<Element> {
    val all = root.getElementsByTagName("*")
    return listOf(root) + (0 until all.length).map(all::item).filterIsInstance<Element>()
  }

  private fun number(value: String): Int = value.removeSuffix("dp").removeSuffix("sp").toInt()

  /** 뷰에 적힌 치수. 없으면 0 이다. */
  private fun dp(view: Element, name: String): Int = view.getAttribute(name).takeIf { it.isNotEmpty() }?.let(::number) ?: 0

  /** 뷰에 적힌 값, 없으면 그 뷰의 style(과 이름으로 이어진 부모 style)에 적힌 값. */
  private fun attribute(styles: Element, view: Element, name: String): Int {
    view.getAttribute(name).takeIf { it.isNotEmpty() }?.let { return number(it) }
    var style = view.getAttribute("style").removePrefix("@style/")
    while (style.isNotEmpty()) {
      val items = elements(styles).filter { it.tagName == "style" && it.getAttribute("name") == style }.flatMap(::elements)
      items.firstOrNull { it.tagName == "item" && it.getAttribute("name") == name }?.let { return number(it.textContent) }
      style = style.substringBeforeLast('.', "")
    }
    throw AssertionError("$name is not set")
  }

  private fun pathData(vector: String): List<String> =
    Regex("""android:pathData="([^"]+)"""").findAll(vector).map { it.groupValues[1] }.toList()

  /** WCAG 의 대비: 두 색의 밝기(상대 휘도)의 비. 색은 `#AARRGGBB` 로 적혀 있다. */
  private fun contrast(first: String, second: String): Double {
    val (lighter, darker) = listOf(luminance(first), luminance(second)).sortedDescending()
    return (lighter + LUMINANCE_OFFSET) / (darker + LUMINANCE_OFFSET)
  }

  private fun luminance(colour: String): Double {
    val (red, green, blue) =
      colour.takeLast(RGB_DIGITS).chunked(2).map { channel ->
        val value = channel.toInt(HEX) / MAX_CHANNEL
        if (value <= LINEAR_LIMIT) value / LINEAR_DIVISOR else Math.pow((value + GAMMA_OFFSET) / GAMMA_DIVISOR, GAMMA)
      }
    return RED_WEIGHT * red + GREEN_WEIGHT * green + BLUE_WEIGHT * blue
  }

  private companion object {
    /** 타일의 모양마다의 레이아웃 파일. */
    val TILE_LAYOUTS =
      mapOf(
        TileStyle.FULL to "widget_tile",
        TileStyle.COMPACT to "widget_tile_compact",
        TileStyle.ROOMY to "widget_tile_roomy",
        TileStyle.GRAND to "widget_tile_grand",
        TileStyle.STACKED to "widget_tile_stacked",
      )

    /** 타일의 글 위아래에 남기는 가장 작은 여백. */
    const val TILE_MIN_PADDING_DP = 8

    /** 보통 크기의 글자에 WCAG AA 가 요구하는 대비. */
    const val MIN_TEXT_CONTRAST = 4.5

    // 상대 휘도의 정의(WCAG 2.x)에 나오는 수.
    const val RGB_DIGITS = 6
    const val HEX = 16
    const val MAX_CHANNEL = 255.0
    const val LINEAR_LIMIT = 0.04045
    const val LINEAR_DIVISOR = 12.92
    const val GAMMA_OFFSET = 0.055
    const val GAMMA_DIVISOR = 1.055
    const val GAMMA = 2.4
    const val RED_WEIGHT = 0.2126
    const val GREEN_WEIGHT = 0.7152
    const val BLUE_WEIGHT = 0.0722
    const val LUMINANCE_OFFSET = 0.05
  }
}
