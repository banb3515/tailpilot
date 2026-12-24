// 화면에 쓰는 아이콘. 전부 인라인 SVG 이고 글자색(currentColor)을 따른다.
// 아이콘은 장식이라 보조 기술에는 숨긴다. 뜻은 항상 옆의 글자가 전한다.

import type { ReactNode } from 'react';
import type { Device } from '../lib/types';

type IconProps = {
  size?: number;
  className?: string;
};

type SvgProps = IconProps & {
  children: ReactNode;
};

const DEFAULT_ICON_SIZE = 16;

function Svg({ size = DEFAULT_ICON_SIZE, className, children }: SvgProps) {
  return (
    <svg
      className={className ? `icon ${className}` : 'icon'}
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {children}
    </svg>
  );
}

export function AppMark({ size = 22 }: IconProps) {
  return (
    <svg className="app-mark" width={size} height={size} viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <rect width="20" height="20" rx="5" fill="var(--accent)" />
      <path d="M5.2 5.2l10 4.3-4.2 1.5-1.5 4.2z" fill="var(--on-accent)" />
    </svg>
  );
}

function LaptopIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="4" y="4" width="12" height="8.5" rx="1.2" />
      <path d="M2 15.5h16" />
    </Svg>
  );
}

function DesktopIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="2.5" y="3.5" width="15" height="10" rx="1.5" />
      <path d="M10 13.5v3M7 16.5h6" />
    </Svg>
  );
}

/** 종류를 모르는 장치: 본체 모양. */
function ComputerIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="5.5" y="2.5" width="9" height="15" rx="1.5" />
      <path d="M8 5.5h4M8 8h4M10 14v.1" />
    </Svg>
  );
}

type DeviceIconProps = IconProps & {
  deviceType: Device['deviceType'];
};

export function DeviceIcon({ deviceType, ...props }: DeviceIconProps) {
  if (deviceType === 'laptop') return <LaptopIcon {...props} />;
  if (deviceType === 'desktop') return <DesktopIcon {...props} />;
  return <ComputerIcon {...props} />;
}

export function DisplayIcon(props: IconProps) {
  return <DesktopIcon {...props} />;
}

export function RefreshIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M16 10a6 6 0 1 1-1.76-4.24" />
      <path d="M16 3.5v3.2h-3.2" />
    </Svg>
  );
}

export function PlusIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10 4.5v11M4.5 10h11" />
    </Svg>
  );
}

export function MoreIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <g fill="currentColor" stroke="none">
        <circle cx="4.5" cy="10" r="1.4" />
        <circle cx="10" cy="10" r="1.4" />
        <circle cx="15.5" cy="10" r="1.4" />
      </g>
    </Svg>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M5.5 5.5l9 9M14.5 5.5l-9 9" />
    </Svg>
  );
}

export function CheckCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="7" />
      <path d="M7 10.2l2 2 4-4.4" />
    </Svg>
  );
}

export function PauseCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="7" />
      <path d="M8.2 7.8v4.4M11.8 7.8v4.4" />
    </Svg>
  );
}

export function CrossCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="7" />
      <path d="M7.8 7.8l4.4 4.4M12.2 7.8l-4.4 4.4" />
    </Svg>
  );
}

export function AlertIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10 3.5l7 12.5H3z" />
      <path d="M10 8.5v3.2M10 14v.1" />
    </Svg>
  );
}

export function InfoIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="7" />
      <path d="M10 9.4v4M10 6.6v.1" />
    </Svg>
  );
}

/** 앱이 알 수 없는 상태. 「허용됨」으로 보이지 않도록 물음표를 쓴다. */
export function HelpCircleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="7" />
      <path d="M8 8.2a2 2 0 1 1 2.9 1.8c-.6.3-.9.7-.9 1.3M10 13.6v.1" />
    </Svg>
  );
}

export function CheckIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4.5 10.5l3.5 3.5 7.5-8" />
    </Svg>
  );
}

export function ChevronDownIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M5.5 8l4.5 4.5L14.5 8" />
    </Svg>
  );
}

export function ShieldIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M10 2.8l5.5 2v4.6c0 3.4-2.2 6.3-5.5 7.8-3.3-1.5-5.5-4.4-5.5-7.8V4.8z" />
      <path d="M7.6 10.1l1.7 1.7 3.2-3.5" />
    </Svg>
  );
}

export function LockIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="5" y="9" width="10" height="7" rx="1.5" />
      <path d="M7 9V7a3 3 0 0 1 6 0v2" />
    </Svg>
  );
}

export function DirectIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 10h12M13 7l3 3-3 3M7 7l-3 3 3 3" />
    </Svg>
  );
}

export function RelayIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="2.2" />
      <path d="M2.5 10h5.3M12.2 10h5.3" />
    </Svg>
  );
}

/** 경로를 모를 때 지연 시간 앞에 붙인다. */
export function PulseIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M2.5 10h3.2l2-4.5 4 9 2-4.5h3.8" />
    </Svg>
  );
}

export function LanIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="8" y="3" width="4" height="3.5" rx="0.8" />
      <rect x="3" y="13.5" width="4" height="3.5" rx="0.8" />
      <rect x="13" y="13.5" width="4" height="3.5" rx="0.8" />
      <path d="M10 6.5v3.5M5 13.5V10h10v3.5" />
    </Svg>
  );
}

export function ExternalIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M8.5 5H5v10h10v-3.5" />
      <path d="M11.5 4.5H15.5V8.5M15.5 4.5l-6 6" />
    </Svg>
  );
}

export function DotIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="4" fill="currentColor" stroke="none" />
    </Svg>
  );
}

export function RingIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="10" cy="10" r="4" />
    </Svg>
  );
}

/** 도는 모양은 CSS 가 맡는다. 움직임 줄이기가 켜져 있으면 멈춘 호로 보인다. */
export function Spinner({ size = DEFAULT_ICON_SIZE, className }: IconProps) {
  return (
    <Svg size={size} className={className ? `spinner ${className}` : 'spinner'}>
      <circle cx="10" cy="10" r="7" opacity="0.25" />
      <path d="M17 10a7 7 0 0 0-7-7" />
    </Svg>
  );
}
