package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 높아진 타일에 무엇을 얼마나 크게 보일지 정하는 규칙. 높기만 하고 내용이 그대로면 작은 타일에 빈 자리를 두른 것처럼 보인다.
 * 그래서 타일이 높아지면 OS 그림과 이름을 키우고, 반 너비의 타일에도 OS 이름을 적는다. 굴려 보는 목록의 타일도 같은 규칙을
 * 따른다. 크기는 Galaxy 접는 휴대폰의 홈 화면에서 잰 내용의 크기(dp)다.
 */
class WidgetTileLookTest {
  private val connected = WidgetModels.header(TailscaleState.CONNECTED)

  private fun look(width: Int, height: Int, devices: Int, fontScale: Float = 1f): TileLook {
    val size = WidgetSize(width, height)
    return WidgetPlans.panel(WidgetSizes.classOf(size), size, devices, connected, showsStamp = false, fontScale).look
  }

  private fun full(height: Int) = TileLook(TileStyle.FULL, nameLines = 1, heightDp = height, showsOs = true)

  private fun compact(height: Int, lines: Int = 2, showsOs: Boolean = false) =
    TileLook(TileStyle.COMPACT, lines, height, showsOs)

  private fun roomy(height: Int) = TileLook(TileStyle.ROOMY, nameLines = 2, heightDp = height, showsOs = true)

  private fun grand(height: Int) = TileLook(TileStyle.GRAND, nameLines = 2, heightDp = height, showsOs = true)

  private fun stacked(height: Int, lines: Int = 2) = TileLook(TileStyle.STACKED, lines, height, showsOs = true)

  /** 장치 1, 2, 3, 4, 5, 8대일 때의 모양을 차례로 견준다. */
  private fun assertLooks(width: Int, height: Int, fontScale: Float, vararg expected: TileLook) {
    val counts = listOf(1, 2, 3, 4, 5, 8)
    assertEquals(counts.size, expected.size)
    for ((devices, want) in counts.zip(expected)) {
      assertEquals("${width}x$height with $devices at $fontScale", want, look(width, height, devices, fontScale))
    }
  }

  @Test
  fun theUnfoldedFourByTwoShowsTheOsLineInItsHalfWidthTiles() {
    // 전에는 반 너비의 타일이 이름만 보였다. 83dp 로 높아진 타일에는 이름 두 줄과 OS 이름이 다 들어간다.
    // 장치가 셋 이상이라 굴려 보는 목록의 타일도 같은 높이, 같은 모양이다.
    assertLooks(382, 145, 1f, roomy(83), roomy(83), roomy(83), roomy(83), roomy(83), roomy(83))
    // 회전한 화면(387x158)의 96dp 타일도 같다.
    assertLooks(387, 158, 1f, roomy(96), roomy(96), roomy(96), roomy(96), roomy(96), roomy(96))
  }

  @Test
  fun aHalfWidthTileTooNarrowForTheBiggerPictureKeepsTheSmallOneAndAddsTheOsLine() {
    // 3칸 너비(277dp)의 반은 123dp 다. 큰 그림을 넣으면 이름이 들어갈 너비가 남지 않는다.
    val narrow = compact(83, showsOs = true)
    assertLooks(277, 145, 1f, roomy(83), narrow, narrow, narrow, narrow, narrow)
    assertLooks(171, 145, 1f, narrow, narrow, narrow, narrow, narrow, narrow)
    val lower = compact(81, showsOs = true)
    assertLooks(277, 230, 1f, stacked(168), roomy(81), lower, lower, lower, lower)
  }

  @Test
  fun theUnfoldedFourByThreeAndFourByFourGrowTheirTilesWithTheHeight() {
    assertLooks(382, 230, 1f, stacked(168), roomy(81), roomy(81), roomy(81), roomy(81), roomy(81))
    // 58dp 타일은 56dp 타일과 같은 모양이다: 한 열이면 넓은 타일, 두 열이면 이름만.
    assertLooks(382, 315, 1f, stacked(253), grand(123), roomy(80), full(58), roomy(80), compact(58))
    assertLooks(387, 250, 1f, stacked(188), roomy(91), full(58), roomy(91), compact(58), compact(58))
  }

