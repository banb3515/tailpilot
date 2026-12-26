package app.tailpilot

import java.util.Calendar
import java.util.TimeZone

/** Tailscale 에 할 수 있는 일. 어디에 단추로 둘지는 크기에 따라 다르다([WidgetPlans]). */
internal enum class HeaderAction {
  /** Tailscale 앱에 연결을 요청한다. */
  CONNECT,

  /** Play 스토어의 Tailscale 화면을 연다. */
  INSTALL,
}

/** 위젯의 머리글: Tailscale 의 상태와, 그 상태에서 할 수 있는 일(없으면 `null`). */
internal data class WidgetHeader(val state: TailscaleState, val action: HeaderAction?)

/** 장치가 없을 때 그 자리에 보이는 안내. */
internal enum class WidgetNotice {
  /** Tailscale 이 꺼져 있다. 켜 달라고 요청할 수 있다. */
  TAILSCALE_OFF,

  /** Tailscale 앱이 없다. 설치 화면을 열 수 있다. */
  TAILSCALE_NOT_INSTALLED,

  /** 목록을 한 번도 받지 못했다. 앱을 열어 보라고 권한다. */
  NEVER_LOADED,

  /** 확인했는데 지금 연결할 수 있는 장치가 없다. */
  NO_DEVICES,
}

/** 머리글 아래에 보이는 것: 장치의 타일이거나 안내 하나. */
internal sealed class WidgetBody {
  data class Notice(val notice: WidgetNotice) : WidgetBody()

  data class Devices(val rows: List<WidgetRow>) : WidgetBody()
}

/** 목록을 확인한 시각을 어떻게 적을지. 새 목록에는 적지 않는다([WidgetModels.showsStamp]). */
internal enum class Stamp {
  /** 목록이 없다. 적을 시각도 없다. */
  NONE,

  /** 오늘 확인했다. 시각을 적는다(「18:40」, 「오후 6:40」). */
  TIME,

  /** 다른 날에 확인했다. 시각만으로는 언제의 것인지 알 수 없어 날짜를 적는다(「12월 24일」). */
  DATE,
}

/** 앱 데이터에 적어 두는 것: 마지막으로 확인된 목록과, 그 뒤의 확인이 끝나지 못했는지. */
internal data class WidgetStored(val snapshot: WidgetSnapshot?, val lastCheckFailed: Boolean)

/** 앱 없이 장치를 다시 확인한 결과(네이티브 함수의 답). */
internal sealed class WidgetReply {
  data class Checked(val rows: List<WidgetRow>, val checkedAtMillis: Long) : WidgetReply()

  /** 시간 안에 끝나지 않았다. */
  object TimedOut : WidgetReply()

  /** 시작하지도 못했다. [reason] 은 종류를 가리키는 짧은 글자이고 기록에만 쓴다. */
  data class Failed(val reason: String) : WidgetReply()
}

/**
 * 위젯이 무엇을 보일지 정하는 규칙(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 화면을 건드리지 않는 계산만 둔다.
 */
internal object WidgetModels {
  /**
   * 앱 없이 장치를 다시 확인할 때 주는 시간(밀리초). 확인은 위젯의 리시버가 붙잡아 둔 동안에 도는데,
   * 시스템은 60초 안에 끝나지 않는 리시버의 앱을 응답 없음으로 죽인다. Rust 쪽은 이보다 길게 달라고 해도 25초에서 끊는다.
   */
  const val CHECK_LIMIT_MILLIS = 20_000L

  /**
   * 새로 고침을 누른 뒤 도는 표시를 보이는 가장 짧은 시간(밀리초). 확인은 보통 0.1~0.2초에 끝난다. 그대로 다시 그리면
   * 표시가 깜빡이기만 해서 눌렸는지 알 수 없고, 목록이 그대로면 달라지는 것이 없다.
   */
  const val MIN_BUSY_MILLIS = 700L

