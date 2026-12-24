package app.tailpilot

import java.net.InetAddress

/**
 * 켜져 있는 VPN 하나의 주소, DNS 서버, 검색 도메인. Android 의 `LinkProperties` 에서 필요한 것만 옮겨 담는다.
 * [searchDomains] 는 Android 가 주는 그대로 쉼표로 이어진 문자열이다.
 */
internal data class VpnLink(
  val addresses: List<InetAddress>,
  val dnsServers: List<InetAddress>,
  val searchDomains: String?,
)

/**
 * VPN 이 Tailscale 것으로 보이는지 가린다(docs/ARCHITECTURE.md 10절).
 *
 * Android 는 VPN 을 어느 앱이 켰는지 다른 앱에 알려 주지 않는다. 그래서 Tailscale 이 VPN 에 넣는 값으로
 * 짐작만 한다. 같은 주소 대역을 쓰는 다른 VPN 도 Tailscale 로 보일 수 있다.
 */
internal object TailscaleLink {
  /** Tailscale 이 기기에 주는 IPv4 대역 100.64.0.0/10 의 첫 바이트. */
  private const val CGNAT_FIRST_OCTET = 100

  /** 둘째 바이트의 위 두 비트가 `01` 이면 100.64.0.0/10 안이다(64~127). */
  private const val CGNAT_SECOND_OCTET_MASK = 0xC0
  private const val CGNAT_SECOND_OCTET_BITS = 0x40

  /** Tailscale 이 기기에 주는 IPv6 대역 fd7a:115c:a1e0::/48 의 앞 6바이트. */
  private val TAILSCALE_V6_PREFIX = intArrayOf(0xfd, 0x7a, 0x11, 0x5c, 0xa1, 0xe0)

  /** Tailscale 의 DNS(MagicDNS) 주소 100.100.100.100. */
  private val MAGIC_DNS = intArrayOf(100, 100, 100, 100)

  /** tailnet 의 DNS 이름은 모두 이 도메인 아래에 있다. */
  private const val TAILNET_DOMAIN = "ts.net"

  private const val IPV4_BYTES = 4
  private const val IPV6_BYTES = 16
  private const val BYTE_MASK = 0xff
  private val DOMAIN_SEPARATORS = charArrayOf(',', ' ')

  fun looksLikeTailscale(link: VpnLink): Boolean =
    link.addresses.any(::isTailscaleAddress) ||
      link.dnsServers.any(::isMagicDns) ||
      hasTailnetDomain(link.searchDomains)

  /** 주소가 Tailscale 이 기기에 주는 대역(100.64.0.0/10, fd7a:115c:a1e0::/48) 안인가. */
  fun isTailscaleAddress(address: InetAddress): Boolean {
    val bytes = unsigned(address)
    return when (bytes.size) {
      IPV4_BYTES ->
        bytes[0] == CGNAT_FIRST_OCTET &&
          (bytes[1] and CGNAT_SECOND_OCTET_MASK) == CGNAT_SECOND_OCTET_BITS
      IPV6_BYTES -> TAILSCALE_V6_PREFIX.indices.all { bytes[it] == TAILSCALE_V6_PREFIX[it] }
      else -> false
    }
  }

  fun isMagicDns(server: InetAddress): Boolean = unsigned(server).contentEquals(MAGIC_DNS)

  /** 검색 도메인 가운데 `ts.net` 으로 끝나는 것이 있는가. 대소문자와 끝의 점은 가리지 않는다. */
  fun hasTailnetDomain(searchDomains: String?): Boolean =
    searchDomains.orEmpty().split(*DOMAIN_SEPARATORS).any { raw ->
      val domain = raw.trim().lowercase().trimEnd('.')
      domain == TAILNET_DOMAIN || domain.endsWith(".$TAILNET_DOMAIN")
    }

  /** 주소의 바이트를 0~255 값으로 바꾼다. Kotlin 의 `Byte` 는 부호가 있어 그대로는 비교하기 어렵다. */
  private fun unsigned(address: InetAddress): IntArray =
    address.address.map { it.toInt() and BYTE_MASK }.toIntArray()
}
