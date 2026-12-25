package app.tailpilot

import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * 한 번에 하나만 도는 장치 확인의 차례와, 그 확인이 무엇을 보고 시작했는지(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 * VPN 이 켜졌다는 알림을 어떻게 할지([WidgetVpnRules.onVpnUp])를 여기 적어 둔 것으로 정한다. Android 의 클래스를 쓰지 않는다.
 *
 * 확인을 시작하는 것과 알림을 받는 것은 화면(UI) 스레드(리시버)에서, 확인이 끝나는 것은 위젯의 일꾼 스레드에서 온다.
 * 시각은 부르는 쪽이 넘긴다. 기기가 잠든 동안에도 가는 시계(`SystemClock.elapsedRealtime`)의 밀리초다.
 * 프로세스가 새로 뜨면 아는 것이 없는 상태로 시작한다. 그때 온 알림은 확인으로 이어진다.
 */
internal class WidgetCheckTurn {
  private val running = AtomicBoolean(false)

  /** 도는 확인(없으면 마지막으로 끝난 확인)이 연결된 Tailscale 을 보고 시작했는가. 그 뒤에 끊긴 것을 보았으면 거짓이다. */
  private val sawTailscale = AtomicBoolean(false)

  /** 마지막 확인이 끝난 시각. 이 프로세스에서 끝난 확인이 없으면 [NEVER]. */
  private val endedAt = AtomicLong(NEVER)

  /** 도는 확인이 끝나면 한 번 더 확인해 달라는 요청이 있는가. */
  private val again = AtomicBoolean(false)

  val isRunning: Boolean
    get() = running.get()

  /** 확인을 시작한다. [isConnected] 는 지금 Tailscale 이 연결돼 보이는가. */
  fun begin(isConnected: Boolean) {
    sawTailscale.set(isConnected)
    running.set(true)
  }

  /** 확인이 끝났다. 도는 사이에 「한 번 더」 요청이 있었으면 `true` 이고, 부른 쪽이 다시 확인하게 한다. */
  fun end(nowMillis: Long): Boolean {
    endedAt.set(nowMillis)
    running.set(false)
    return again.getAndSet(false)
  }

  /** 확인을 시작하지 않고 상태만 보았는데 Tailscale 이 끊겨 있었다. 앞선 확인이 본 Tailscale 은 옛일이 된다. */
  fun sawDisconnected() {
    sawTailscale.set(false)
  }

  /**
   * 위젯을 다시 그리려고 VPN 을 보았다. 알림을 걸어야 하면 `true` 다([WidgetVpnRules.shouldWatch]).
   * 거는 것은 켜진 VPN 이 없는 것을 보았을 때뿐이므로, 그때는 앞선 확인이 본 Tailscale 을 옛일로 친다([sawDisconnected]).
   * 그래야 건 뒤에 오는 알림이 방금 끝난 확인 때문에 버려지지 않는다. 그 알림은 새로 켜진 VPN 의 첫 알림이고,
   * 건 것은 한 번 쓰이면 사라진다. 앱이 목록을 넘겨 다시 그리는 길은 확인을 시작하지 않아서 여기서만 「꺼짐」을 본다.
   */
  fun onLook(placedWidgets: Int, vpnVisible: Boolean?): Boolean {
    val shouldWatch = WidgetVpnRules.shouldWatch(placedWidgets, vpnVisible)
    if (shouldWatch) sawDisconnected()
    return shouldWatch
  }

  /**
   * VPN 이 켜졌다는 알림이 왔다. [VpnUpStep.CHECK] 면 부른 쪽이 지금 확인을 시작한다.
   * [VpnUpStep.CHECK_AFTER] 면 도는 확인의 [end] 가 `true` 를 돌려주어 그쪽에서 한 번 더 확인하게 된다.
   */
  fun onVpnUp(placedWidgets: Int, nowMillis: Long): VpnUpStep {
    val ended = endedAt.get()
    val sinceCheck = if (ended == NEVER) null else nowMillis - ended
    val step = WidgetVpnRules.onVpnUp(placedWidgets, running.get(), sawTailscale.get(), sinceCheck)
    return if (step == VpnUpStep.CHECK_AFTER && askAgain()) VpnUpStep.CHECK else step
  }

  /**
   * 도는 확인이 끝나면 한 번 더 확인해 달라고 적는다. 여러 번 적어도 한 번이다.
   * 적는 사이에 그 확인이 이미 끝났으면 `true` 를 돌려준다. 일꾼은 이 요청을 보지 못했으므로 부른 쪽이 지금 확인한다.
   * 먼저 적고 나서 도는지를 다시 보기 때문에, 어느 순서로 엇갈려도 요청을 가져가는 쪽은 꼭 하나다.
   */
  fun askAgain(): Boolean {
    again.set(true)
    return !running.get() && again.getAndSet(false)
  }

  private companion object {
    const val NEVER = Long.MIN_VALUE
  }
}
