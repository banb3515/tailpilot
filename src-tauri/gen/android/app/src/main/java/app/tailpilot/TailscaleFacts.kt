package app.tailpilot

/**
 * 이 기기에서 Tailscale 에 대해 알아낼 수 있는 전부(docs/ARCHITECTURE.md 10절의 Android).
 *
 * 다른 앱인 Tailscale 의 상태는 읽을 수 없다. 앱이 설치돼 있는지와, 켜져 있는 VPN 이 Tailscale 것으로
 * 보이는지뿐이다. 목록 화면의 상태 줄(`TailscalePlugin.tailscaleStatus`)과 홈 화면 위젯의 제목이 같이 쓴다.
 */
internal data class TailscaleFacts(
  val installed: Boolean,
  /** 설치된 Tailscale 앱의 버전. 설치돼 있지 않으면 없다. 기록에만 쓴다. */
  val versionName: String?,
  /** 앱이 볼 수 있는 VPN 이 하나라도 켜져 있는가. */
  val vpnActive: Boolean,
  /** 그 가운데 Tailscale 것으로 보이는 것이 있는가. 짐작이다([TailscaleLink]). */
  val vpnLooksLikeTailscale: Boolean,
) {
  companion object {
    /** [links] 는 지금 켜져 있는 VPN 들이다. 보통 하나이거나 없다. */
    fun from(isInstalled: Boolean, versionName: String?, links: List<VpnLink>): TailscaleFacts =
      TailscaleFacts(
        installed = isInstalled,
        versionName = versionName.takeIf { isInstalled },
        vpnActive = links.isNotEmpty(),
        vpnLooksLikeTailscale = links.any(TailscaleLink::looksLikeTailscale),
      )
  }
}

/**
 * 위젯의 제목이 말하는 Tailscale 의 상태. 목록 화면이 같은 사실에서 고르는 것과 같은 넷이다
 * (core 의 `android_status`, 첫 화면의 `vpnSummary`).
 */
internal enum class TailscaleState {
  /** Tailscale 로 보이는 VPN 이 켜져 있다. */
  CONNECTED,

  /** 앱은 있는데 Tailscale 로 보이는 VPN 이 없다(VPN 이 꺼져 있거나 다른 VPN 이다). 연결을 요청할 수 있다. */
  OFF,

  /** Tailscale 앱이 없다. 설치부터 해야 한다. */
  NOT_INSTALLED,

  /** 읽지 못했다. 아무것도 권하지 않는다. */
  UNKNOWN;

  companion object {
    /** [facts] 를 읽지 못했으면 `null` 을 넘긴다. */
    fun of(facts: TailscaleFacts?): TailscaleState =
      when {
        facts == null -> UNKNOWN
        facts.vpnActive && facts.vpnLooksLikeTailscale -> CONNECTED
        !facts.installed -> NOT_INSTALLED
        else -> OFF
      }
  }
}

/**
 * 연결을 요청한 뒤 VPN 이 켜졌는지 다시 보는 간격과 횟수. 목록 화면과 같이 0.5초마다 15초까지다
 * (Rust 의 `CONNECT_POLL_INTERVAL`, `CONNECT_POLL_ATTEMPTS`). 요청이 받아들여졌는지는 알 수 없어서 기다려 본다.
 */
internal object TailscaleWait {
  const val INTERVAL_MILLIS = 500L
  const val ATTEMPTS = 30

  /**
   * [sleep] 으로 쉬고 [read] 로 다시 읽기를 [attempts] 번까지 한다. 연결된 것으로 보이면 바로, 아니면 마지막으로
   * 읽은 상태를 돌려준다. 한 번도 읽지 않았으면 꺼진 것으로 본다. 화면(UI) 스레드에서 부르지 않는다.
   */
  fun untilConnected(
    read: () -> TailscaleState,
    sleep: (Long) -> Unit,
    attempts: Int = ATTEMPTS,
  ): TailscaleState {
    var latest = TailscaleState.OFF
    repeat(attempts) {
      if (latest == TailscaleState.CONNECTED) return latest
      sleep(INTERVAL_MILLIS)
      latest = read()
    }
    return latest
  }
}
