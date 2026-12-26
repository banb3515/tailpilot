package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 머리글 아래의 높이를 보이는 줄들이 똑같이 나눠 갖는 규칙. 전에는 56dp 타일을 놓고 남은 높이를 모두 여백으로 돌려,
 * 장치가 둘뿐인 긴 위젯은 카드의 절반 가까이가 비었다. 장치가 다 들어가든 굴려 보든, 타일이 쌓이든 가로로 놓이든 같다.
 * 타일 아래에 띠로 남는 높이는 없다. 크기는 Galaxy 접는 휴대폰의 홈 화면에서 잰 내용의 크기(dp)다.
 */
class WidgetPlanFillTest {
  /** 줄 수, 열 수, 타일의 높이, 타일을 놓고 남는 높이. */
  private data class Fill(val rows: Int, val columns: Int, val tileHeightDp: Int, val slackDp: Int)

  private val connected = WidgetModels.header(TailscaleState.CONNECTED)

  private fun plan(width: Int, height: Int, devices: Int, fontScale: Float = 1f): PanelPlan {
    val size = WidgetSize(width, height)
    return WidgetPlans.panel(WidgetSizes.classOf(size), size, devices, connected, showsStamp = false, fontScale)
  }

  private fun fill(width: Int, height: Int, devices: Int, fontScale: Float = 1f): Fill =
    plan(width, height, devices, fontScale).let { Fill(it.rows, it.columns, it.tileHeightDp, it.slackDp) }

  /** 장치 1, 2, 3, 4, 5, 8대일 때의 값을 차례로 견준다. */
  private fun assertFills(width: Int, height: Int, vararg expected: Fill) {
    assertEquals(COUNTS.size, expected.size)
    for ((devices, want) in COUNTS.zip(expected)) {
      assertEquals("${width}x$height with $devices", want, fill(width, height, devices))
    }
  }

  @Test
  fun theCoverScreenThreeByTwoChangesByAFewDpOnly() {
    // 전에는 56dp 타일 둘과 남는 7dp 였다. 이제 타일이 3dp 씩 높아지고 1dp 가 남는다. 굴려 보는 목록도 같다.
    val twoRows = Fill(rows = 2, columns = 1, tileHeightDp = 59, slackDp = 1)
    assertFills(231, 187, Fill(1, 1, 125, 0), twoRows, twoRows, twoRows, twoRows, twoRows)
  }

  @Test
  fun theUnfoldedFourByTwoGivesItsOneRowTheWholeBody() {
    // 전에는 56dp 타일 한 줄 아래로 31dp 가 비었다. 장치가 셋 이상이라 굴려 보는 목록도 그 한 줄이 83dp 를 다 쓴다.
    val twoColumns = Fill(rows = 1, columns = 2, tileHeightDp = 83, slackDp = 0)
    for ((width, height) in listOf(382 to 145, 277 to 145)) {
      assertFills(width, height, Fill(1, 1, 83, 0), twoColumns, twoColumns, twoColumns, twoColumns, twoColumns)
    }
  }

  @Test
  fun theUnfoldedFourByThreeSplitsItsFreeHeightBetweenTwoRows() {
    // 장치가 다섯 이상이면 굴려 보지만 보이는 두 줄은 같다. 전에는 56dp 두 줄 아래로 54dp 가 비었다.
    val twoByTwo = Fill(rows = 2, columns = 2, tileHeightDp = 81, slackDp = 0)
    for ((width, height) in listOf(382 to 230, 277 to 230)) {
      assertFills(width, height, Fill(1, 1, 168, 0), Fill(2, 1, 81, 0), twoByTwo, twoByTwo, twoByTwo, twoByTwo)
    }
  }

  @Test
  fun theUnfoldedFourByFourFillsWithAsManyRowsAsThereAreDevices() {
    // 전에는 장치 둘이 위에 붙고 그 아래 141dp(카드의 45%)가 비었다.
    assertFills(
      382,
      315,
      Fill(1, 1, 253, 0),
      Fill(2, 1, 123, 1),
      Fill(3, 1, 80, 1),
      Fill(4, 1, 58, 3),
      Fill(3, 2, 80, 1),
      Fill(4, 2, 58, 3),
    )
    // 네 줄 두 열에 여덟까지 들어간다. 아홉부터는 굴려 보고, 보이는 네 줄은 그대로다.
    assertEquals(Fill(4, 2, 58, 3), fill(382, 315, devices = 9))
  }

  @Test
  fun theRotatedUnfoldedSizesFillTheSameWay() {
    // 전에는 굴려 보는 한 줄 아래로 44dp 가 비었다.
    val oneRow = Fill(rows = 1, columns = 2, tileHeightDp = 96, slackDp = 0)
    assertFills(387, 158, Fill(1, 1, 96, 0), oneRow, oneRow, oneRow, oneRow, oneRow)
    assertFills(
      387,
      250,
      Fill(1, 1, 188, 0),
      Fill(2, 1, 91, 0),
      Fill(3, 1, 58, 2),
      Fill(2, 2, 91, 0),
      Fill(3, 2, 58, 2),
      // 세 줄 두 열에 여섯까지 들어간다. 여덟은 굴려 보고, 보이는 세 줄은 여섯일 때와 같다.
      Fill(3, 2, 58, 2),
    )
  }

