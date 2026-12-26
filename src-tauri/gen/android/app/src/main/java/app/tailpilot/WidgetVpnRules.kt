package app.tailpilot

/** VPN 이 켜졌다는 알림([WidgetActions.ACTION_VPN_UP])을 받았을 때 할 일. */
internal enum class VpnUpStep {
  /** 장치를 지금 다시 확인한다. */
  CHECK,

  /** 도는 확인은 Tailscale 이 붙기 전에 시작했다. 그 확인이 끝나면 한 번 더 확인한다. */
  CHECK_AFTER,

  /** 할 일이 없다. 연결된 Tailscale 을 보고 시작한 확인이 돌고 있거나 방금 끝났다. 또는 놓인 위젯이 없다. */
  IGNORE,
}

/**
 * VPN 이 켜질 때의 알림을 걸지 정한 결과. 하나마다 기록(logcat 의 `TailPilotWidget`)에 적는 한 줄([note])이 있다.
 * 기기에서 알림이 걸렸는지, 켜진 VPN 이 보여서 걸지 않았는지, 거뒀는지를 그 줄로 가린다.
 * 줄은 정해진 글뿐이다. 장치나 네트워크의 이름, 주소, 번호는 넣지 않는다.
 */
internal enum class VpnWatchOutcome(val note: String) {
  /** 놓인 위젯이 있고 켜진 VPN 이 보이지 않아 걸었다. */
  ARMED("vpn watch armed: no vpn visible"),

  /** 켜진 VPN 이 보여 걸지 않았다. 기다릴 것이 없다. */
  KEPT_OFF_VPN_UP("vpn watch kept off: a vpn is up"),

  /** VPN 이 켜져 있는지 읽지 못해 걸지 않았다. */
  KEPT_OFF_UNREADABLE("vpn watch kept off: vpn state unreadable"),

  /** 놓인 위젯이 없어 걸지 않았다. */
  KEPT_OFF_NO_WIDGET("vpn watch kept off: no widget placed"),

  /** 마지막 위젯이 지워져 거뒀다. */
  REMOVED("vpn watch removed: last widget gone"),
}

/** 시스템에 걸어 두는 네트워크 요청의 모양: 요구하는 전송 하나와, 기본 요청에서 빼는 조건 하나. */
internal data class VpnWatchRequest(val transport: Int, val droppedCapability: Int)

/**
 * VPN 이 켜질 때 위젯을 다시 맞추는 규칙(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 화면을 건드리지 않는 계산만 둔다.
 *
 * 위젯은 시스템이 갱신을 보낼 때만 Tailscale 상태와 장치를 다시 읽는다. 기기를 다시 켜면 그 갱신은 잠금을 풀 때 오고
 * VPN 은 그 몇 초 뒤에 켜진다. 그래서 VPN 이 켜지면 위젯의 리시버를 불러 달라고 시스템에 걸어 둔다
 * (`ConnectivityManager.registerNetworkCallback(NetworkRequest, PendingIntent)`. 앱이 떠 있지 않아도 온다).
 * 아래는 AOSP 의 `ConnectivityService.java`(Android 7.0~17)에서 읽은 것이고 기기에서 돌려 본 것은 아니다.
 * - 알림은 맞는 네트워크가 쓸 수 있게 될 때 한 번만 온다. 꺼질 때는 오지 않는다.
 * - 시스템은 건 것을 스스로 거둔다. 때는 알림을 받은 리시버가 일을 마치고(붙잡아 둔 브로드캐스트를 놓고) 5초쯤 뒤다.
 *   인텐트가 같은 것을 찾아 거두므로, 알림이 간 뒤부터 그때까지 사이에 다시 건 것도 같이 거둬진다.
 * - 걸 때 맞는 네트워크가 이미 있으면 바로 온다.
 * - 건 것은 시스템의 메모리에만 있다. 이 앱의 프로세스가 죽어도 남고, 기기를 다시 켜면 사라진다.
 */
internal object WidgetVpnRules {
  // android.net.NetworkCapabilities 의 값. 여기서는 Android 의 클래스를 쓰지 않는다(단위 테스트에서 돌리려는 것이다).
  private const val TRANSPORT_VPN = 4
  private const val NET_CAPABILITY_NOT_VPN = 15

