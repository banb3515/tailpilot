package app.tailpilot

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONException
import org.json.JSONObject

/** [TailscalePlugin.setEventHandler] 의 인자. Tauri 가 `handler` 칸을 Rust 로 가는 통로로 바꿔 넣는다. */
@InvokeArg
class EventHandlerArgs {
  lateinit var handler: Channel
}

/**
 * Tailscale 앱과 OS 설정 화면, 이 앱의 화면을 다루는 Android 쪽 다리(docs/ARCHITECTURE.md 7절, 10절, 12절).
 * Rust 의 `android_bridge.rs` 만 부른다. 첫 화면(WebView)에서 직접 부르는 명령이 아니다.
 *
 * 다른 앱인 Tailscale 의 상태나 계정은 읽을 수 없다. 여기서 하는 일은 여덟뿐이다.
 * - [tailscaleStatus]: Tailscale 앱이 설치돼 있는지, 켜져 있는 VPN 이 Tailscale 것으로 보이는지 본다.
 * - [tailscaleConnect]: Tailscale 앱에 VPN 연결을 요청한다.
 * - [tailscaleOpenApp]: Tailscale 앱을 연다. 설치돼 있지 않으면 Play 스토어의 Tailscale 화면을 연다.
 * - [openSettingsTarget]: 이 앱의 정보 화면이나 VPN 설정을 연다.
 * - [setViewerFullscreen]: Viewer 의 전체 화면에 맞춰 시스템 막대를 숨기거나 되돌린다.
 * - [setPictureInPicture]: 원격 화면을 작은 창(PIP)으로 남길지 정하는 데 쓰는 지금 상태를 화면에 넘긴다.
 * - [setShortcuts]: 앱 아이콘을 길게 누르면 뜨는 바로 가기를 바로 연결할 수 있는 장치들로 바꾼다.
 * - [setEventHandler]: 화면에서 생긴 일(바로 가기의 연결 요청, 작은 창 닫힘)을 Rust 로 보낼 통로를 받는다.
 *
 * 아무것도 스스로 하지 않는다. 연결 요청과 화면 열기는 사용자가 첫 화면에서 눌렀을 때만, 전체 화면은
 * Viewer 에서 눌렀을 때만 온다. 명령은 모두 화면(UI) 스레드에서 돌고, 그 자리에서 바로 답한다.
 */
@TauriPlugin
class TailscalePlugin(private val activity: Activity) : Plugin(activity) {
  /** 답: `{ installed, versionName, vpnActive, vpnLooksLikeTailscale }`. */
  @Command
  fun tailscaleStatus(invoke: Invoke) {
    val links =
      try {
        vpnLinks()
      } catch (e: SecurityException) {
        // ACCESS_NETWORK_STATE 가 매니페스트에서 빠졌을 때만 온다.
        invoke.reject("VPN 상태를 읽을 권한이 없습니다", CODE_NO_PERMISSION, e)
        return
      }
    val tailscale = tailscalePackage()
    val result = JSObject()
    result.put("installed", tailscale != null)
    result.put("versionName", tailscale?.versionName ?: JSONObject.NULL)
    result.put("vpnActive", links.isNotEmpty())
    result.put("vpnLooksLikeTailscale", links.any(TailscaleLink::looksLikeTailscale))
    invoke.resolve(result)
  }

  /**
   * 답: `{ via }`. `activity`(Tailscale 1.106.3 이상), `broadcast`(그보다 오래된 버전), `notInstalled` 가운데 하나다.
   *
   * 요청이 받아들여졌는지는 알 수 없다. Tailscale 이 로그인돼 있지 않거나 VPN 허용을 받은 적이 없으면
   * `activity` 길에서는 Tailscale 앱이 대신 열리고, `broadcast` 길에서는 Tailscale 이 알림을 띄운다.
   */
  @Command
  fun tailscaleConnect(invoke: Invoke) {
    val via =
      when {
        tailscalePackage() == null -> VIA_NOT_INSTALLED
        start(connectIntent(AUTOMATION_ACTIVITY)) -> VIA_ACTIVITY
        else -> {
          // 화면 없는 그 액티비티가 없는 버전이다. Android 8 부터는 받는 쪽을 정확히 적은 브로드캐스트만 닿는다.
          activity.sendBroadcast(connectIntent(IPN_RECEIVER))
          VIA_BROADCAST
        }
      }
    invoke.resolve(JSObject().put("via", via))
  }

