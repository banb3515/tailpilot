package app.tailpilot

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import androidx.annotation.RequiresApi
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
 * 다른 앱인 Tailscale 의 상태나 계정은 읽을 수 없다. 여기서 하는 일은 열셋뿐이다.
 * Tailscale 을 살피고 부르는 일 자체는 [TailscaleApp] 에 있고(홈 화면 위젯과 같이 쓴다), 여기서는 답의 모양만 맞춘다.
 * - [tailscaleStatus]: Tailscale 앱이 설치돼 있는지, 켜져 있는 VPN 이 Tailscale 것으로 보이는지 본다.
 * - [tailscaleConnect]: Tailscale 앱에 VPN 연결을 요청한다.
 * - [tailscaleOpenApp]: Tailscale 앱을 연다. 설치돼 있지 않으면 Play 스토어의 Tailscale 화면을 연다.
 * - [openSettingsTarget]: 이 앱의 정보 화면이나 VPN 설정을 연다.
 * - [setViewerFullscreen]: Viewer 의 전체 화면에 맞춰 시스템 막대를 숨기거나 되돌린다.
 * - [setPictureInPicture]: 원격 화면을 작은 창(PIP)으로 남길지 정하는 데 쓰는 지금 상태를 화면에 넘긴다.
 * - [setOpenCover]: 연결하는 동안 WebView 를 가리는 화면을 올리거나 내린다.
 * - [notifyOpenFailed]: 보고 있던 화면을 그대로 둔 채, 다른 장치에 연결하지 못했다고 잠깐 알린다.
 * - [setShortcuts]: 앱 아이콘을 길게 누르면 뜨는 바로 가기를 바로 연결할 수 있는 장치들로 바꾼다.
 * - [setWidgetEntries]: 홈 화면 위젯이 보일 장치 목록을 적어 두고 위젯을 다시 그린다.
 * - [widgetPinSupport], [requestPinWidget]: 홈 화면이 앱의 요청으로 위젯을 놓아 주는지 보고, 놓아 달라고 요청한다.
 * - [setEventHandler]: 화면에서 생긴 일(바로 가기·위젯의 연결 요청, 작은 창 닫힘, 연결 그만두기)을 Rust 로 보낼
 *   통로를 받는다.
 *
 * 아무것도 스스로 하지 않는다. 연결 요청과 화면 열기는 사용자가 첫 화면에서 눌렀을 때만, 전체 화면은
 * Viewer 에서 눌렀을 때만 온다. 명령은 모두 화면(UI) 스레드에서 돌고, 그 자리에서 바로 답한다.
 * 가림 화면을 내리는 [setOpenCover] 만은 가림 화면이 실제로 사라진 뒤에 답한다.
 */
@TauriPlugin
class TailscalePlugin(private val activity: Activity) : Plugin(activity) {
  private val tailscale = TailscaleApp(activity.applicationContext)

  /** 마지막으로 띄운 「연결하지 못했습니다」 토스트. 다음 것을 띄울 때 거둬서 하나만 보이게 한다. */
  private var openFailedToast: Toast? = null

  /** 답: `{ installed, versionName, vpnActive, vpnLooksLikeTailscale }`. */
  @Command
  fun tailscaleStatus(invoke: Invoke) {
    val facts =
      try {
        tailscale.facts()
      } catch (e: SecurityException) {
        // ACCESS_NETWORK_STATE 가 매니페스트에서 빠졌을 때만 온다.
        invoke.reject("VPN 상태를 읽을 권한이 없습니다", CODE_NO_PERMISSION, e)
        return
      }
    val result = JSObject()
    result.put("installed", facts.installed)
    result.put("versionName", facts.versionName ?: JSONObject.NULL)
    result.put("vpnActive", facts.vpnActive)
    result.put("vpnLooksLikeTailscale", facts.vpnLooksLikeTailscale)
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
      when (tailscale.requestConnect()) {
        ConnectRoute.ACTIVITY -> VIA_ACTIVITY
        ConnectRoute.BROADCAST -> VIA_BROADCAST
        ConnectRoute.NOT_INSTALLED -> VIA_NOT_INSTALLED
      }
    invoke.resolve(JSObject().put("via", via))
  }

