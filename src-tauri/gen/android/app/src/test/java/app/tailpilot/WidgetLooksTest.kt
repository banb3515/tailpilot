package app.tailpilot

import org.junit.Assert.assertEquals
import org.junit.Test

/** 위젯이 보일 것을 글의 자원으로 옮기는 표 가운데, 화면 낭독기가 읽는 말. */
class WidgetLooksTest {
  @Test
  fun aNoticeThatActsOnTailscaleSaysSoInsteadOfItsHint() {
    // 안내를 통째로 누르면 단추의 일을 한다. 낭독기는 단추의 글(「연결」)을 따로 읽지 않으므로 무슨 일이 일어나는지 말해 준다.
    assertEquals(
      R.string.widget_action_connect_description,
      WidgetLooks.noticeSpokenHint(WidgetNotice.TAILSCALE_OFF, HeaderAction.CONNECT),
    )
    assertEquals(
      R.string.widget_action_install_description,
      WidgetLooks.noticeSpokenHint(WidgetNotice.TAILSCALE_NOT_INSTALLED, HeaderAction.INSTALL),
    )
  }

  @Test
  fun aNoticeWithoutAButtonReadsItsHint() {
    // 단추가 없으면 누를 때 TailPilot 이 열린다. 작은 글이 그렇게 적혀 있다.
    for (notice in WidgetNotice.values()) {
      assertEquals(notice.name, WidgetLooks.noticeHint(notice), WidgetLooks.noticeSpokenHint(notice, action = null))
    }
    assertEquals(R.string.widget_open_app_hint, WidgetLooks.noticeSpokenHint(WidgetNotice.NO_DEVICES, action = null))
  }
}
