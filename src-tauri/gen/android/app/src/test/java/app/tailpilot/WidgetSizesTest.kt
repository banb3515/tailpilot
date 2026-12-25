package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** 위젯의 크기(dp)에서 어떤 짜임으로 그릴지 고르는 규칙. 수는 Galaxy 의 5칸 격자에서 잰 것과 흔한 4칸 격자의 것이다. */
class WidgetSizesTest {
  private fun classOf(width: Int, height: Int) = WidgetSizes.classOf(WidgetSize(width, height))

  @Test
  fun twoCellsByOneIsTheTinyClass() {
    assertEquals(WidgetSizeClass.TINY, classOf(155, 90))
    assertEquals(WidgetSizeClass.TINY, classOf(110, 40))
    // 세 칸이어도 한 줄 높이에서는 머리글과 장치를 나란히 놓을 너비가 아니다.
    assertEquals(WidgetSizeClass.TINY, classOf(236, 90))
  }

  @Test
  fun aShortWideWidgetIsTheStripClass() {
    assertEquals(WidgetSizeClass.STRIP, classOf(317, 90))
    assertEquals(WidgetSizeClass.STRIP, classOf(398, 90))
    assertEquals(WidgetSizeClass.STRIP, classOf(250, 119))
  }

  @Test
  fun aNarrowWidgetWithRoomForTilesIsTheSmallClass() {
    assertEquals(WidgetSizeClass.SMALL, classOf(155, 187))
    assertEquals(WidgetSizeClass.SMALL, classOf(236, 187))
    // 좁으면 아무리 길어도 좁은 짜임이다. 타일만 더 들어간다.
    assertEquals(WidgetSizeClass.SMALL, classOf(155, 480))
    assertEquals(WidgetSizeClass.SMALL, classOf(249, 120))
  }

  @Test
  fun theDefaultFourByTwoIsTheMediumClass() {
    assertEquals(WidgetSizeClass.MEDIUM, classOf(317, 187))
    assertEquals(WidgetSizeClass.MEDIUM, classOf(250, 120))
    assertEquals(WidgetSizeClass.MEDIUM, classOf(398, 249))
  }

  @Test
  fun aWideWidgetOfThreeRowsOrMoreIsTheLargeClass() {
    assertEquals(WidgetSizeClass.LARGE, classOf(317, 281))
    assertEquals(WidgetSizeClass.LARGE, classOf(250, 250))
    assertEquals(WidgetSizeClass.LARGE, classOf(398, 480))
  }

  @Test
  fun theSizeTheContentGetsIsTheReportedSizeDividedByTheScale() {
    // Galaxy 는 4x2 칸을 396x234 로 알려 주고 0.8 배로 줄여 그린다. 내용은 1.25 배로 키워 그리므로 317x187 을 쓴다.
    assertEquals(WidgetSize(317, 187), WidgetSizes.content(396.19f, 234.29f, contentScale = 1.25f))
    assertEquals(WidgetSize(300, 170), WidgetSizes.content(300f, 170f, contentScale = 1f))
    // 말이 안 되는 배율은 1 로 본다.
    assertEquals(WidgetSize(300, 170), WidgetSizes.content(300f, 170f, contentScale = 0f))
  }

  @Test
  fun olderAndroidReportsOneSizeForEachOrientation() {
    // 세로 화면에서는 가장 좁고 가장 긴 크기, 가로 화면에서는 가장 넓고 가장 낮은 크기다.
    val sizes = WidgetSizes.fromBounds(minWidth = 300, maxWidth = 420, minHeight = 150, maxHeight = 190)

    assertEquals(WidgetSize(300, 190), sizes.portrait)
    assertEquals(WidgetSize(420, 150), sizes.landscape)
  }

  @Test
  fun aLauncherThatReportsNoSizeGetsTheDefaultLayout() {
    val sizes = WidgetSizes.fromBounds(minWidth = 0, maxWidth = 0, minHeight = 0, maxHeight = 0)

    assertNull(sizes.portrait)
    assertNull(sizes.landscape)
    assertEquals(WidgetSizeClass.MEDIUM, WidgetSizes.classOf(WidgetSizes.DEFAULT))
  }
}
