package app.tailpilot

import android.app.Activity
import android.app.DownloadManager
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.util.Log
import android.webkit.CookieManager
import android.webkit.DownloadListener
import android.webkit.MimeTypeMap
import android.webkit.WebView
import android.widget.Toast

/**
 * 호스트가 내주는 파일을 받는다. WebView 는 파일을 스스로 저장하지 않고 여기로 알리기만 한다.
 *
 * 호스트(TailRemote)의 Viewer 는 `/api/files/download?token=…` 링크를 눌러 파일을 받게 하고, 호스트는
 * `Content-Disposition: attachment` 로 답한다. WebView 는 그 답의 머리글까지만 읽고 멈춘 뒤 여기를
 * 부르므로, 같은 주소를 시스템의 다운로드 관리자에게 다시 받게 한다. 받는 동안과 끝났을 때는
 * 시스템이 알림을 띄운다(이 앱의 알림 권한은 필요 없다).
 *
 * 저장하는 곳은 저장소 권한 없이 쓸 수 있는 곳이다.
 * - Android 10 이상: 기기의 「다운로드」 폴더.
 * - Android 7~9: 이 앱의 외부 저장소 안 `Download` 폴더. 이 버전들에서 공용 「다운로드」 폴더에 쓰려면
 *   저장소 권한을 물어야 해서 쓰지 않는다.
 *
 * 주소와 쿠키는 기록(logcat)에 남기지 않는다. 주소에는 파일마다의 토큰이, 쿠키에는 접속 코드가 들어 있다.
 */
internal class ViewerDownloads(private val activity: Activity, private val webView: WebView) :
  DownloadListener {
  override fun onDownloadStart(
    url: String?,
    userAgent: String?,
    contentDisposition: String?,
    mimeType: String?,
    contentLength: Long,
  ) {
    if (url == null || !DownloadPolicy.allows(url, webView.url)) {
      Log.w(TAG, "이 호스트가 직접 주지 않는 파일의 다운로드를 막음")
      toast(activity.getString(R.string.download_blocked))
      return
    }
    val name = DownloadName.of(contentDisposition, url)
    try {
      enqueue(url, userAgent, mimeType, name)
      toast(activity.getString(R.string.download_started, name))
    } catch (e: IllegalArgumentException) {
      fail(e)
    } catch (e: IllegalStateException) {
      fail(e)
    } catch (e: SecurityException) {
      fail(e)
    }
  }

  private fun enqueue(url: String, userAgent: String?, serverMimeType: String?, name: String) {
    val request =
      DownloadManager.Request(Uri.parse(url))
        .setTitle(name)
        .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
    // LAN 모드의 호스트는 접속 코드로 받은 쿠키가 있어야 파일을 내준다.
    CookieManager.getInstance().getCookie(url)?.let { request.addRequestHeader(HEADER_COOKIE, it) }
    userAgent?.let { request.addRequestHeader(HEADER_USER_AGENT, it) }
    mimeTypeFor(name, serverMimeType)?.let(request::setMimeType)
    // 아래 두 함수는 이름을 이미 인코딩된 경로로 붙인다. 그대로 넘기면 이름의 `#`, `?`, `%` 가 주소의
    // 일부로 읽혀 이름이 잘리거나 바뀌므로 인코딩해서 넘긴다.
    val encodedName = Uri.encode(name)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, encodedName)
    } else {
      request.setDestinationInExternalFilesDir(activity, Environment.DIRECTORY_DOWNLOADS, encodedName)
    }
    val manager =
      activity.getSystemService(Context.DOWNLOAD_SERVICE) as? DownloadManager
        ?: throw IllegalStateException("이 기기에 다운로드 관리자가 없음")
    manager.enqueue(request)
  }

  /**
   * 호스트는 어떤 파일이든 `application/octet-stream` 으로 보낸다. 그대로 두면 받은 파일을 알림에서 열 때
   * 맞는 앱이 뜨지 않으므로, 그럴 때는 확장자로 종류를 정한다.
   */
  private fun mimeTypeFor(name: String, serverMimeType: String?): String? {
    val isSpecific = !serverMimeType.isNullOrBlank() && serverMimeType != GENERIC_MIME_TYPE
    if (isSpecific) return serverMimeType
    val extension = name.substringAfterLast('.', "").lowercase()
    return MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension) ?: serverMimeType
  }

  /** 다운로드 관리자가 꺼져 있거나 저장할 폴더를 만들 수 없을 때 온다. */
  private fun fail(error: RuntimeException) {
    // 오류 글에는 받으려던 주소가 들어 있을 수 있어 종류만 남긴다.
    Log.w(TAG, "다운로드를 시작하지 못함: ${error.javaClass.simpleName}")
    toast(activity.getString(R.string.download_failed))
  }

  private fun toast(message: String) {
    Toast.makeText(activity, message, Toast.LENGTH_SHORT).show()
  }

  private companion object {
    const val TAG = "TailPilot"
    const val HEADER_COOKIE = "Cookie"
    const val HEADER_USER_AGENT = "User-Agent"
    const val GENERIC_MIME_TYPE = "application/octet-stream"
  }
}