  @Test
  fun aNarrowWidgetStretchesItsOneVisibleRowWhetherItScrollsOrNot() {
    val oneRow = Fill(rows = 1, columns = 1, tileHeightDp = 83, slackDp = 0)
    assertFills(171, 145, oneRow, oneRow, oneRow, oneRow, oneRow, oneRow)
  }

  @Test
  fun aTileTooLowToBeStackedStillTakesAllTheHeightThereIs() {
    // 가로로 놓는 타일에도 상한이 없다. 전에는 128dp 에서 멈추고 나머지가 타일 아래에 띠로 남았다.
    assertEquals(Fill(2, 1, 128, 0), fill(382, 324, devices = 2))
    assertEquals(Fill(2, 1, 130, 1), fill(382, 329, devices = 2))
    // 좁은 위젯의 타일은 이름이 두 줄이 될 수 있어야 쌓는다(160dp 부터). 그보다 낮으면 가로 타일인 채로 다 쓴다.
    // 전에는 타일 아래로 차례로 60dp, 51dp, 18dp 가 비었다(카드의 아래 여백 12dp 포함).
    assertEquals(Fill(2, 1, 156, 0), fill(231, 380, devices = 2))
    assertEquals(Fill(3, 1, 143, 2), fill(231, 505, devices = 3))
    assertEquals(Fill(1, 1, 140, 0), fill(231, 202, devices = 1))
    for ((width, height, devices) in listOf(Triple(231, 380, 2), Triple(231, 505, 3), Triple(231, 202, 1))) {
      assertEquals("${width}x$height", TileStyle.ROOMY, plan(width, height, devices).look.style)
    }
  }

  @Test
  fun aTileTallEnoughToBeStackedTakesAllTheHeightToo() {
    // 그림 아래에 이름과 OS 이름을 가운데로 쌓는 타일. 장치가 하나뿐인 긴 위젯이 그렇다.
    for (height in listOf(230, 315, 420, 600)) {
      val lone = plan(382, height, devices = 1)
      assertEquals("height $height", Fill(1, 1, height - WidgetPlans.PANEL_CHROME_DP, 0), Fill(lone.rows, lone.columns, lone.tileHeightDp, lone.slackDp))
      assertEquals("height $height", TileStyle.STACKED, lone.look.style)
    }
    // 장치가 여럿이어도 같다. 넓은 타일은 이름을 한 줄로 두면 131dp 부터 쌓을 수 있다.
    assertEquals(Fill(2, 1, 131, 1), fill(382, 331, devices = 2))
    assertEquals(Fill(2, 1, 228, 1), fill(382, 525, devices = 2))
    assertEquals(TileStyle.STACKED, plan(382, 525, devices = 2).look.style)
    assertEquals(Fill(2, 1, 161, 0), fill(231, 390, devices = 2))
  }

  @Test
  fun theFontScaleNeverChangesAHeight() {
    // 높이는 크기와 장치 수로만 정한다. 글자를 키우면 그 높이에 보일 것이 달라질 뿐이다([WidgetTiles.look]).
    // 전에는 3칸 너비의 장치 하나가 글자 1.3배에서 쌓지 못해 128dp 에서 멈추고 그 아래로 44dp 가 비었다.
    assertEquals(Fill(1, 1, 168, 0), fill(277, 230, devices = 1, fontScale = 1.3f))
    for ((width, height) in MEASURED) {
      for (devices in COUNTS) {
        for (fontScale in listOf(0.85f, 1.15f, 1.3f, 1.5f, 2f)) {
          val label = "${width}x$height with $devices at $fontScale"
          assertEquals(label, fill(width, height, devices), fill(width, height, devices, fontScale))
        }
      }
    }
  }

  @Test
  fun theHeightsAlwaysAddUpToTheBodyAndNoBandIsLeftUnderTheTiles() {
    for (width in listOf(145, 171, 231, 277, 317, 382, 403)) {
      for (height in 120..640 step 5) {
        for (devices in (1..12) + 40) {
          for (fontScale in listOf(1f, 1.3f)) {
            val plan = plan(width, height, devices, fontScale)
            val label = "${width}x$height with $devices at $fontScale"
            val used = plan.rows * plan.tileHeightDp + (plan.rows - 1) * WidgetPlans.TILE_GAP_DP
            assertEquals(label, height - WidgetPlans.PANEL_CHROME_DP, used + plan.slackDp)
            assertTrue(label, plan.tileHeightDp >= WidgetPlans.TILE_HEIGHT_DP)
            // 남는 것은 줄 수로 나누고 남은 나머지뿐이다. 한 줄에 1dp 도 더 줄 수 없는 만큼이다.
            assertTrue(label, plan.slackDp in 0 until plan.rows)
            assertTrue(label, plan.topSlackDp in 0..plan.slackDp)
          }
        }
      }
    }
  }

