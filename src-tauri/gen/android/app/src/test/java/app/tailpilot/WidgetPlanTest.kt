package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 크기와 내용에서 무엇을 몇 개 보일지 정하는 규칙. 잘린 타일이 보이지 않게 들어가는 만큼만 센다. */
class WidgetPlanTest {
  private val connected = WidgetModels.header(TailscaleState.CONNECTED)
  private val off = WidgetModels.header(TailscaleState.OFF)

  private fun panel(
    width: Int,
    height: Int,
    devices: Int,
    header: WidgetHeader = connected,
    showsStamp: Boolean = false,
    fontScale: Float = 1f,
  ): PanelPlan {
    val size = WidgetSize(width, height)
    return WidgetPlans.panel(WidgetSizes.classOf(size), size, devices, header, showsStamp, fontScale)
  }

  @Test
  fun theDefaultSizeShowsTwoWholeTiles() {
    val plan = panel(317, 187, devices = 2)

    assertEquals(2, plan.rows)
    assertEquals(1, plan.columns)
    assertEquals(TileStyle.FULL, plan.look.style)
    // 남는 7dp 는 두 타일이 나눠 갖는다(3dp 씩). 나누고 남은 1dp 만 여백이 된다.
    assertEquals(59, plan.tileHeightDp)
    assertEquals(1, plan.slackDp)
  }

  @Test
  fun aTallerWidgetShowsMoreRowsButNeverAPartOfOne() {
    assertEquals(3, panel(317, 281, devices = 3).rows)
    assertEquals(1, panel(317, 120, devices = 3).rows)
    for (height in 120..600 step 7) {
      val plan = panel(317, height, devices = 10)
      val used = plan.rows * plan.tileHeightDp + (plan.rows - 1) * WidgetPlans.TILE_GAP_DP
      assertEquals("height $height", height - WidgetPlans.PANEL_CHROME_DP, used + plan.slackDp)
    }
  }

  @Test
  fun devicesThatDoNotFitInOneColumnGoIntoTwoWhenTheWidgetIsWide() {
    val plan = panel(317, 187, devices = 4)

    assertEquals(2, plan.columns)
    // 반 너비의 타일에는 OS 이름 줄을 둘 자리가 없다. 그림이 OS 를 알린다.
    assertEquals(TileStyle.COMPACT, plan.look.style)
    assertEquals(1, panel(317, 187, devices = 2).columns)
    assertEquals(1, panel(317, 281, devices = 3).columns)
    assertEquals(2, panel(317, 281, devices = 5).columns)
  }

  @Test
  fun aNarrowWidgetKeepsOneColumnOfCompactTiles() {
    val plan = panel(155, 187, devices = 5)

    assertEquals(1, plan.columns)
    assertEquals(2, plan.rows)
    assertEquals(TileStyle.COMPACT, plan.look.style)
    assertEquals(2, plan.look.nameLines)
  }

  @Test
  fun largeTextDropsTheSecondLineSoThatNothingIsCut() {
    val full = panel(317, 187, devices = 2, fontScale = 1.5f)
    val compact = panel(155, 187, devices = 2, fontScale = 1.5f)

    assertEquals(TileStyle.COMPACT, full.look.style)
    assertEquals(1, full.look.nameLines)
    assertEquals(1, compact.look.nameLines)
  }

  @Test
  fun theAppNameIsShownOnlyWhenTheHeaderHasRoomForIt() {
    assertTrue(panel(317, 187, devices = 2).showsName)
    // 「연결」 단추나 확인한 시각이 들어가면 이름의 자리를 쓴다. 표시(그림)는 늘 남는다.
    assertFalse(panel(317, 187, devices = 2, header = off).showsName)
    assertFalse(panel(317, 187, devices = 2, showsStamp = true).showsName)
    assertFalse(panel(260, 187, devices = 2).showsName)
    assertFalse(panel(155, 187, devices = 2).showsName)
    assertFalse(panel(317, 187, devices = 2, fontScale = 1.3f).showsName)
    // 장치가 없으면 단추는 안내 글 아래로 간다. 머리글에는 이름의 자리가 남는다.
    assertTrue(panel(317, 187, devices = 0, header = off).showsName)
  }