  /** 답: `{ opened }`. `app`(Tailscale 앱), `store`(Play 스토어 앱), `web`(브라우저의 Play 스토어) 가운데 하나다. */
  @Command
  fun tailscaleOpenApp(invoke: Invoke) {
    val opened =
      when (tailscale.open()) {
        OpenedTarget.APP -> OPENED_APP
        OpenedTarget.STORE -> OPENED_STORE
        OpenedTarget.WEB -> OPENED_WEB
        null -> {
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
   * 인자: `{ shown, name }`. 답은 없다. 연결하는 동안 WebView 를 가리는 화면([OpenCover])을 올리거나(`shown`
   * 이 참) 내린다. `name` 은 가림 화면에 보일 장치 이름이고, 내릴 때는 `null` 이다.
   *
   * 올릴 때는 가림 화면이 화면에 붙은 뒤에 답한다. 셸은 이 답을 받고 나서 WebView 를 호스트로 보낸다.
   * 내릴 때는 밑의 페이지가 그려져 가림 화면이 실제로 사라진 뒤에 답한다(길어야 1초). 그 사이에 다시 올리라는
   * 요청이 오면 내리지 않고, 기다리던 답도 그때 돌려준다.
   *
   * 화면이 없거나 `shown` 을 읽을 수 없으면 거절한다. 어느 쪽인지 짐작해서 움직이면, 가려야 할 때 가리지
   * 않거나 내려야 할 때 올리게 된다.
   */
  @Command
  fun setOpenCover(invoke: Invoke) {
    val screen = MainActivity.current.get()
    if (screen == null) {
      invoke.reject("화면을 찾을 수 없습니다", CODE_NOT_AVAILABLE)
      return
    }
    val args = invoke.getArgs()
    val shown = args.opt(ARG_SHOWN) as? Boolean
    if (shown == null) {
      invoke.reject("가림 화면을 올릴지 내릴지 읽을 수 없습니다", CODE_INVALID_ARGUMENT)
      return
    }
    try {
      screen.setOpenCover(shown, args.getString(ARG_NAME, null)) { invoke.resolve() }
    } catch (e: RuntimeException) {
      // 뷰를 만들거나 붙이다 난 예외다. 반쯤 올라간 가림 화면이 남지 않게 치우고 셸에 알린다.
      screen.dropOpenCover()
      invoke.reject("가림 화면을 바꾸지 못했습니다", CODE_NOT_AVAILABLE, e)
    }
  }

  /**
   * 인자: `{ name }`. 답은 없다. 다른 장치의 화면을 보는 중에 위젯이나 앱 바로 가기로 고른 장치에 닿지 못했을 때,
   * 보고 있던 화면을 그대로 둔 채 그 장치에 연결하지 못했다고 잠깐 알린다(토스트 하나). `name` 은 그 장치의 이름이다.
   */
  @Command
  fun notifyOpenFailed(invoke: Invoke) {
    val name = OpenCoverRule.shownName(invoke.getArgs().getString(ARG_NAME, null))
    if (name == null) {
      invoke.reject("알릴 장치의 이름이 없습니다", CODE_INVALID_ARGUMENT)
      return
    }
    // 액티비티가 다시 만들어진 뒤에는 이 플러그인이 받은 액티비티가 사라진 것이다. 지금 화면이 있으면 그쪽을 쓴다.
    val context = MainActivity.current.get() ?: activity
    openFailedToast?.cancel()
    val toast = Toast.makeText(context, context.getString(R.string.open_failed_toast, name), Toast.LENGTH_SHORT)
    openFailedToast = toast
    toast.show()
    invoke.resolve()
  }

  /**
   * 인자: `{ entries: [{ id, label, os }] }`. 답: `{ published }`, 런처에 올린 바로 가기의 수다.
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
   * 인자: `{ entries: [{ id, label, os }], checkedAt }`. 답은 없다. `checkedAt` 은 그 목록을 확인한 시각(unix 밀리초)이다.
   * 앱 데이터에 적어 두고 놓여 있는 위젯을 모두 다시 그린다. 놓인 위젯이 없어도 적어 둔다. 나중에 놓을 때 바로 보인다.
   * 그릴 때 켜진 VPN 이 보이지 않으면 VPN 이 켜질 때의 알림도 걸어 둔다. 놓인 위젯이 없으면 걸지 않는다.
   */
  @Command
  fun setWidgetEntries(invoke: Invoke) {
    val checkedAt = invoke.getArgs().optLong(ARG_CHECKED_AT, System.currentTimeMillis())
    val context = activity.applicationContext
    WidgetStore(context).save(WidgetModels.fromApp(WidgetEntries.rows(entriesArgument(invoke)), checkedAt))
    WidgetRenderer.renderAll(context)
    WidgetRefresher.keepWatch(context)
    invoke.resolve()
  }

  /** 답: `{ supported }`. 홈 화면이 앱의 요청으로 위젯을 놓아 주는가. Android 8.0 부터 있는 기능이다. */
  @Command
  fun widgetPinSupport(invoke: Invoke) {
    val supported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && canPinWidget()
    invoke.resolve(JSObject().put(KEY_SUPPORTED, supported))
  }

  /**
   * 답: `{ requested }`. 홈 화면에 위젯을 놓아 달라고 요청한다. 받았으면 홈 화면이 확인 창을 띄우고,
   * 놓을지는 거기서 사용자가 정한다. 지원하지 않는 홈 화면이면 아무 일도 없이 거짓을 답한다.
   */
  @Command
  fun requestPinWidget(invoke: Invoke) {
    val requested = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && canPinWidget() && pinWidget()
    invoke.resolve(JSObject().put(KEY_REQUESTED, requested))
  }

  @RequiresApi(Build.VERSION_CODES.O)
  private fun canPinWidget(): Boolean =
    AppWidgetManager.getInstance(activity).isRequestPinAppWidgetSupported

  /** 홈 화면이 요청을 받았으면 `true`. 앱이 앞에 있지 않으면 시스템이 거절한다(버튼은 목록 화면에 있어 드문 일이다). */
  @RequiresApi(Build.VERSION_CODES.O)
  private fun pinWidget(): Boolean =
    try {
      AppWidgetManager.getInstance(activity)
        .requestPinAppWidget(ComponentName(activity, DevicesWidget::class.java), null, null)
    } catch (_: IllegalStateException) {
      false
    }

  /**
   * 인자: `{ handler }`. 답은 없다. 화면에서 생긴 일을 이 통로로 Rust 에 알린다.
   * - `{ type: "connect", deviceId }`: 앱 바로 가기나 홈 화면 위젯으로 온 연결 요청.
   * - `{ type: "pipClosed" }`: 원격 화면을 담은 작은 창을 사용자가 치웠다.
   * - `{ type: "openCancelled" }`: 연결하는 동안의 가림 화면에서 사용자가 그만뒀다(뒤로 가기, 「취소」).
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

  /** 칸의 이름과 값은 [ShellEvent.fields] 가 정한다. Rust 쪽(`ScreenEvent`)과 맞춘 것이다. */
  private fun eventJson(event: ShellEvent): JSObject =
    event.fields.entries.fold(JSObject()) { json, (key, value) -> json.put(key, value) }

  /** `entries` 칸의 장치들. 모양이 다른 항목은 건너뛴다. */
  private fun entriesArgument(invoke: Invoke): List<QuickEntry> {
    val entries = invoke.getArgs().optJSONArray(ARG_ENTRIES) ?: return emptyList()
    return (0 until entries.length()).mapNotNull { index ->
      val entry = entries.optJSONObject(index) ?: return@mapNotNull null
      QuickEntry(entry.optString(KEY_ID), entry.optString(KEY_LABEL), DeviceOs.of(entry.optString(KEY_OS)))
    }
  }

  private fun targetArgument(invoke: Invoke): String? =
    try {
      invoke.getArgs().getString(ARG_TARGET, null)
    } catch (_: JSONException) {
      null
    }

  /**
   * OS 의 설정 화면을 연다. 받을 화면이 없거나 열 권한이 없으면 `false`.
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
    // 아래 글자들은 Rust 쪽(`android_bridge.rs`)과 맞춘 값이다.
    const val ARG_TARGET = "target"
    const val ARG_ON = "on"
    const val ARG_HOST_SHOWN = "hostShown"
    const val ARG_ENABLED = "enabled"
    const val ARG_WIDTH = "width"
    const val ARG_HEIGHT = "height"
    const val ARG_SHOWN = "shown"
    const val ARG_NAME = "name"
    const val ARG_ENTRIES = "entries"
    const val ARG_CHECKED_AT = "checkedAt"
    const val KEY_ID = "id"
    const val KEY_LABEL = "label"
    const val KEY_OS = "os"
    const val KEY_PUBLISHED = "published"
    const val KEY_SUPPORTED = "supported"
    const val KEY_REQUESTED = "requested"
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
    const val CODE_INVALID_ARGUMENT = "INVALID_ARGUMENT"
  }
}