  /** 답: `{ opened }`. `app`(Tailscale 앱), `store`(Play 스토어 앱), `web`(브라우저의 Play 스토어) 가운데 하나다. */
  @Command
  fun tailscaleOpenApp(invoke: Invoke) {
    val launch = activity.packageManager.getLaunchIntentForPackage(TAILSCALE_PACKAGE)
    // 다른 스토어 앱이 `market:` 주소를 가로채지 않게 Play 스토어 앱으로만 보낸다.
    val store = Intent(Intent.ACTION_VIEW, Uri.parse(STORE_APP_URI)).setPackage(STORE_PACKAGE)
    val opened =
      when {
        launch != null && start(launch) -> OPENED_APP
        start(store) -> OPENED_STORE
        start(Intent(Intent.ACTION_VIEW, Uri.parse(STORE_WEB_URL))) -> OPENED_WEB
        else -> {
          invoke.reject("Tailscale 앱도 Play 스토어도 열 수 없습니다", CODE_NOT_AVAILABLE)
          return
        }
      }
    invoke.resolve(JSObject().put("opened", opened))
  }

  /** 인자: `{ target }`. `appDetails`(이 앱의 정보 화면)나 `vpn`(VPN 설정)이다. 답은 없다. */
  @Command
  fun openSettingsTarget(invoke: Invoke) {
    val intent =
      when (val target = targetArgument(invoke)) {
        TARGET_APP_DETAILS ->
          Intent(
            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", activity.packageName, null),
          )
        TARGET_VPN -> Intent(Settings.ACTION_VPN_SETTINGS)
        else -> {
          invoke.reject("모르는 설정 화면: $target", CODE_UNKNOWN_TARGET)
          return
        }
      }
    if (start(intent)) {
      invoke.resolve()
    } else {
      invoke.reject("이 기기에 그 설정 화면이 없습니다", CODE_NOT_AVAILABLE)
    }
  }

  /**
   * 인자: `{ on }`. 답: `{ fullscreen }`. 실제로 적용된 값이다. 호스트의 페이지가 떠 있지 않으면 켜지지 않는다.
   * 인자를 읽을 수 없으면 끄는 것으로 본다.
   *
   * 이 플러그인이 만들어질 때 받은 액티비티가 아니라 지금 떠 있는 화면의 창을 바꾼다. 액티비티가 다시
   * 만들어진 뒤에는 둘이 다르고, 사라진 쪽의 창을 바꾸면 아무 일도 일어나지 않는데 켜졌다고 답하게 된다.
   */
  @Command
  fun setViewerFullscreen(invoke: Invoke) {
    val screen = MainActivity.current.get()
    if (screen == null) {
      invoke.reject("화면을 찾을 수 없습니다", CODE_NOT_AVAILABLE)
      return
    }
    val on =
      try {
        invoke.getArgs().getBoolean(ARG_ON)
      } catch (_: JSONException) {
        false
      }
    invoke.resolve(JSObject().put(KEY_FULLSCREEN, screen.setViewerFullscreen(on)))
  }

  /**
   * 인자: `{ hostShown, enabled, width, height }`. 답은 없다. 호스트의 문서가 떴는가, 설정이 켜져 있는가,
   * 원격 화면의 크기(모르면 0)다. 읽을 수 없는 칸은 꺼진 것(0)으로 본다. 작은 창으로 남길지는 화면이 정한다.
   */
  @Command
  fun setPictureInPicture(invoke: Invoke) {
    val screen = MainActivity.current.get()
    if (screen == null) {
      invoke.reject("화면을 찾을 수 없습니다", CODE_NOT_AVAILABLE)
      return
    }
    val args = invoke.getArgs()
    screen.setPictureInPicture(
      isHostDocumentShown = args.optBoolean(ARG_HOST_SHOWN, false),
      isSettingOn = args.optBoolean(ARG_ENABLED, false),
      width = args.optInt(ARG_WIDTH, 0),
      height = args.optInt(ARG_HEIGHT, 0),
    )
    invoke.resolve()
  }

