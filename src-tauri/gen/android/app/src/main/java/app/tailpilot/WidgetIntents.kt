package app.tailpilot

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.net.toUri

/**
 * 위젯의 누르는 자리에 거는 인텐트(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 * 받는 쪽은 모두 이 앱의 화면이나 리시버로 못박혀 있다. 실어 보내는 값은 연결할 장치의 id 하나뿐이다.
 */
internal object WidgetIntents {
  /** TailPilot 을 연다. 떠 있으면 그 화면이 앞으로 온다(`singleTask`). */
  fun openApp(context: Context): PendingIntent {
    val intent =
      Intent(Intent.ACTION_MAIN)
        .addCategory(Intent.CATEGORY_LAUNCHER)
        .setClass(context, MainActivity::class.java)
    return PendingIntent.getActivity(context, REQUEST_OPEN_APP, intent, fixedFlags())
  }

  /**
   * 목록의 타일을 눌렀을 때의 틀: 앱 바로 가기와 같은 연결 인텐트다. 런처가 누른 타일의 장치 id([WidgetActions.rowExtra])를
   * 채워 넣는다. 받는 화면과 동작이 정해져 있어 다른 곳으로 가지 않고, 채워진 id 는 셸이 아는 장치인지 다시 확인한다.
   */
  fun connectTemplate(context: Context): PendingIntent {
    val flags = WidgetActions.pendingFlags(Build.VERSION.SDK_INT, isFilledIn = true)
    return PendingIntent.getActivity(context, REQUEST_CONNECT, connectIntent(context), flags)
  }

  /**
   * 목록이 아닌 자리(한 줄짜리 위젯의 칩, 가장 작은 위젯)에서 그 장치에 연결한다. 내용이 정해져 있어 누구도 바꾸지 못한다.
   * [slot] 은 그 자리의 번호다. 자리마다 다른 `PendingIntent` 여야 서로의 장치 id 를 덮어쓰지 않는다.
   */
  fun connectTo(context: Context, row: WidgetRow, slot: Int): PendingIntent {
    val (key, deviceId) = WidgetActions.rowExtra(row)
    val intent = connectIntent(context).putExtra(key, deviceId)
    return PendingIntent.getActivity(context, REQUEST_SLOT_BASE + slot, intent, fixedFlags())
  }

  fun refresh(context: Context): PendingIntent =
    PendingIntent.getBroadcast(context, REQUEST_REFRESH, refreshIntent(context), fixedFlags())

  /** 화면 없는 액티비티([TailscaleRequestActivity])를 거친다. 다른 앱의 화면은 액티비티에서 여는 것이 확실하다. */
  fun askTailscale(context: Context): PendingIntent {
    val intent = Intent(context, TailscaleRequestActivity::class.java)
    return PendingIntent.getActivity(context, REQUEST_TAILSCALE, intent, fixedFlags())
  }

  /** 위젯의 리시버에게만 가는 새로 고침 요청. 실어 보내는 값은 없다. */
  fun refreshIntent(context: Context): Intent =
    Intent(WidgetActions.ACTION_REFRESH).setClass(context, DevicesWidget::class.java)

  /** Tailscale 앱에 연결을 요청했으니 VPN 이 켜지는지 지켜보라는, 위젯의 리시버에게만 가는 알림. */
  fun tailscaleRequestedIntent(context: Context): Intent =
    Intent(WidgetActions.ACTION_TAILSCALE_REQUESTED).setClass(context, DevicesWidget::class.java)

  /**
   * VPN 이 켜지면 시스템이 보내게 걸어 두는 것([WidgetVpnWatch]). 위젯의 리시버에게만 간다.
   * 시스템은 보낼 때 켜진 네트워크를 실어 주려 하지만 쓰지 않으므로 바꿀 수 없게 만든다. 그러면 실어 준 값은 버려지고
   * 적어 둔 인텐트만 온다(AOSP 의 `PendingIntentRecord`). 시스템은 걸어 둔 알림을 이 인텐트가 같은지로 가린다.
   */
  fun vpnUp(context: Context): PendingIntent =
    PendingIntent.getBroadcast(context, REQUEST_VPN_UP, vpnUpIntent(context), fixedFlags())

  /** VPN 이 켜졌으니 장치를 다시 확인하라는, 위젯의 리시버에게만 가는 알림. 실어 보내는 값은 없다. */
  fun vpnUpIntent(context: Context): Intent =
    Intent(WidgetActions.ACTION_VPN_UP).setClass(context, DevicesWidget::class.java)

  /** 목록에 타일을 대 주는 서비스. 타일의 모양은 주소에 적어 보낸다(모양마다 다른 목록이 된다). */
  fun tiles(context: Context, look: TileLook): Intent =
    Intent(context, WidgetRowsService::class.java).setData(WidgetTiles.encode(look).toUri())

  private fun connectIntent(context: Context): Intent =
    Intent(WidgetActions.ROW_ACTION).setClass(context, MainActivity::class.java)

  private fun fixedFlags(): Int = WidgetActions.pendingFlags(Build.VERSION.SDK_INT, isFilledIn = false)

  // PendingIntent 를 서로 가리는 번호. 같은 번호에 같은 인텐트면 앞의 것을 고쳐 쓴다.
  private const val REQUEST_OPEN_APP = 1
  private const val REQUEST_CONNECT = 2
  private const val REQUEST_REFRESH = 3
  private const val REQUEST_TAILSCALE = 4
  private const val REQUEST_VPN_UP = 5
  private const val REQUEST_SLOT_BASE = 10
}