  /** 홈 화면이 줄여 그리는 만큼 키워 그릴 때의 상한. 이보다 심하게 줄이는 홈 화면은 본 적이 없다. */
  const val MAX_CONTENT_SCALE = 2f

  /**
   * 목록을 새것으로 보는 동안. 위젯은 30분마다 스스로 다시 확인하므로(`updatePeriodMillis`) 그보다 조금 길게 둔다.
   * 이보다 오래됐거나 다시 확인하지 못했으면 목록을 확인한 시각을 새로 고침 단추 옆에 보인다.
   */
  const val FRESH_FOR_MILLIS = 40 * 60_000L

  /** 위젯의 내용을 키워 그리게 하는 호출(`setScaleX` 등)을 `RemoteViews` 로 보낼 수 있게 된 Android 12. */
  private const val SCALABLE_SDK = 31

  /** 연결됐으면 버튼이 없고, 꺼져 있으면 연결을, 앱이 없으면 설치를 권한다. 읽지 못했으면 아무것도 권하지 않는다. */
  fun header(state: TailscaleState): WidgetHeader =
    WidgetHeader(
      state,
      when (state) {
        TailscaleState.OFF -> HeaderAction.CONNECT
        TailscaleState.NOT_INSTALLED -> HeaderAction.INSTALL
        TailscaleState.CONNECTED,
        TailscaleState.UNKNOWN -> null
      },
    )

  /**
   * 장치가 있으면 Tailscale 이 어떻든 그 장치를 보인다(같은 네트워크의 장치는 Tailscale 없이도 닿는다).
   * 없으면 까닭 하나를 고른다. Tailscale 을 쓸 수 없는 것이 가장 그럴듯하고, 바로 할 수 있는 일이 있다.
   */
  fun body(state: TailscaleState, snapshot: WidgetSnapshot?): WidgetBody {
    val rows = snapshot?.rows.orEmpty()
    if (rows.isNotEmpty()) return WidgetBody.Devices(rows)
    return WidgetBody.Notice(
      when {
        state == TailscaleState.OFF -> WidgetNotice.TAILSCALE_OFF
        state == TailscaleState.NOT_INSTALLED -> WidgetNotice.TAILSCALE_NOT_INSTALLED
        snapshot == null -> WidgetNotice.NEVER_LOADED
        else -> WidgetNotice.NO_DEVICES
      }
    )
  }

  /** 방금(지금으로부터 [FRESH_FOR_MILLIS] 안에) 확인한 목록인가. 시계가 뒤로 갔으면 알 수 없으므로 아니라고 본다. */
  fun isFresh(checkedAtMillis: Long, nowMillis: Long): Boolean =
    nowMillis - checkedAtMillis in 0..FRESH_FOR_MILLIS

  /**
   * 목록을 확인한 시각을 보일 것인가. 새 목록에는 보이지 않고, 오래됐거나 다시 확인하지 못한 목록에만 보인다.
   * 위젯은 스스로 다시 그려지지 않는다. 그려질 때(30분마다의 갱신, 새로 고침, 크기 바꾸기)의 시각으로 정한다.
   */
  fun showsStamp(stored: WidgetStored, nowMillis: Long): Boolean {
    val checkedAt = stored.snapshot?.checkedAtMillis ?: return false
    return stored.lastCheckFailed || !isFresh(checkedAt, nowMillis)
  }

  /** [checkedAtMillis] 가 [zone] 에서 오늘이면 시각을, 다른 날이면 날짜를 적는다. */
  fun stamp(checkedAtMillis: Long?, nowMillis: Long, zone: TimeZone): Stamp {
    checkedAtMillis ?: return Stamp.NONE
    return if (dayOf(checkedAtMillis, zone) == dayOf(nowMillis, zone)) Stamp.TIME else Stamp.DATE
  }

