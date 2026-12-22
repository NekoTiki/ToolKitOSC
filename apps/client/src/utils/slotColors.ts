export const SLOT_INK = '#04211f'

const RAINBOW = ['#ff6b6b', '#ff9f43', '#ffd93d', '#6bdc6b', '#2dd4bf', '#54a8ff', '#a78bfa', '#ff7ac6']

export const slotColor = (n: number): string => RAINBOW[(Math.max(1, n) - 1) % RAINBOW.length]!
