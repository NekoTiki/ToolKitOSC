import type { Notice } from '@renderer/utils/notices'
import { withNotice } from '@renderer/utils/notices'
import { describe, expect, it } from 'vitest'

const notice = (title: string, at: number, extra: Partial<Notice> = {}): Notice => ({ key: undefined as unknown as string, title, at, icon: 'i', color: 'info', ...extra })

describe('withNotice', () => {
  it('counts a repeat instead of listing it twice, and moves it to the top', () => {
    const list = [notice('A', 1), notice('B', 2), notice('A', 3)].reduce(withNotice, [] as Notice[])

    expect(list.map(({ title, at, count }) => [title, at, count])).toEqual([['A', 3, 2], ['B', 2, undefined]])
  })

  it('keeps one with its own key as it was', () => {
    const list = [notice('Update', 1, { key: 'update-1' }), notice('Update', 9, { key: 'update-1' })].reduce(withNotice, [] as Notice[])

    expect(list).toHaveLength(1)
    expect(list[0]!.at).toBe(1)
  })

  it('lists every answer, and at most 50', () => {
    const request = { discordId: '1', avatar: '', app: false }
    const list = Array.from({ length: 60 }, (_, at) => notice('Kim', at, { request })).reduce(withNotice, [] as Notice[])

    expect(list).toHaveLength(50)
    expect(new Set(list.map((item) => item.key)).size).toBe(50)
    expect(list[0]!.at).toBe(59)
  })
})
