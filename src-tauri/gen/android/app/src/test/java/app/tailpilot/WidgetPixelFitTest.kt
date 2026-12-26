package app.tailpilot

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element

/**
 * dp 로 센 짜임을 화면의 점(px)으로 옮겨도 보이는 타일이 목록에 꼭 들어가는지 본다. 시스템은 치수(머리글, 여백, 타일 사이)를
 * 하나씩 따로 반올림하므로, 밀도가 정수가 아닌 화면에서는 dp 로 맞던 합이 px 로는 1~2px 어긋난다. 전에는 마지막 타일이 그만큼
 * 목록을 넘어, 굴릴 것이 없는 목록이 그만큼 굴러갔다(밀도 2.625 에서 굴리지 않는 경우의 절반쯤).
 *
 * 여기서는 시스템이 하는 반올림을 그대로 흉내 내고, 아래 여백은 실제 셈([WidgetPlans.bodyPadding])으로 얻는다.
 */
class WidgetPixelFitTest {
  private val connected = WidgetModels.header(TailscaleState.CONNECTED)

  /** `res/values/widget_dimens.xml` 의 치수(dp). 레이아웃이 쓰는 값이다. */
  private val dimens: Map<String, Int> =
    DocumentBuilderFactory.newInstance()
      .newDocumentBuilder()
      .parse(File("src/main/res/values/widget_dimens.xml"))
      .documentElement
      .let { root -> (0 until root.childNodes.length).map(root.childNodes::item) }
      .filterIsInstance<Element>()
      .filter { it.tagName == "dimen" && it.textContent.endsWith("dp") }
      .associate { it.getAttribute("name") to it.textContent.removeSuffix("dp").toInt() }

  /** `Resources.getDimensionPixelSize`: 반올림한다. 레이아웃의 높이와 여백, `ListView` 의 타일 사이가 이렇게 옮겨진다. */
  private fun rounded(name: String, density: Float): Int = (dimens.getValue(name) * density + 0.5f).toInt()

  /** `Resources.getDimensionPixelOffset`: 버린다. `GridView` 의 줄 사이가 이렇게 옮겨진다. */
  private fun truncated(name: String, density: Float): Int = (dimens.getValue(name) * density).toInt()

  private fun pixels(density: Float) =
    PanelPixels(
      density = density,
      headPx = rounded("widget_panel_top", density) + rounded("widget_header_height", density),
      bodyTopPx = rounded("widget_body_top", density),
      listGapPx = rounded("widget_tile_gap", density),
      gridGapPx = truncated("widget_tile_gap", density),
    )

  private fun plan(size: WidgetSize, devices: Int): PanelPlan =
    WidgetPlans.panel(WidgetSizes.classOf(size), size, devices, connected, showsStamp = false, fontScale = 1f)

  /** 목록의 높이에서 보이는 타일과 그 사이를 뺀 것(px). 음수면 마지막 타일이 목록을 넘는다. */
  private fun roomLeft(plan: PanelPlan, size: WidgetSize, density: Float, cardPx: Int): Int {
    val pixels = pixels(density)
    val padding = WidgetPlans.bodyPadding(plan, size, pixels)
    val gapPx = gapPx(plan, pixels)
    val tilesPx = plan.rows * WidgetPlans.tilePx(plan.tileHeightDp, density) + (plan.rows - 1) * gapPx
    return cardPx - pixels.headPx - padding.topPx - padding.bottomPx - tilesPx
  }

  private fun gapPx(plan: PanelPlan, pixels: PanelPixels): Int = if (plan.columns == 2) pixels.gridGapPx else pixels.listGapPx

  /**
   * 내용의 높이가 [heightDp] 로 세어지는 카드의 높이들(px). 확인용 그림이 쓰는 둘(그대로 그릴 때와, 홈 화면이 0.8배로
   * 줄여 그려 1.25배로 키울 때)과, 홈 화면이 준 px 를 dp 로 반올림해 [heightDp] 가 되는 모든 px 다.
   */
  private fun cardHeights(heightDp: Int, density: Float): Set<Int> {
    val asDrawn = (heightDp * density).roundToInt()
    val shrunk = ((heightDp / SHRINK_RATIO * density).roundToInt() / (1f / SHRINK_RATIO)).toInt()
    val lowest = ceil((heightDp - 0.5f) * density).toInt()
    val highest = ceil((heightDp + 0.5f) * density).toInt() - 1
    return (lowest..highest).toSet() + asDrawn + shrunk
  }

  @Test
  fun theUsersFourByTwoNoLongerOverrunsItsListByOnePixel() {
    // 밀도 2.625 의 펼친 화면 4x2 칸(382x145dp). 홈 화면이 0.8배로 줄여 그리면 카드는 380px 이다. 타일은 217px(83dp)인데
    // 전에는 목록이 216px 이었다: 380 − 머리글 121(16 + 105) − 위 여백 11 − 아래 여백 32.
    val size = WidgetSize(382, 145)
    val density = 2.625f
    val plan = plan(size, devices = 2)

    assertEquals(217, WidgetPlans.tilePx(plan.tileHeightDp, density))
    assertEquals(BodyPadding(topPx = 11, bottomPx = 30), WidgetPlans.bodyPadding(plan, size, pixels(density)))
    assertEquals(1, roomLeft(plan, size, density, cardPx = 380))
    assertEquals(2, roomLeft(plan, size, density, cardPx = 381))
  }

