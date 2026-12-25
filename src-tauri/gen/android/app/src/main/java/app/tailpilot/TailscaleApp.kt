package app.tailpilot

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import androidx.core.net.toUri

/** Tailscale 앱에 연결을 요청한 길. */
internal enum class ConnectRoute {
  /** 화면 없이 연결만 하는 액티비티. Tailscale 1.106.3 부터 있다. */
  ACTIVITY,

  /** 그보다 오래된 버전에 보내는 브로드캐스트. Tailscale 앱이 깊이 잠들어 있으면 닿지 않을 수 있다. */
  BROADCAST,
  NOT_INSTALLED,
}

/** Tailscale 을 열어 달라는 요청으로 열린 것. */
internal enum class OpenedTarget {
  /** Tailscale 앱. */
  APP,

  /** Play 스토어 앱의 Tailscale 화면(설치돼 있지 않을 때). */
  STORE,

  /** 브라우저의 Play 스토어 화면(Play 스토어 앱도 없을 때). */
  WEB,
}

/**
 * 이 기기의 Tailscale 앱을 살피고 부르는 한 곳(docs/ARCHITECTURE.md 10절의 Android).
 * 목록 화면의 플러그인([TailscalePlugin])과 홈 화면 위젯이 같이 쓴다. 그래야 둘이 같은 상태를 말하고 같은 길로 요청한다.
 *
 * 아무것도 스스로 하지 않는다. 요청은 사용자가 목록 화면이나 위젯에서 눌렀을 때만 온다.
 */
internal class TailscaleApp(private val context: Context) {
  /**
   * 지금 알 수 있는 사실. 매니페스트에서 `ACCESS_NETWORK_STATE` 가 빠졌으면 `SecurityException` 을 던진다.
   */
  fun facts(): TailscaleFacts {
    val links = vpnLinks()
    val tailscale = tailscalePackage()
    return TailscaleFacts.from(tailscale != null, tailscale?.versionName, links)
  }

  /** [facts] 와 같되, 읽을 권한이 없으면 `null` 이다. */
  fun factsOrNull(): TailscaleFacts? =
    try {
      facts()
    } catch (_: SecurityException) {
      null
    }

  /**
   * Tailscale 앱에 VPN 연결을 요청한다. 요청이 받아들여졌는지는 알 수 없다. Tailscale 이 로그인돼 있지 않거나
   * VPN 허용을 받은 적이 없으면 [ConnectRoute.ACTIVITY] 길에서는 Tailscale 앱이 대신 열리고,
   * [ConnectRoute.BROADCAST] 길에서는 Tailscale 이 알림을 띄운다.
   */
  fun requestConnect(): ConnectRoute =
    when {
      tailscalePackage() == null -> ConnectRoute.NOT_INSTALLED
      start(connectIntent(AUTOMATION_ACTIVITY)) -> ConnectRoute.ACTIVITY
      else -> {
        // 화면 없는 그 액티비티가 없는 버전이다. Android 8 부터는 받는 쪽을 정확히 적은 브로드캐스트만 닿는다.
        context.sendBroadcast(connectIntent(IPN_RECEIVER))
        ConnectRoute.BROADCAST
      }
    }

  /**
   * Tailscale 앱을 연다. 설치돼 있지 않으면 Play 스토어의 Tailscale 화면을 연다.
   * 아무것도 열 수 없으면 `null` 이다.
   */
  fun open(): OpenedTarget? {
    val launch = context.packageManager.getLaunchIntentForPackage(TAILSCALE_PACKAGE)
    // 다른 스토어 앱이 `market:` 주소를 가로채지 않게 Play 스토어 앱으로만 보낸다.
    val store = Intent(Intent.ACTION_VIEW, STORE_APP_URI.toUri()).setPackage(STORE_PACKAGE)
    return when {
      launch != null && start(launch) -> OpenedTarget.APP
      start(store) -> OpenedTarget.STORE
      start(Intent(Intent.ACTION_VIEW, STORE_WEB_URL.toUri())) -> OpenedTarget.WEB
      else -> null
    }
  }

  /** 설치된 Tailscale 앱의 정보. 없으면 `null`. 매니페스트의 `<queries>` 에 그 앱을 적어 두어야 보인다. */
  @Suppress("DEPRECATION") // getPackageInfo(String, Int): 대신 쓰라는 것은 Android 13 부터만 있다.
  private fun tailscalePackage(): PackageInfo? =
    try {
      context.packageManager.getPackageInfo(TAILSCALE_PACKAGE, 0)
    } catch (_: PackageManager.NameNotFoundException) {
      null
    }

  /** 지금 켜져 있는 VPN 들. 보통 하나이거나 없다. `ACCESS_NETWORK_STATE` 권한이 필요하다. */
  @Suppress("DEPRECATION") // allNetworks: 콜백을 걸지 않고 지금 값을 읽는 방법은 이것뿐이다.
  private fun vpnLinks(): List<VpnLink> {
    val manager = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    return manager.allNetworks
      .filter { network ->
        manager.getNetworkCapabilities(network)?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) ==
          true
      }
      .map { network ->
        val properties = manager.getLinkProperties(network)
        VpnLink(
          addresses = properties?.linkAddresses.orEmpty().map { it.address },
          dnsServers = properties?.dnsServers.orEmpty(),
          searchDomains = properties?.domains,
        )
      }
  }

  private fun connectIntent(className: String): Intent =
    Intent(ACTION_CONNECT_VPN).setClassName(TAILSCALE_PACKAGE, className)

  /**
   * 다른 앱의 화면을 연다. 받을 화면이 없거나 열 권한이 없으면 `false`.
   * 액티비티가 아닌 곳(앱 전체의 컨텍스트)에서도 열리도록 새 태스크로 연다.
   */
  private fun start(intent: Intent): Boolean =
    try {
      context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      true
    } catch (_: ActivityNotFoundException) {
      false
    } catch (_: SecurityException) {
      false
    }

  private companion object {
    const val TAILSCALE_PACKAGE = "com.tailscale.ipn"

    /** Tailscale 앱이 다른 앱에 열어 둔 「VPN 연결」 요청. */
    const val ACTION_CONNECT_VPN = "com.tailscale.ipn.CONNECT_VPN"

    /** 화면 없이 연결만 하고 끝나는 액티비티. 잠든 앱도 깨운다. Tailscale 1.106.3 부터 있다. */
    const val AUTOMATION_ACTIVITY = "com.tailscale.ipn.AutomationActivity"

    /** 같은 요청을 받는 브로드캐스트 리시버. 오래된 버전에도 있다. */
    const val IPN_RECEIVER = "com.tailscale.ipn.IPNReceiver"

    const val STORE_PACKAGE = "com.android.vending"
    const val STORE_APP_URI = "market://details?id=$TAILSCALE_PACKAGE"
    const val STORE_WEB_URL = "https://play.google.com/store/apps/details?id=$TAILSCALE_PACKAGE"
  }
}
