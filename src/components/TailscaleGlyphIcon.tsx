import type { TailscaleGlyph } from '../lib/tailscaleView';
import {
  AlertIcon,
  CheckCircleIcon,
  CrossCircleIcon,
  HelpCircleIcon,
  InfoIcon,
  LockIcon,
  PauseCircleIcon,
  Spinner,
} from './icons';

type Props = {
  glyph: TailscaleGlyph;
  size?: number;
};

/** Tailscale 상태의 모양. 색만으로 구분하지 않도록 상태마다 다른 아이콘을 쓴다. */
export function TailscaleGlyphIcon({ glyph, size }: Props) {
  switch (glyph) {
    case 'check':
      return <CheckCircleIcon size={size} />;
    case 'spinner':
      return <Spinner size={size} />;
    case 'pause':
      return <PauseCircleIcon size={size} />;
    case 'lock':
      return <LockIcon size={size} />;
    case 'cross':
      return <CrossCircleIcon size={size} />;
    case 'alert':
      return <AlertIcon size={size} />;
    case 'info':
      return <InfoIcon size={size} />;
    case 'help':
      return <HelpCircleIcon size={size} />;
  }
}