  @Test
  fun theCoverScreenThreeByTwoLooksAsBeforeWithTwoDevices() {
    // 좁은 위젯의 장치 하나는 125dp 타일이 된다. 쌓기에는 낮고, 큰 타일을 쓰기에는 좁다.
    assertLooks(231, 187, 1f, roomy(125), compact(59), compact(59), compact(59), compact(59), compact(59))
  }

  @Test
  fun largeTextGetsItsSecondLineBackOnceTheTileIsTallEnough() {
    // 56~59dp 타일에서는 전과 같이 이름만 한 줄이다. 높아진 타일에는 그 글자 크기로 들어가는 만큼 보인다.
    val low = compact(58, lines = 1)
    assertLooks(382, 145, 1.3f, full(83), compact(83), compact(83), compact(83), compact(83), compact(83))
    assertLooks(382, 230, 1.3f, stacked(168, lines = 1), full(81), compact(81), compact(81), compact(81), compact(81))
    assertLooks(382, 315, 1.3f, stacked(253), grand(123), full(80), low, compact(80), low)
    val cover = compact(59, lines = 1)
    assertLooks(231, 187, 1.3f, compact(125, showsOs = true), cover, cover, cover, cover, cover)
    val rotated = compact(96, showsOs = true)
    assertLooks(387, 158, 1.3f, full(96), rotated, rotated, rotated, rotated, rotated)
    assertLooks(387, 250, 1.3f, stacked(188), full(91), low, compact(91, showsOs = true), low, low)
    assertLooks(277, 145, 1.3f, full(83), compact(83), compact(83), compact(83), compact(83), compact(83))
    assertLooks(171, 145, 1.3f, compact(83), compact(83), compact(83), compact(83), compact(83), compact(83))
    // 장치 하나의 168dp 에는 이 글자 크기로 석 줄을 쌓을 수 없다. 가로 타일인 채로 그 높이를 다 쓴다.
    assertLooks(277, 230, 1.3f, roomy(168), full(81), compact(81), compact(81), compact(81), compact(81))
  }

  @Test
  fun aTileTooLowToBeStackedKeepsItsRowFormHoweverTallItIs() {
    // 가로로 놓는 타일에는 높이의 상한이 없다. 쌓을 수 없는 타일은 가로 타일인 채로 높아지고, 그림과 글은 타일의
    // 가운데 높이에 온다. 좁은 위젯(타일 너비 207dp)의 장치 둘, 셋이 그렇다.
    assertEquals(roomy(156), look(231, 380, devices = 2))
    assertEquals(roomy(143), look(231, 505, devices = 3))
    // 글자가 크면 넉넉한 타일에 드는 너비가 안 된다. 작은 그림의 타일에 이름 두 줄과 OS 이름을 적는다.
    assertEquals(compact(156, showsOs = true), look(231, 380, devices = 2, fontScale = 1.3f))
    // 넓은 타일은 쌓을 수 있는 높이(이름 한 줄로 131dp) 바로 아래까지 큰 타일이다.
    assertEquals(grand(130), look(382, 329, devices = 2))
    // 모양을 고르는 규칙은 높이를 어디서도 자르지 않는다. 쌓지 못하는 가장 높은 타일까지 같은 모양이 이어진다.
    for (height in 129..159) {
      assertEquals("height $height", roomy(height), WidgetTiles.look(207, height, isHalfWidth = true, fontScale = 1f))
      assertEquals("height $height", compact(height, showsOs = true), WidgetTiles.look(147, height, isHalfWidth = true, fontScale = 1f))
    }
    for (height in 129..182) {
      assertEquals("height $height", roomy(height), WidgetTiles.look(253, height, isHalfWidth = false, fontScale = 1.3f))
    }
  }