  /**
   * 인자: `{ entries: [{ id, label }] }`. 답: `{ published }`, 런처에 올린 바로 가기의 수다.
   * 목록이 비면 모두 지운다. 바로 가기가 없는 Android 7.0 에서는 아무것도 하지 않고 0 을 답한다.
   */
  @Command
  fun setShortcuts(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.N_MR1) {
      invoke.resolve(JSObject().put(KEY_PUBLISHED, 0))
      return
    }
    val published =
      try {
        ShortcutPublisher(activity.applicationContext).publish(entriesArgument(invoke))
      } catch (e: IllegalStateException) {
        // 기기가 잠겨 있거나 시스템이 받지 않았다.
        invoke.reject("앱 바로 가기를 바꾸지 못했습니다", CODE_NOT_AVAILABLE, e)
        return
      } catch (e: IllegalArgumentException) {
        invoke.reject("앱 바로 가기를 바꾸지 못했습니다", CODE_NOT_AVAILABLE, e)
        return
      }
    invoke.resolve(JSObject().put(KEY_PUBLISHED, published))
  }

  /**
   * 인자: `{ handler }`. 답은 없다. 화면에서 생긴 일을 이 통로로 Rust 에 알린다.
   * - `{ type: "connect", deviceId }`: 앱 바로 가기로 온 연결 요청.
   * - `{ type: "pipClosed" }`: 원격 화면을 담은 작은 창을 사용자가 치웠다.
   *
   * 통로가 붙기 전에 온 요청(바로 가기로 앱을 처음 켰을 때)은 화면이 들고 있다가 이때 넘긴다.
   */
  @Command
  fun setEventHandler(invoke: Invoke) {
    val handler =
      try {
        invoke.parseArgs(EventHandlerArgs::class.java).handler
      } catch (e: Exception) {
        // 인자의 모양이 다르면 여러 갈래의 예외가 온다. 통로 없이는 할 수 있는 일이 없으므로 그대로 알린다.
        invoke.reject("알림 통로를 읽을 수 없습니다", CODE_NOT_AVAILABLE, e)
        return
      }
    MainActivity.events.listen { event -> handler.send(eventJson(event)) }
    invoke.resolve()
  }

  private fun eventJson(event: ShellEvent): JSObject =
    when (event) {
      is ShellEvent.Connect ->
        JSObject().put(KEY_TYPE, EVENT_CONNECT).put(KEY_DEVICE_ID, event.deviceId)
      ShellEvent.PipClosed -> JSObject().put(KEY_TYPE, EVENT_PIP_CLOSED)
    }

  /** `entries` 칸의 장치들. 모양이 다른 항목은 건너뛴다. */
  private fun entriesArgument(invoke: Invoke): List<QuickEntry> {
    val entries = invoke.getArgs().optJSONArray(ARG_ENTRIES) ?: return emptyList()
    return (0 until entries.length()).mapNotNull { index ->
      val entry = entries.optJSONObject(index) ?: return@mapNotNull null
      QuickEntry(id = entry.optString(KEY_ID), label = entry.optString(KEY_LABEL))
    }
  }

  private fun targetArgument(invoke: Invoke): String? =
    try {
      invoke.getArgs().getString(ARG_TARGET, null)
    } catch (_: JSONException) {
      null
    }

  /** 설치된 Tailscale 앱의 정보. 없으면 `null`. 매니페스트의 `<queries>` 에 그 앱을 적어 두어야 보인다. */
  @Suppress("DEPRECATION") // getPackageInfo(String, Int): 대신 쓰라는 것은 Android 13 부터만 있다.
  private fun tailscalePackage(): PackageInfo? =
    try {
      activity.packageManager.getPackageInfo(TAILSCALE_PACKAGE, 0)
    } catch (_: PackageManager.NameNotFoundException) {
      null
    }

  /** 지금 켜져 있는 VPN 들. 보통 하나이거나 없다. `ACCESS_NETWORK_STATE` 권한이 필요하다. */
  @Suppress("DEPRECATION") // allNetworks: 콜백을 걸지 않고 지금 값을 읽는 방법은 이것뿐이다.
  private fun vpnLinks(): List<VpnLink> {
    val manager = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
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
   * 액티비티가 다시 만들어져 이 플러그인이 옛 액티비티를 들고 있어도 열리도록 새 태스크로 연다.
   */
  private fun start(intent: Intent): Boolean =
    try {
      activity.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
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

    // 아래 글자들은 Rust 쪽(`android_bridge.rs`)과 맞춘 값이다.
    const val ARG_TARGET = "target"
    const val ARG_ON = "on"
    const val ARG_HOST_SHOWN = "hostShown"
    const val ARG_ENABLED = "enabled"
    const val ARG_WIDTH = "width"
    const val ARG_HEIGHT = "height"
    const val ARG_ENTRIES = "entries"
    const val KEY_ID = "id"
    const val KEY_LABEL = "label"
    const val KEY_PUBLISHED = "published"
    const val KEY_TYPE = "type"
    const val KEY_DEVICE_ID = "deviceId"
    const val EVENT_CONNECT = "connect"
    const val EVENT_PIP_CLOSED = "pipClosed"
    const val KEY_FULLSCREEN = "fullscreen"
    const val TARGET_APP_DETAILS = "appDetails"
    const val TARGET_VPN = "vpn"
    const val VIA_ACTIVITY = "activity"
    const val VIA_BROADCAST = "broadcast"
    const val VIA_NOT_INSTALLED = "notInstalled"
    const val OPENED_APP = "app"
    const val OPENED_STORE = "store"
    const val OPENED_WEB = "web"
    const val CODE_NO_PERMISSION = "NO_PERMISSION"
    const val CODE_NOT_AVAILABLE = "NOT_AVAILABLE"
    const val CODE_UNKNOWN_TARGET = "UNKNOWN_TARGET"
  }
}
