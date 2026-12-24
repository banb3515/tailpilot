//! TailPilot 의 플랫폼 독립 로직.
//!
//! 모듈 구성과 공개 API 는 `docs/ARCHITECTURE.md` 의 「core 크레이트」 절을 따른다.
//!
//! - [`contract`]: 원본(TailRemote)에 기대는 값
//! - [`address`]: 주소 해석과 장치 id(origin)
//! - [`model`]: 첫 화면으로 넘어가는 타입
//! - [`tailscale`]: Tailscale CLI 로 tailnet 상태 읽기
//! - [`probe`]: 호스트에 HTTP 로 물어보기
//! - [`mdns`]: 같은 LAN 의 호스트 찾기
//! - [`store`]: 저장된 호스트 목록
//! - [`discovery`]: 위의 것을 모아 장치 목록 만들기

#![forbid(unsafe_code)]

pub mod address;
pub mod contract;
pub mod discovery;
pub mod mdns;
pub mod model;
pub mod probe;
pub mod store;
pub mod tailscale;

mod lenient;
#[cfg(test)]
mod test_support;

pub use address::{
    AddressError, HostAddress, HostKind, ParsedInput, Scheme, normalize_token, pairing_path,
    parse_host_input,
};
pub use discovery::{DiscoveryOptions, device_from_probe, discover};
pub use mdns::{MdnsError, MdnsHost};
pub use model::{
    Device, DeviceSource, DeviceStatus, DiscoveryReport, DisplayInfo, HostDetails, ProviderState,
    TailnetInfo, normalize_device_type, normalize_os,
};
pub use probe::{PeerRow, ProbeError, ProbeOutcome, Prober};
pub use store::{SavedHost, Store, StoreError};
pub use tailscale::{TailnetPeer, TailnetSnapshot, TailscaleError};
