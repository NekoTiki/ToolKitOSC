<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ values: Record<string, number | undefined> }>()

const clamp = (v: number, lo: number, hi: number): number => Math.min(Math.max(v, lo), hi)
const r1 = (n: number): number => Math.round(n * 10) / 10
const pos = (n: number | undefined): number | undefined => (n === undefined ? undefined : Math.max(n, 0))
const neg = (n: number | undefined): number | undefined => (n === undefined ? undefined : Math.max(-n, 0))

const pick = (...candidates: (number | undefined)[]): number => candidates.find((c) => c !== undefined) ?? 0
const v = (name: string): number | undefined => props.values[name]

const eye = (cx: number, lid: number, squint: number, x: number, y: number) => {
  const cy = 136
  const k = clamp(lid / 0.75, 0, 1.3)
  const full = 4 + 26 * k
  const h = Math.max(4, full - squint * 10)
  return { x: cx - 24, y: r1(cy - full / 2), h: r1(h), rx: r1(Math.min(h / 2, 14)), ix: r1(cx + x * 14), iy: r1(cy - y * 7) }
}

const face = computed(() => {
  const side = (s: 'Left' | 'Right') => ({
    lid: pick(v(`EyeLid${s}`), v('EyeLid'), 0.75),
    squint: pick(v(`EyeSquint${s}`), v('EyeSquint')),
    x: pick(v(`Eye${s}X`), v('EyeX')),
    y: pick(v(`Eye${s}Y`), v('EyeY')),
    outer: pick(v(`BrowOuterUp${s}`), pos(v(`BrowExpression${s}`)), pos(v('BrowExpression'))),
    down: pick(v(`BrowDown${s}`), neg(v(`BrowExpression${s}`)), neg(v('BrowExpression'))),
    puff: pick(v(`CheekPuff${s}`), pos(v(`CheekPuffSuck${s}`)), pos(v('CheekPuffSuck'))),
    sneer: pick(v(`NoseSneer${s}`), v('NoseSneer')),
    smile: pick(v(`MouthSmile${s}`), pos(v(`SmileFrown${s}`)), pos(v('SmileFrown'))),
    frown: pick(v(`MouthFrown${s}`), neg(v(`SmileFrown${s}`)), neg(v('SmileFrown'))),
    stretch: pick(v(`MouthStretch${s}`))
  })
  const L = side('Left')
  const R = side('Right')
  const inner = pick(v('BrowInnerUp'), (L.outer + R.outer) / 2)
  const jaw = clamp(pick(v('JawOpen')), 0, 1)
  const pucker = pick(v('LipPucker'))
  const funnel = pick(v('LipFunnel'))
  const tongue = clamp(pick(v('TongueOut')), 0, 1)

  const brow = (outerX: number, innerX: number, outer: number, down: number): string =>
    `M${outerX} ${r1(98 - outer * 14 + down * 3)} L${innerX} ${r1(98 - inner * 14 + down * 9)}`

  const mcx = 160 + pick(v('MouthX')) * 12 + pick(v('JawX')) * 6
  const my = 222
  const width = (s: typeof L): number => 32 + s.stretch * 10 + s.smile * 4 - pucker * 14 - funnel * 6
  const lx = mcx - width(L)
  const rx = mcx + width(R)
  const ly = my - L.smile * 11 + L.frown * 9
  const ry = my - R.smile * 11 + R.frown * 9
  const mid = (ly + ry) / 2
  const ua = my - 3 - pick(v('MouthUpperUp')) * 7 - funnel * 4
  const la = Math.max(my + 3 + jaw * 34 + pick(v('MouthLowerDown')) * 8 + funnel * 4, ua + 1)
  const puff = (n: number) => ({ r: r1(8 + n * 18), o: 0.2 + n * 0.8 })

  return {
    eyeL: eye(112, L.lid, L.squint, L.x, L.y),
    eyeR: eye(208, R.lid, R.squint, R.x, R.y),
    browL: brow(88, 132, L.outer, L.down),
    browR: brow(232, 188, R.outer, R.down),
    cheekL: puff(L.puff),
    cheekR: puff(R.puff),
    sneerL: r1(176 - L.sneer * 10),
    sneerR: r1(176 - R.sneer * 10),
    mouth: `M${r1(lx)} ${r1(ly)} Q${r1(mcx)} ${r1(2 * ua - mid)} ${r1(rx)} ${r1(ry)} Q${r1(mcx)} ${r1(2 * la - mid)} ${r1(lx)} ${r1(ly)} Z`,
    tongue: { x: r1(mcx + pick(v('TongueX')) * 12 - 11), y: r1(la - 8), h: r1(8 + tongue * 18), show: tongue > 0.03 }
  }
})
</script>

<template>
  <svg
    viewBox="0 0 320 320"
    role="img"
    aria-label="Abstract face that moves with the face tracking values"
    class="block h-auto w-full max-w-85"
  >
    <defs>
      <clipPath id="ft-eye-left">
        <rect
          :x="face.eyeL.x"
          :y="face.eyeL.y"
          width="48"
          :height="face.eyeL.h"
          :rx="face.eyeL.rx"
        />
      </clipPath>
      <clipPath id="ft-eye-right">
        <rect
          :x="face.eyeR.x"
          :y="face.eyeR.y"
          width="48"
          :height="face.eyeR.h"
          :rx="face.eyeR.rx"
        />
      </clipPath>
    </defs>
    <circle
      cx="160"
      cy="160"
      r="148"
      fill="rgba(255,255,255,0.03)"
      stroke="var(--ui-border)"
      stroke-width="1.5"
    />
    <circle
      v-for="(cheek, i) in [face.cheekL, face.cheekR]"
      :key="i"
      :cx="i ? 242 : 78"
      cy="196"
      :r="cheek.r"
      fill="none"
      stroke="var(--ui-secondary)"
      stroke-width="3"
      :opacity="cheek.o"
    />
    <template
      v-for="(item, i) in [face.eyeL, face.eyeR]"
      :key="i"
    >
      <rect
        :x="item.x"
        :y="item.y"
        width="48"
        :height="item.h"
        :rx="item.rx"
        fill="var(--ui-text)"
      />
      <g :clip-path="`url(#${i ? 'ft-eye-right' : 'ft-eye-left'})`">
        <circle
          :cx="item.ix"
          :cy="item.iy"
          r="9"
          fill="var(--ui-secondary)"
        />
      </g>
    </template>
    <path
      v-for="d in [face.browL, face.browR]"
      :key="d"
      :d="d"
      fill="none"
      stroke="var(--ui-text)"
      stroke-width="6"
      stroke-linecap="round"
    />
    <circle
      cx="148"
      :cy="face.sneerL"
      r="3.5"
      fill="var(--ui-text-muted)"
    />
    <circle
      cx="172"
      :cy="face.sneerR"
      r="3.5"
      fill="var(--ui-text-muted)"
    />
    <path
      :d="face.mouth"
      fill="var(--ui-secondary)"
      fill-opacity="0.18"
      stroke="var(--ui-text)"
      stroke-width="5"
      stroke-linejoin="round"
    />
    <rect
      v-if="face.tongue.show"
      :x="face.tongue.x"
      :y="face.tongue.y"
      width="22"
      :height="face.tongue.h"
      rx="11"
      fill="var(--ui-secondary)"
    />
  </svg>
</template>
