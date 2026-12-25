package app.tailpilot

import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import android.os.Build
import androidx.annotation.RequiresApi

/**
 * 앱 아이콘을 길게 누르면 뜨는 바로 가기 목록을 런처에 올린다(docs/ARCHITECTURE.md 8절의 「앱 바로 가기」).
 * 무엇을 올릴지는 [QuickShortcuts] 가 정한다. 바로 가기는 Android 7.1 부터 있다.
 *
 * 올린 장치의 이름과 주소는 시스템(런처)의 저장소에 남는다. 목록이 비면 모두 지운다.
 */
@RequiresApi(Build.VERSION_CODES.N_MR1)
internal class ShortcutPublisher(private val context: Context) {
  /**
   * 런처의 바로 가기를 [entries] 로 바꾸고 올린 수를 돌려준다. 여기 없는 예전 바로 가기는 지워진다.
   * 시스템이 받지 않으면(너무 자주 바꿨을 때) `IllegalStateException` 을 던진다.
   */
  fun publish(entries: List<QuickEntry>): Int {
    val manager =
      context.getSystemService(ShortcutManager::class.java)
        ?: throw IllegalStateException("이 기기에는 앱 바로 가기가 없습니다")
    val shortcuts =
      QuickShortcuts.plan(entries, manager.maxShortcutCountPerActivity).map(::shortcutOf)
    check(manager.setDynamicShortcuts(shortcuts)) { "시스템이 앱 바로 가기를 받지 않았습니다" }
    return shortcuts.size
  }

  private fun shortcutOf(spec: ShortcutSpec): ShortcutInfo =
    ShortcutInfo.Builder(context, spec.deviceId)
      .setShortLabel(spec.shortLabel)
      .setLongLabel(spec.longLabel)
      .setRank(spec.rank)
      .setIcon(Icon.createWithResource(context, WidgetLooks.shortcutIcon(spec.os)))
      .setIntent(connectIntent(spec.deviceId))
      .build()

  /**
   * 이 앱의 화면을 직접 가리키는 인텐트. 화면이 떠 있으면 그 화면이 받고(`singleTask`), 없으면 앱이 켜진다.
   * 지금 떠 있는 것을 지우는 표시(`CLEAR_TASK`)는 넣지 않는다. 넣으면 보고 있던 원격 화면이 끊긴다.
   */
  private fun connectIntent(deviceId: String): Intent =
    Intent(QuickShortcuts.ACTION_CONNECT)
      .setClass(context, MainActivity::class.java)
      .putExtra(QuickShortcuts.EXTRA_DEVICE_ID, deviceId)
}
