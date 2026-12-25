package app.tailpilot

import android.content.Context
import androidx.core.content.edit
import org.json.JSONException
import org.json.JSONObject

/**
 * 위젯이 보일 목록을 앱 데이터에 적어 둔다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 적는 것은 장치의 이름과 id(주소)와 OS, 그 목록을 확인한 시각, 마지막 확인이 끝나지 못했는지뿐이다. 접속 코드는 없다.
 * 이 앱만 읽을 수 있는 설정 파일이고, 앱 데이터는 백업에도 넣지 않는다(매니페스트의 `allowBackup`).
 * 쓰는 쪽은 둘이다: 앱이 떠 있을 때의 플러그인과, 앱 없이 다시 확인하는 위젯의 일꾼 스레드.
 */
internal class WidgetStore(context: Context) {
  private val preferences =
    context.applicationContext.getSharedPreferences(FILE_NAME, Context.MODE_PRIVATE)

  fun load(): WidgetStored {
    val isLoaded = preferences.contains(KEY_CHECKED_AT)
    val rows =
      (0 until preferences.getInt(KEY_COUNT, 0).coerceIn(0, WidgetEntries.MAX_ROWS)).mapNotNull { index ->
        val id = preferences.getString(KEY_ID + index, null) ?: return@mapNotNull null
        val name = preferences.getString(KEY_NAME + index, null) ?: return@mapNotNull null
        QuickEntry(id, name, DeviceOs.of(preferences.getString(KEY_OS + index, null)))
      }
    val snapshot =
      if (isLoaded) WidgetSnapshot(WidgetEntries.rows(rows), preferences.getLong(KEY_CHECKED_AT, 0L))
      else null
    return WidgetStored(snapshot, preferences.getBoolean(KEY_FAILED, false))
  }

  /** 통째로 바꿔 적는다. 앞서 적어 둔 줄은 남기지 않는다. */
  fun save(stored: WidgetStored) {
    preferences.edit {
      clear()
      putBoolean(KEY_FAILED, stored.lastCheckFailed)
      val snapshot = stored.snapshot ?: return@edit
      putLong(KEY_CHECKED_AT, snapshot.checkedAtMillis)
      putInt(KEY_COUNT, snapshot.rows.size)
      snapshot.rows.forEachIndexed { index, row ->
        putString(KEY_ID + index, row.deviceId)
        putString(KEY_NAME + index, row.name)
        // OS 를 모르는 장치는 적지 않는다. 읽을 때 없는 칸은 모르는 장치가 된다.
        putString(KEY_OS + index, row.os.wire)
      }
    }
  }

  private companion object {
    const val FILE_NAME = "home_widget"
    const val KEY_CHECKED_AT = "checkedAt"
    const val KEY_FAILED = "lastCheckFailed"
    const val KEY_COUNT = "count"
    const val KEY_ID = "id."
    const val KEY_NAME = "name."
    const val KEY_OS = "os."
  }
}

/**
 * 네이티브 함수(`WidgetNative.refresh`)의 답을 읽는다. 모양은 Rust 의 `android_widget.rs` 가 정한다.
 * 읽을 수 없는 답은 실패로 본다. 목록을 지어내지 않는다.
 */
internal object WidgetReplies {
  private const val KEY_STATUS = "status"
  private const val KEY_REASON = "reason"
  private const val KEY_CHECKED_AT = "checkedAt"
  private const val KEY_ENTRIES = "entries"
  private const val KEY_ID = "id"
  private const val KEY_LABEL = "label"
  private const val KEY_OS = "os"
  private const val STATUS_OK = "ok"
  private const val STATUS_TIMED_OUT = "timedOut"

  /** 답이 없거나(`null`) 모양이 다를 때의 까닭. 기록에만 쓴다. */
  private const val REASON_UNREADABLE = "reply"
  private const val REASON_UNKNOWN = "unknown"

  fun parse(text: String?): WidgetReply {
    text ?: return WidgetReply.Failed(REASON_UNREADABLE)
    return try {
      val reply = JSONObject(text)
      when (reply.getString(KEY_STATUS)) {
        STATUS_OK -> checked(reply)
        STATUS_TIMED_OUT -> WidgetReply.TimedOut
        else -> WidgetReply.Failed(reply.optString(KEY_REASON, REASON_UNKNOWN))
      }
    } catch (_: JSONException) {
      WidgetReply.Failed(REASON_UNREADABLE)
    }
  }

  private fun checked(reply: JSONObject): WidgetReply {
    val entries = reply.getJSONArray(KEY_ENTRIES)
    val rows =
      (0 until entries.length()).mapNotNull { index ->
        val entry = entries.optJSONObject(index) ?: return@mapNotNull null
        QuickEntry(entry.optString(KEY_ID), entry.optString(KEY_LABEL), DeviceOs.of(entry.optString(KEY_OS)))
      }
    return WidgetReply.Checked(WidgetEntries.rows(rows), reply.getLong(KEY_CHECKED_AT))
  }
}