  @Test
  fun aFontScaleThatIsNotAUsableNumberCountsAsOne() {
    // 유한한 양수가 아닌 글자 배율은 1 로 본다. 전에는 숫자가 아닌 값(NaN)에서 높이를 세다가 예외가 났다.
    val broken = listOf(Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, 0f, -1f, -0f)
    // 쓸 수 있는 값은 그대로 쓴다. 글자를 줄여 쓰는 설정(1 미만)도 그대로다.
    for (fontScale in listOf(0.85f, 1f, 1.3f, 2f)) assertEquals(fontScale, WidgetPlans.usableFontScale(fontScale), 0f)
    for (fontScale in broken) {
      val label = "font $fontScale"
      assertEquals(label, WidgetPlans.DEFAULT_FONT_SCALE, WidgetPlans.usableFontScale(fontScale), 0f)
      for (style in TileStyle.values()) {
        for (lines in 1..2) {
          val metrics = WidgetTiles.metrics(style)
          assertEquals("$label $style", metrics.minHeightDp(lines, 1f), metrics.minHeightDp(lines, fontScale), 0f)
        }
      }
      for (width in listOf(121, 176, 207, 358)) {
        for (height in 56..300 step 3) {
          val isHalfWidth = width < 250
          val size = "$label ${width}x$height"
          assertEquals(size, WidgetTiles.look(width, height, isHalfWidth, 1f), WidgetTiles.look(width, height, isHalfWidth, fontScale))
          assertEquals(size, WidgetTiles.stackedLines(width, height, 1f), WidgetTiles.stackedLines(width, height, fontScale))
        }
      }
    }
  }

  @Test
  fun aFontScaleBelowOneIsCountedAsOne() {
    // 글자를 줄여 쓰는 설정(1 미만)에서는 글 줄을 줄이지 않은 것으로 센다. 줄인 만큼 더 넣으면 넉넉한 타일의 경계가
    // 80dp 에서 71dp(0.85배)로 내려가는 식으로, 같은 크기의 위젯이 글자 설정에 따라 다른 모양이 된다.
    for (fontScale in listOf(0.5f, 0.85f, 0.99f)) {
      val label = "font $fontScale"
      assertEquals(label, WidgetPlans.DEFAULT_FONT_SCALE, WidgetTiles.textScale(fontScale), 0f)
      for (style in TileStyle.values()) {
        for (lines in 1..2) {
          val metrics = WidgetTiles.metrics(style)
          assertEquals("$label $style", metrics.minHeightDp(lines, 1f), metrics.minHeightDp(lines, fontScale), 0f)
        }
      }
      for (width in listOf(121, 176, 207, 253, 358)) {
        for (height in 56..300) {
          val isHalfWidth = width < 250
          val size = "$label ${width}x$height"
          assertEquals(size, WidgetTiles.look(width, height, isHalfWidth, 1f), WidgetTiles.look(width, height, isHalfWidth, fontScale))
          assertEquals(size, WidgetTiles.stackedLines(width, height, 1f), WidgetTiles.stackedLines(width, height, fontScale))
        }
      }
    }
    // 경계는 글자 1배일 때의 자리 그대로다. 반 너비의 타일(176dp)은 0.85배에서도 80dp 부터 넉넉한 타일이다.
    assertEquals(compact(79, showsOs = true), WidgetTiles.look(176, 79, isHalfWidth = true, fontScale = 0.85f))
    assertEquals(roomy(80), WidgetTiles.look(176, 80, isHalfWidth = true, fontScale = 0.85f))
  }

  @Test
  fun aBrokenFontScaleGivesTheSamePlanAsTheDefaultOne() {
    // 머리글의 앱 이름, 안내의 작은 글, 줄 수와 타일까지 글자 배율 1 일 때와 같아야 한다.
    val off = WidgetModels.header(TailscaleState.OFF)
    for (fontScale in listOf(Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, 0f, -1f)) {
      for ((width, height) in listOf(382 to 315, 382 to 145, 231 to 187, 171 to 145)) {
        val size = WidgetSize(width, height)
        val sizeClass = WidgetSizes.classOf(size)
        for (devices in listOf(0, 1, 2, 5)) {
          for (header in listOf(connected, off)) {
            val label = "font $fontScale ${width}x$height with $devices"
            val expected = WidgetPlans.panel(sizeClass, size, devices, header, showsStamp = false, fontScale = 1f)
            assertEquals(label, expected, WidgetPlans.panel(sizeClass, size, devices, header, showsStamp = false, fontScale))
          }
        }
      }
    }
  }

