package app.tailpilot

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.os.Bundle

/**
 * 홈 화면 위젯(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」): 이 기기의 Tailscale 상태와 지금 바로 연결할 수 있는
 * 장치 목록. 줄을 누르면 앱 바로 가기와 같은 인텐트로 그 장치에 연결한다.
 *
 * 매니페스트에서 다른 앱에 내보내지 않으므로 여기에 닿는 것은 시스템(갱신, 놓임, 걸어 둔 VPN 알림)과 위젯의 단추에
 * 걸어 둔 이 앱의 인텐트뿐이다. 그래도 동작 이름만 보고 실려 온 값은 읽지 않는다. 받을 수 있는 일은 다시 그리기와
 * 장치를 다시 확인하기뿐이다. 무엇을 열지는 여기서 정하지 않는다.
 */
class DevicesWidget : AppWidgetProvider() {
  override fun onReceive(context: Context, intent: Intent) {
    when (WidgetActions.eventOf(intent.action)) {
      WidgetEvent.REFRESH -> WidgetRefresher.refresh(context, goAsync(), byUser = true)
      WidgetEvent.TAILSCALE_REQUESTED -> WidgetRefresher.awaitTailscale(context, goAsync())
      WidgetEvent.VPN_UP -> WidgetRefresher.onVpnUp(context, goAsync())
      WidgetEvent.SYSTEM -> super.onReceive(context, intent)
    }
  }

  /**
   * 위젯이 놓였을 때, 기기를 켰을 때, 그리고 30분마다(`updatePeriodMillis`) 온다.
   * 적어 둔 목록으로 바로 그리고, 이어서 장치를 다시 확인한다. 켜진 VPN 이 보이지 않으면 켜질 때의 알림도 걸어 둔다.
   * 첫 위젯이 놓일 때도 시스템은 이 갱신을 같이 보내므로 따로 걸지 않는다. 사용자가 누른 것이 아니므로 확인이 끝나는 대로
   * 다시 그린다(도는 표시를 일부러 더 보여 두지 않는다).
   */
  override fun onUpdate(context: Context, manager: AppWidgetManager, appWidgetIds: IntArray) {
    WidgetRefresher.refresh(context, goAsync(), byUser = false)
  }

  /** 마지막 위젯이 지워졌다. VPN 이 켜질 때의 알림을 거둔다. 놓인 위젯이 없는 동안에는 걸어 두지 않는다. */
  override fun onDisabled(context: Context) {
    WidgetVpnWatch.disarm(context)
  }

  /**
   * 위젯의 크기나 홈 화면의 격자가 바뀌었다. 홈 화면이 위젯을 줄여 그리는 비율이 달라졌을 수 있어 다시 그린다
   * ([WidgetModels.contentScale]). 장치는 다시 확인하지 않는다.
   */
  override fun onAppWidgetOptionsChanged(
    context: Context,
    manager: AppWidgetManager,
    appWidgetId: Int,
    newOptions: Bundle,
  ) {
    WidgetRenderer.renderAll(context)
  }
}