  @Test
  fun atWholeDensitiesTheBandUnderTheTilesStaysTheTwelveDpOfTheCard() {
    // 밀도 2 에서는 어긋날 것이 없다. 타일 아래에 보이는 높이는 카드의 아래 여백 12dp(24px) 그대로이고, 그 가운데
    // 1px 만 목록이 가져간다(크기를 dp 로 반올림하며 잃을 수 있는 몫).
    val size = WidgetSize(382, 145)
    val plan = plan(size, devices = 2)
    val padding = WidgetPlans.bodyPadding(plan, size, pixels(2f))

    assertEquals(BodyPadding(topPx = 8, bottomPx = 23), padding)
    assertEquals(1, roomLeft(plan, size, 2f, cardPx = 290))
  }

  @Test
  fun theUpperHalfOfTheRemainderGoesAboveTheListInPixels() {
    // 4x4 칸에 장치 넷: 58dp 타일 넷을 놓고 3dp 가 남는다. 위로 1dp 가 가고(기본 4dp 와 더해 밀도 2 에서 10px),
    // 아래는 카드의 나머지다: 629 − 머리글 92 − 위 10 − 타일과 그 사이 500 = 27px(12dp 와 남은 2dp 에서 0.5dp 를 뺀 것).
    val size = WidgetSize(382, 315)
    val plan = plan(size, devices = 4)

    assertEquals(3, plan.slackDp)
    assertEquals(BodyPadding(topPx = 10, bottomPx = 27), WidgetPlans.bodyPadding(plan, size, pixels(2f)))
    // 밀도 2.625 에서는 위가 11 + 2 = 13px 이다(1dp 는 2.625px 인데 소수는 버린다).
    assertEquals(13, WidgetPlans.bodyPadding(plan, size, pixels(2.625f)).topPx)
  }

  @Test
  fun theVisibleTilesNeverOverrunTheListAtAnyDensity() {
    forEveryCase { label, plan, size, density, cardPx ->
      assertTrue("$label overruns by ${-roomLeft(plan, size, density, cardPx)}px", roomLeft(plan, size, density, cardPx) >= 0)
    }
  }

  @Test
  fun aScrollingListNeverShowsAPartOfTheNextRow() {
    // 목록에 남는 높이는 타일 사이(6dp)보다 작아야 한다. 그보다 크면 굴려 보는 목록에서 다음 줄의 머리가 잘려 보인다.
    forEveryCase { label, plan, size, density, cardPx ->
      val room = roomLeft(plan, size, density, cardPx)
      assertTrue("$label leaves ${room}px", room <= gapPx(plan, pixels(density)))
    }
  }

  @Test
  fun theBottomPaddingStaysCloseToTheTwelveDpOfTheCard() {
    // 아래 여백은 12dp 에 남는 높이의 아래쪽 몫을 더한 것에서, 반올림으로 어긋난 몇 px 만큼만 달라진다.
    for (density in DENSITIES) {
      for ((width, height) in MEASURED) {
        for (devices in COUNTS) {
          val size = WidgetSize(width, height)
          val plan = plan(size, devices)
          val wantedPx = (dimens.getValue("widget_panel_bottom") + plan.slackDp - plan.topSlackDp) * density
          val bottomPx = WidgetPlans.bodyPadding(plan, size, pixels(density)).bottomPx
          val label = "${width}x$height with $devices at $density: ${bottomPx}px for ${wantedPx}px"

          assertTrue(label, abs(bottomPx - wantedPx) <= MAX_DRIFT_DP * density)
        }
      }
    }
  }

  @Test
  fun aSizeTooSmallForTheHeaderAndOneTileHasNoNegativePadding() {
    // 이 짜임은 120dp 부터 쓰지만, 그보다 낮은 크기를 넣어도 여백이 음수가 되지 않는다.
    for (density in DENSITIES) {
      for (height in 0..119 step 7) {
        val size = WidgetSize(382, height)
        val plan = WidgetPlans.panel(WidgetSizeClass.MEDIUM, size, 2, connected, showsStamp = false, fontScale = 1f)
        val padding = WidgetPlans.bodyPadding(plan, size, pixels(density))

        assertTrue("height $height at $density", padding.topPx >= 0 && padding.bottomPx >= 0)
      }
    }
  }

  private fun forEveryCase(check: (label: String, plan: PanelPlan, size: WidgetSize, density: Float, cardPx: Int) -> Unit) {
    for (density in DENSITIES) {
      for (width in listOf(171, 382)) {
        for (height in 120..640) {
          val size = WidgetSize(width, height)
          for (devices in COUNTS + 10 + 40) {
            val plan = plan(size, devices)
            for (cardPx in cardHeights(height, density)) {
              check("${width}x$height with $devices at $density (card ${cardPx}px)", plan, size, density, cardPx)
            }
          }
        }
      }
    }
  }

  private companion object {
    /** 화면의 밀도. 사용자의 휴대폰은 2.625 다. 1.33125 는 tvdpi 다. */
    val DENSITIES = listOf(1f, 1.33125f, 1.5f, 2f, 2.25f, 2.625f, 2.75f, 2.8125f, 3f, 3.5f, 4f)
    val COUNTS = listOf(1, 2, 3, 4, 5, 8)

    /** Galaxy 의 홈 화면이 5칸 격자에서 이 위젯을 줄여 그리는 비율. */
    const val SHRINK_RATIO = 0.8f

    /** 아래 여백이 바라던 값에서 벗어나도 되는 폭(dp). 잰 크기에서는 가장 많이 벗어난 것이 2.5dp 쯤이다. */
    const val MAX_DRIFT_DP = 3

    /** 휴대폰의 홈 화면에서 잰 내용의 크기(dp). */
    val MEASURED = listOf(231 to 187, 382 to 145, 382 to 230, 382 to 315, 387 to 158, 387 to 250, 277 to 145, 171 to 145, 277 to 230)
  }
}