  @Test
  fun aFiftySixDpTileLooksExactlyAsItDidBeforeTilesCouldGrow() {
    for (fontScale in listOf(0.85f, 1f, 1.15f, 1.16f, 1.3f, 1.5f, 2f)) {
      val isLargeText = fontScale > WidgetPlans.ROOMY_FONT_SCALE
      val label = "font $fontScale"
      val wide = WidgetTiles.look(widthDp = 358, heightDp = 56, isHalfWidth = false, fontScale)
      val half = WidgetTiles.look(widthDp = 176, heightDp = 56, isHalfWidth = true, fontScale)

      assertEquals(label, if (isLargeText) compact(56, lines = 1) else full(56), wide)
      assertEquals(label, compact(56, lines = if (isLargeText) 1 else 2), half)
    }
  }

  @Test
  fun aTileIsStackedOnlyWhenItsLinesFitUnderThePicture() {
    val wide = { height: Int, fontScale: Float -> WidgetTiles.look(358, height, isHalfWidth = false, fontScale) }

    // 그림 56dp, 이름 두 줄, OS 이름, 그 사이의 틈과 위아래 여백이 160dp 에 들어간다.
    assertEquals(stacked(160), wide(160, 1f))
    // 그보다 낮아도 타일이 넓으면 이름을 한 줄로 두고 쌓는다. 넓은 타일에서는 긴 이름도 한 줄에 들어간다.
    assertEquals(stacked(159, lines = 1), wide(159, 1f))
    assertEquals(stacked(131, lines = 1), wide(131, 1f))
    assertEquals(grand(130), wide(130, 1f))
    // 좁은 타일은 이름이 두 줄이 될 수 있어야 한다. 두 줄이 들어가지 않으면 쌓지 않는다.
    assertEquals(roomy(159), WidgetTiles.look(207, 159, isHalfWidth = true, fontScale = 1f))
    assertEquals(stacked(160), WidgetTiles.look(121, 160, isHalfWidth = true, fontScale = 1f))
    // 글자를 키우면 글 줄만큼 더 높아야 한다. 그림과 여백은 그대로다.
    assertEquals(stacked(183), wide(183, 1.3f))
    assertEquals(stacked(182, lines = 1), wide(182, 1.3f))
  }

  @Test
  fun everyLookFitsItsLinesIntoItsHeight() {
    // 고른 모양의 글 줄(이름 [TileLook.nameLines] 줄과 OS 이름)이 그 높이에 들어가야 한다. 넘치면 타일이 혼자 자라서
    // 같은 줄의 타일과 높이가 어긋나고 맨 아래 줄이 잘린다. 56dp 타일의 기본 모양은 전부터 들어가던 것이라 여기서 보지 않는다.
    for (width in listOf(121, 147, 176, 207, 253, 293, 358)) {
      for (height in 56..300) {
        for (fontScale in listOf(1f, 1.15f, 1.3f, 1.5f, 2f)) {
          val look = WidgetTiles.look(width, height, isHalfWidth = width < 250, fontScale)
          val label = "${width}x$height at $fontScale -> $look"
          assertEquals(label, height, look.heightDp)
          assertTrue(label, look.nameLines in 1..2)
          val grown = look.style in listOf(TileStyle.ROOMY, TileStyle.GRAND, TileStyle.STACKED)
          val threeLines = look.style == TileStyle.COMPACT && look.showsOs
          if (grown || threeLines) {
            assertTrue(label, height >= WidgetTiles.metrics(look.style).minHeightDp(look.nameLines, fontScale))
          }
          if (look.style == TileStyle.COMPACT && !look.showsOs && look.nameLines == 2) {
            assertFalse(label, height * WidgetPlans.ROOMY_FONT_SCALE < WidgetPlans.TILE_HEIGHT_DP * fontScale)
          }
        }
      }
    }
  }
}
