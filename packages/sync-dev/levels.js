export const mapMotors = (from, to, levels) => {
  const same = from.length === to.length && [...from].sort().join() === [...to].sort().join()

  if (!same) return to.map(() => Math.max(0, ...levels))

  const used = new Set()

  return to.map((kind) => {
    const at = from.findIndex((other, index) => other === kind && !used.has(index))

    used.add(at)
    return levels[at] ?? 0
  })
}

export const wave = (at) => (Math.sin(at / 700) + 1) / 2

export const feeds = (link, me) => {
  if (!link.on) return []

  const ways = link.both
    ? [
        [link.from, link.to],
        [link.to, link.from]
      ]
    : [[link.from, link.to]]

  return ways.filter(([, to]) => to.member === me).map(([from, to]) => ({ from, to }))
}
