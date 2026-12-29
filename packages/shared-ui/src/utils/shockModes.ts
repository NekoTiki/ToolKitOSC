import type { OpenShockControl } from '../types/controls'

type Look = { label: string; icon: string; fire: string; running: string; noun: string; tint: string }

export const SHOCK_MODES: Record<OpenShockControl['mode'], Look> = {
  Shock: { label: 'Shock', icon: 'material-symbols:electric-bolt', fire: 'FIRE', running: 'SHOCKING', noun: 'shock', tint: '' },
  Vibrate: { label: 'Vibrate', icon: 'lucide:waves', fire: 'FIRE', running: 'VIBRATING', noun: 'vibration', tint: '[--ui-error:var(--ui-info)]' },
  Sound: { label: 'Beep', icon: 'lucide:volume-2', fire: 'BEEP', running: 'BEEPING', noun: 'beep', tint: '[--ui-error:var(--ui-warning)]' }
}