  /** 앱이 방금 확인해 보낸 목록. 앞선 실패 표시는 지운다. */
  fun fromApp(rows: List<WidgetRow>, checkedAtMillis: Long): WidgetStored =
    WidgetStored(WidgetSnapshot(rows, checkedAtMillis), lastCheckFailed = false)

  /**
   * 확인이 끝난 뒤에 적어 둘 것. 끝까지 돈 확인만 목록을 바꾼다. 끝나지 못한 확인은 앞서 알던 목록과 그 시각을
   * 그대로 두고 실패했다고만 적는다. 빈 목록으로 바꾸면 「연결할 수 있는 장치가 없습니다」가 확인된 사실처럼 보인다.
   */
  fun afterCheck(before: WidgetStored, reply: WidgetReply): WidgetStored =
    when (reply) {
      is WidgetReply.Checked -> fromApp(reply.rows, reply.checkedAtMillis)
      WidgetReply.TimedOut,
      is WidgetReply.Failed -> before.copy(lastCheckFailed = true)
    }

  /**
   * 위젯의 내용을 몇 배로 그릴지. 보통은 1 이다.
   *
   * Galaxy 의 홈 화면은 칸이 촘촘한 격자에서 다른 앱의 위젯을 통째로 줄여 그린다(위젯 옵션의 `hsResizeRatio`.
   * 5칸 격자에서 0.8 이었고, Galaxy 의 기본 위젯은 1.0 이었다). 그대로 두면 글자, 단추, 모서리가 모두 그만큼 작아져
   * 옆의 기본 위젯과 크기가 어긋난다. 그 비율의 역수만큼 키워 그리면 화면에서는 본디 치수가 된다.
   * [resizeRatio] 를 모르거나(다른 런처) 말이 안 되는 값이면, 또는 키워 그릴 수 없는 Android 면 1 이다.
   */
  fun contentScale(resizeRatio: Float?, sdkInt: Int): Float {
    val isShrunk = resizeRatio != null && resizeRatio > 0f && resizeRatio < 1f
    if (!isShrunk || sdkInt < SCALABLE_SDK) return 1f
    return (1f / resizeRatio).coerceAtMost(MAX_CONTENT_SCALE)
  }

  /**
   * 장치를 다시 확인할 것인가. 한 번에 하나만 돌리고, 쓸 수 있는 네트워크가 없으면 돌리지 않는다.
   * 네트워크가 막혀 있을 때(절전, 비행기 모드) 돌리면 모든 장치가 닿지 않는 것으로 나와 목록이 빈다.
   */
  fun shouldCheck(hasNetwork: Boolean, isChecking: Boolean): Boolean = hasNetwork && !isChecking

  /**
   * 확인이 끝난 뒤, 다시 그리기 전에 도는 표시를 더 보여 둘 시간(밀리초). [elapsedMillis] 는 도는 표시를 그린 뒤로 흐른
   * 시간이다. 사용자가 새로 고침을 누른 것([byUser])만 [MIN_BUSY_MILLIS] 를 채운다. 위젯의 갱신이나 VPN 이 켜졌다는
   * 알림으로 돈 확인은 기다리는 사람이 없으니 늦추지 않는다. 이미 그만큼 걸린 확인도 늦추지 않으므로, 기다림을 더해도
   * 누른 뒤로 [MIN_BUSY_MILLIS] 를 넘기지 않는다. 시계가 뒤로 간 것처럼 보여도 그보다 길게 기다리지 않는다.
   */
  fun busyHoldMillis(byUser: Boolean, elapsedMillis: Long): Long =
    if (byUser) (MIN_BUSY_MILLIS - elapsedMillis.coerceAtLeast(0L)).coerceAtLeast(0L) else 0L

  private fun dayOf(millis: Long, zone: TimeZone): Pair<Int, Int> {
    val calendar = Calendar.getInstance(zone).apply { timeInMillis = millis }
    return calendar.get(Calendar.YEAR) to calendar.get(Calendar.DAY_OF_YEAR)
  }
}
