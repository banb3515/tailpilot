package app.tailpilot

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkRequest

/**
 * VPN 이 켜지면 위젯의 리시버를 불러 달라고 시스템에 걸어 두고 거둔다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 * 언제 걸지는 [WidgetVpnRules.shouldWatch] 가, 온 알림을 어떻게 할지는 [WidgetCheckTurn] 이 정한다.
 * 권한은 매니페스트에 이미 있는 `ACCESS_NETWORK_STATE` 하나면 된다.
 *
 * 걸지 못해도 거두지 못해도 예외를 밖으로 내보내지 않고 종류만 기록한다([WidgetWork.runAll]). 부르는 곳이 화면(UI)
 * 스레드(리시버, 플러그인)라 새어 나가면 앱이 죽고 보고 있던 원격 화면이 끊긴다. 걸지 못한 위젯은 전처럼
 * 다음 갱신(길게는 30분)이나 새로 고침 때 맞춰진다.
 */
internal object WidgetVpnWatch {
  /**
   * 알림을 건다. 앞서 건 것은 먼저 거둔다. 같은 인텐트로 다시 걸면 앞의 것을 바꿔 준다고 문서에는 적혀 있지만
   * 그렇게 되는 것은 Android 12(API 31)부터다. 그 전에는 앞의 것이 남는다(AOSP 의
   * `ConnectivityService.pendingListenForNetwork`). 남은 것은 걸 때마다 쌓여 앱마다 100개인 요청 한도를 채우고,
   * VPN 이 켜질 때 한꺼번에 온다. 거둘 것이 없어도 거두는 호출은 아무 일 없이 끝난다.
   */
  fun arm(context: Context) {
    WidgetWork.runAll(WidgetRefresher::noteFailure, {
      val manager = connectivity(context) ?: return@runAll
      val operation = WidgetIntents.vpnUp(context)
      manager.unregisterNetworkCallback(operation)
      manager.registerNetworkCallback(request(), operation)
    })
  }

  /** 걸어 둔 알림을 거둔다. 건 것이 없어도 된다. */
  fun disarm(context: Context) {
    WidgetWork.runAll(WidgetRefresher::noteFailure, {
      connectivity(context)?.unregisterNetworkCallback(WidgetIntents.vpnUp(context))
    })
  }

  private fun request(): NetworkRequest =
    NetworkRequest.Builder()
      .addTransportType(WidgetVpnRules.REQUEST.transport)
      .removeCapability(WidgetVpnRules.REQUEST.droppedCapability)
      .build()

  private fun connectivity(context: Context): ConnectivityManager? =
    context.getSystemService(ConnectivityManager::class.java)
}
