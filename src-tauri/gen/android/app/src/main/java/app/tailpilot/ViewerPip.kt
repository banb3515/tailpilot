package app.tailpilot

import android.app.Activity
import android.app.PictureInPictureParams
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import android.util.Rational
import androidx.annotation.RequiresApi

/**
 * 원격 화면을 보다가 앱을 벗어나면(홈, 최근 앱, 쓸어 넘기기) 화면을 작은 창(PIP)으로 남긴다
 * (docs/ARCHITECTURE.md 8절). 남길지는 [PipPolicy] 가 정하고, 여기서는 그 답을 시스템에 알린다.
 *
 * - Android 12 이상: 남길 때만 「스스로 작은 창으로 바꾸기」를 켜 둔다. 바꾸는 것은 시스템이 한다.
 * - Android 8.0~11: 사용자가 앱을 벗어나려는 순간([onUserLeaveHint])에 직접 바꾼다.
 * - 그 아래와, 작은 창이 없는 기기: 아무것도 하지 않는다.
 *
 * 화면(UI) 스레드에서만 쓴다.
 */
internal class ViewerPip(private val activity: Activity) {
  /** 시스템에 알린 값. 같은 값을 다시 알리지 않으려고 적어 둔다. */
  private data class Applied(val isOffered: Boolean, val aspect: AspectRatio)

  private val deviceSupportsPip =
    activity.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)

  /** 셸이 알려 준 값들: 호스트의 문서가 떴는가, 설정이 켜져 있는가, 원격 화면의 크기(모르면 0). */
  private var isHostDocumentShown = false
  private var isSettingOn = false
  private var streamWidth = 0
  private var streamHeight = 0

  /** 지금 WebView 에 보이는 페이지. */
  private var page = WebPage.LAUNCHER

  private var applied: Applied? = null

  private val isOffered: Boolean
    get() =
      PipPolicy.shouldOffer(
        isHostDocumentShown,
        page,
        isSettingOn,
        Build.VERSION.SDK_INT,
        deviceSupportsPip,
      )

  /** 셸이 지금 상태를 알려 왔다(`TailscalePlugin.setPictureInPicture`). */
  fun onShellState(isHostDocumentShown: Boolean, isSettingOn: Boolean, width: Int, height: Int) {
    this.isHostDocumentShown = isHostDocumentShown
    this.isSettingOn = isSettingOn
    streamWidth = width
    streamHeight = height
    apply()
  }

  /** WebView 의 페이지가 바뀌었다. 호스트의 페이지를 떠났으면 셸의 소식을 기다리지 않고 바로 거둔다. */
  fun onPageChanged(page: WebPage) {
    this.page = page
    if (page != WebPage.VIEWER) isHostDocumentShown = false
    apply()
  }

  /** 사용자가 앱을 벗어나려 한다. 시스템이 스스로 바꿔 주지 않는 버전에서는 여기서 작은 창으로 바꾼다. */
  fun onUserLeaveHint() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    if (PipPolicy.entersByItself(Build.VERSION.SDK_INT) || !isOffered) return
    attempt("작은 창으로 바꾸지 못함") { activity.enterPictureInPictureMode(params(current())) }
  }

  private fun current() = Applied(isOffered, PipPolicy.aspectRatio(streamWidth, streamHeight))

  private fun apply() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O || !deviceSupportsPip) return
    val next = current()
    if (next == applied) return
    attempt("작은 창 설정을 알리지 못함") {
      activity.setPictureInPictureParams(params(next))
      applied = next
    }
  }

  @RequiresApi(Build.VERSION_CODES.O)
  private fun params(state: Applied): PictureInPictureParams {
    val builder =
      PictureInPictureParams.Builder()
        .setAspectRatio(Rational(state.aspect.width, state.aspect.height))
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) builder.setAutoEnterEnabled(state.isOffered)
    return builder.build()
  }

  /**
   * 시스템이 거절하면 기록만 남긴다. 여기는 화면(UI) 스레드라 예외가 새면 앱이 죽는다.
   * 작은 창을 지원하지 않는 화면이면 `IllegalStateException`, 받지 않는 모양이면 `IllegalArgumentException` 이 온다.
   */
  private inline fun attempt(failure: String, action: () -> Unit) {
    try {
      action()
    } catch (e: IllegalStateException) {
      Log.w(TAG, "$failure: ${e.javaClass.simpleName}")
    } catch (e: IllegalArgumentException) {
      Log.w(TAG, "$failure: ${e.javaClass.simpleName}")
    }
  }

  private companion object {
    const val TAG = "TailPilot"
  }
}
