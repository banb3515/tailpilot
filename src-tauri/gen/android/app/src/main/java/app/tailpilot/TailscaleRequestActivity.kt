package app.tailpilot

import android.app.Activity
import android.os.Bundle
import android.util.Log

/**
 * 위젯의 「연결」·「설치」 버튼이 거치는, 화면 없는 액티비티(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 하는 일은 목록 화면의 「연결 요청」과 같다([TailscaleApp.requestConnect]): Tailscale 앱의 화면 없는 연결
 * 액티비티를 열고, 없으면 브로드캐스트를 보낸다. Tailscale 앱이 없으면 Play 스토어의 Tailscale 화면을 연다.
 * 다른 앱의 화면은 뒤에서 도는 리시버가 아니라 액티비티에서 열어야 어느 Android 버전에서나 열린다.
 *
 * 무엇을 할지는 받은 인텐트가 아니라 지금의 Tailscale 상태로 정한다. 인텐트의 내용은 읽지 않는다.
 * 다른 앱에 내보내지 않는다. 아무것도 그리지 않고 바로 끝난다(`Theme.NoDisplay`).
 */
class TailscaleRequestActivity : Activity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    val tailscale = TailscaleApp(applicationContext)
    when (WidgetModels.header(TailscaleState.of(tailscale.factsOrNull())).action) {
      HeaderAction.CONNECT -> {
        tailscale.requestConnect()
        // 요청이 받아들여졌는지는 알 수 없다. VPN 이 켜지는지 지켜보다가 위젯을 다시 그리게 한다.
        sendBroadcast(WidgetIntents.tailscaleRequestedIntent(this))
      }
      // 설치는 사용자가 스토어에서 마친다. 기다릴 것이 없다.
      HeaderAction.INSTALL -> if (tailscale.open() == null) Log.w(TAG, "no store to open")
      // 누르는 사이에 켜졌거나 상태를 읽을 수 없게 됐다. 요청하지 않고 위젯만 지금 상태로 맞춘다.
      null -> sendBroadcast(WidgetIntents.refreshIntent(this))
    }
    finish()
  }

  private companion object {
    const val TAG = "TailPilotWidget"
  }
}