  /**
   * 이 앱에 쓸 수 있는 VPN 하나를 기다리는 요청. 기본 요청은 「VPN 이 아닌 네트워크」(`NOT_VPN`)를 요구해서 VPN 에는
   * 맞지 않는다. 그 조건 하나를 빼고 VPN 전송을 요구한다. 인터넷이 되는지 같은 것은 묻지 않는다.
   * 남는 기본 조건(믿는 네트워크, 제한 없는 네트워크 등)은 VPN 이 모두 갖고 있다(AOSP 의 `Vpn.java`).
   * Tailscale 의 VPN 만 고르는 조건은 없다. 다른 VPN 이 켜져도 알림이 온다.
   */
  val REQUEST = VpnWatchRequest(transport = TRANSPORT_VPN, droppedCapability = NET_CAPABILITY_NOT_VPN)

  /**
   * 같은 VPN 에 온 알림을 한 일로 보는 시간(밀리초). 연결된 Tailscale 을 보고 시작한 확인이 끝난 뒤 이 안에 온 알림은 버린다.
   * 알림은 둘이 올 수 있다. 시스템에 걸어 둔 것과, 위젯의 「연결」 뒤에 0.5초마다 지켜보던 쪽이 보낸 것이다.
   */
  const val QUIET_MILLIS = 10_000L

  /**
   * 알림을 걸어 둘 것인가. 놓인 위젯이 있고 켜진 VPN 이 보이지 않을 때만 건다.
   * VPN 이 이미 켜져 있으면 기다릴 것이 없고, 그때 걸면 시스템이 바로 알림을 보내 헛돈다.
   * [vpnVisible] 을 읽지 못했으면(`null`) 걸지 않는다.
   */
  fun shouldWatch(placedWidgets: Int, vpnVisible: Boolean?): Boolean = placedWidgets > 0 && vpnVisible == false

  /** 알림을 걸지 정한 결과. [VpnWatchOutcome.ARMED] 는 [shouldWatch] 가 걸라고 할 때뿐이다. */
  fun watchOutcome(placedWidgets: Int, vpnVisible: Boolean?): VpnWatchOutcome =
    when {
      placedWidgets <= 0 -> VpnWatchOutcome.KEPT_OFF_NO_WIDGET
      vpnVisible == null -> VpnWatchOutcome.KEPT_OFF_UNREADABLE
      vpnVisible -> VpnWatchOutcome.KEPT_OFF_VPN_UP
      else -> VpnWatchOutcome.ARMED
    }

  /**
   * 그 결과를 기록에 적을 것인가. [previous] 는 마지막으로 적은 결과다(이 프로세스에서 적은 적이 없으면 `null`).
   * 앱은 탐색이 끝날 때마다(10초쯤마다) 목록을 넘기고 그때마다 알림을 걸지 본다([isRepeatedLook]). 그 길에서는 결과가
   * 달라졌을 때만 적는다. 위젯의 갱신과 새로 고침은 드물게 오므로 결과가 같아도 그때마다 적는다.
   */
  fun shouldNote(outcome: VpnWatchOutcome, previous: VpnWatchOutcome?, isRepeatedLook: Boolean): Boolean =
    !isRepeatedLook || outcome != previous

  /**
   * VPN 이 켜졌다는 알림을 어떻게 할지.
   *
   * [checkSawTailscale] 은 도는 확인(없으면 마지막으로 끝난 확인)이 연결된 Tailscale 을 보고 시작했는가이고,
   * [sinceCheckMillis] 는 마지막 확인이 끝난 뒤로 흐른 시간이다(끝난 확인이 없으면 `null`).
   *
   * Tailscale 을 보지 못하고 시작한 확인의 결과에는 Tailscale 로만 닿는 장치가 빠져 있다. 그런 확인 뒤(또는 도중)에 온
   * 알림은 VPN 이 켜진 뒤의 첫 알림이므로 버리지 않는다. 버리는 것은 같은 VPN 에 거듭 온 알림뿐이다.
   */
  fun onVpnUp(
    placedWidgets: Int,
    isChecking: Boolean,
    checkSawTailscale: Boolean,
    sinceCheckMillis: Long?,
  ): VpnUpStep =
    when {
      placedWidgets <= 0 -> VpnUpStep.IGNORE
      !checkSawTailscale -> if (isChecking) VpnUpStep.CHECK_AFTER else VpnUpStep.CHECK
      isChecking -> VpnUpStep.IGNORE
      sinceCheckMillis != null && sinceCheckMillis in 0..QUIET_MILLIS -> VpnUpStep.IGNORE
      else -> VpnUpStep.CHECK
    }
}