  @Test
  fun theTiniestWidgetDropsTheStateLineRatherThanCuttingIt() {
    assertTrue(WidgetPlans.tinyShowsState(WidgetSize(155, 90)))
    assertTrue(WidgetPlans.tinyShowsState(WidgetSize(155, 60)))
    // 글 두 줄이 들어가지 않는 높이에서는 윗줄(장치)만 남긴다.
    assertFalse(WidgetPlans.tinyShowsState(WidgetSize(110, 40)))
  }

  @Test
  fun theTailscaleActionGoesWhereThereIsRoomForIt() {
    assertEquals(ActionPlace.NONE, panel(317, 187, devices = 2).action)
    assertEquals(ActionPlace.HEADER_PILL, panel(317, 187, devices = 2, header = off).action)
    // 좁으면 새로 고침 자리에 그림 단추로 둔다. 연결되면 위젯이 스스로 다시 확인한다.
    assertEquals(ActionPlace.HEADER_ICON, panel(155, 187, devices = 2, header = off).action)
    // 장치가 없으면 안내 글 아래의 단추가 된다. 머리글에 같은 단추를 또 두지 않는다.
    assertEquals(ActionPlace.NOTICE_BUTTON, panel(317, 187, devices = 0, header = off).action)
    assertEquals(ActionPlace.NOTICE_BUTTON, panel(155, 187, devices = 0, header = off).action)
  }

  @Test
  fun aNoticeWithAButtonDropsItsHintWhenBothDoNotFit() {
    // 제목, 작은 글, 단추가 다 들어가는 것은 넓은 위젯에 보통 글자일 때뿐이다. 아니면 단추의 아래쪽이 잘린다.
    assertTrue(panel(317, 187, devices = 0, header = off).showsNoticeHint)
    assertFalse(panel(317, 187, devices = 0, header = off, fontScale = 1.3f).showsNoticeHint)
    assertFalse(panel(155, 187, devices = 0, header = off).showsNoticeHint)
    // 단추가 없으면 누를 때 무슨 일이 일어나는지를 작은 글이 알린다. 어느 크기에서나 남긴다.
    assertTrue(panel(317, 187, devices = 0, fontScale = 1.3f).showsNoticeHint)
    assertTrue(panel(155, 187, devices = 0).showsNoticeHint)
  }

  @Test
  fun theStripShowsAsManyChipsAsFitAndCountsTheRest() {
    assertEquals(StripPlan(chips = 2, more = 0), WidgetPlans.strip(WidgetSize(317, 90), devices = 2))
    assertEquals(StripPlan(chips = 2, more = 3), WidgetPlans.strip(WidgetSize(317, 90), devices = 5))
    assertEquals(StripPlan(chips = 3, more = 0), WidgetPlans.strip(WidgetSize(398, 90), devices = 3))
    assertEquals(StripPlan(chips = 1, more = 0), WidgetPlans.strip(WidgetSize(317, 90), devices = 1))
    assertEquals(StripPlan(chips = 0, more = 0), WidgetPlans.strip(WidgetSize(317, 90), devices = 0))
    // 아주 넓어도 칩은 셋까지다. 한 줄에 그보다 많으면 이름이 읽히지 않는다.
    assertEquals(StripPlan(chips = 3, more = 7), WidgetPlans.strip(WidgetSize(900, 90), devices = 10))
  }

  @Test
  fun theTinyWidgetShowsTheOnlyDeviceOrHowManyThereAre() {
    val desk = WidgetRow("https://desk.tail1234.ts.net:7443", "Desk", DeviceOs.MACOS)
    val laptop = WidgetRow("https://laptop.tail1234.ts.net:7443", "Laptop", DeviceOs.WINDOWS)

    // 하나뿐이면 그 장치를 보이고, 누르면 바로 연결한다.
    assertEquals(TinyContent.Device(desk), WidgetPlans.tiny(WidgetBody.Devices(listOf(desk))))
    assertEquals(TinyContent.Count(2), WidgetPlans.tiny(WidgetBody.Devices(listOf(desk, laptop))))
    assertEquals(
      TinyContent.Notice(WidgetNotice.TAILSCALE_OFF),
      WidgetPlans.tiny(WidgetBody.Notice(WidgetNotice.TAILSCALE_OFF)),
    )
  }
}