  @Test
  fun theRemainderIsSplitInHalfAboveAndBelowTheList() {
    // 줄 수로 나누고 남은 높이는 반씩 나눠 목록의 위아래 여백이 된다. 홀수면 아래가 1dp 를 더 받는다.
    assertEquals(Fill(2, 1, 123, 1), fill(382, 315, devices = 2))
    assertEquals(0, plan(382, 315, devices = 2).topSlackDp)
    assertEquals(Fill(3, 1, 58, 2), fill(387, 250, devices = 3))
    assertEquals(1, plan(387, 250, devices = 3).topSlackDp)
    assertEquals(Fill(4, 1, 58, 3), fill(382, 315, devices = 4))
    assertEquals(1, plan(382, 315, devices = 4).topSlackDp)
    // 위쪽 몫에는 상한(8dp)이 있다. 그보다 많이 주면 머리글과 타일이 따로 떨어져 보인다.
    assertEquals(8, WidgetPlans.MAX_TOP_SLACK_DP)
    assertEquals(7, plan(382, 315, devices = 4).copy(slackDp = 15).topSlackDp)
    assertEquals(8, plan(382, 315, devices = 4).copy(slackDp = 16).topSlackDp)
    assertEquals(8, plan(382, 315, devices = 4).copy(slackDp = 40).topSlackDp)
  }

  @Test
  fun stretchingNeverChangesHowManyRowsAndColumnsAreVisible() {
    // 줄 수와 열 수, 굴릴지는 전과 같이 56dp 타일로 센다. 타일을 키운다고 보이는 장치가 줄거나 밀려나지 않는다.
    for (width in listOf(171, 231, 277, 317, 382)) {
      for (height in 120..640) {
        val body = height - WidgetPlans.PANEL_CHROME_DP
        val wholeRows = (body + WidgetPlans.TILE_GAP_DP) / (WidgetPlans.TILE_HEIGHT_DP + WidgetPlans.TILE_GAP_DP)
        for (devices in (1..12) + 40) {
          val plan = plan(width, height, devices)
          val label = "${width}x$height with $devices"
          val columns = if (width >= WidgetSizes.WIDE_MIN_WIDTH_DP && devices > wholeRows) 2 else 1
          val neededRows = (devices + columns - 1) / columns

          assertEquals(label, columns, plan.columns)
          assertEquals(label, minOf(neededRows, wholeRows), plan.rows)
        }
      }
    }
  }

  @Test
  fun aListThatScrollsShowsWholeEqualRowsThatFillTheBody() {
    // 장치가 다 들어가지 않아도 보이는 줄들이 머리글 아래를 다 쓴다. 전에는 56dp 타일을 놓고 남는 높이를 여백으로 돌렸다.
    for (width in listOf(171, 317, 382)) {
      for (height in 120..640 step 5) {
        val plan = plan(width, height, devices = 40)
        val body = height - WidgetPlans.PANEL_CHROME_DP
        val rows = (body + WidgetPlans.TILE_GAP_DP) / (WidgetPlans.TILE_HEIGHT_DP + WidgetPlans.TILE_GAP_DP)
        val gaps = (rows - 1) * WidgetPlans.TILE_GAP_DP
        val label = "${width}x$height"

        assertEquals(label, rows, plan.rows)
        assertEquals(label, (body - gaps) / rows, plan.tileHeightDp)
        assertEquals(label, (body - gaps) % rows, plan.slackDp)
        // 한 줄을 더 놓을 높이는 없다. 있으면 그 줄도 온전히 보여야 했다.
        assertTrue(label, plan.tileHeightDp < 2 * WidgetPlans.TILE_HEIGHT_DP + WidgetPlans.TILE_GAP_DP)
      }
    }
  }

  @Test
  fun whatFitsIsDecidedByTheWholeFiftySixDpRows() {
    assertEquals(1, plan(382, 230, devices = 2).columns)
    assertEquals(2, plan(382, 230, devices = 3).columns)
    assertEquals(Fill(2, 2, 81, 0), fill(382, 230, devices = 4))
    // 다섯째 장치는 굴려야 보인다. 보이는 두 줄은 넷일 때와 같다.
    assertEquals(Fill(2, 2, 81, 0), fill(382, 230, devices = 5))
  }

  private companion object {
    val COUNTS = listOf(1, 2, 3, 4, 5, 8)

    /** 휴대폰의 홈 화면에서 잰 내용의 크기(dp). */
    val MEASURED = listOf(231 to 187, 382 to 145, 382 to 230, 382 to 315, 387 to 158, 387 to 250, 277 to 145, 171 to 145, 277 to 230)
  }
}
