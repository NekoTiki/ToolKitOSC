import { describe, expect, it } from 'vitest'

import { isOnPage, type NavSection, pageToOpen, savedOrder, sortSections } from './navigation'

const section = (key: string, ...pages: string[]): NavSection => ({
  key,
  label: key,
  icon: '',
  pages: pages.map((page) => ({ key: page, label: page, icon: '', to: `/${page}` }))
})

const controls = section('controls', 'controls', 'presets')
const voice = section('voice', 'voicefx', 'voicecommands')
const viewers = section('viewers', 'viewers', 'profiles', 'activity')
const keys = (sections: NavSection[]): string[] => sections.map((item) => item.key)

describe('sections of the left bar', () => {
  it('places a section where the first of its pages was in an order saved before sections', () => {
    expect(keys(sortSections([controls, voice, viewers], ['activity', 'voicecommands', 'controls']))).toEqual(['viewers', 'voice', 'controls'])
  })

  it('keeps sections that were never placed in their default order, after the others', () => {
    expect(keys(sortSections([controls, voice, viewers], ['viewers']))).toEqual(['viewers', 'controls', 'voice'])
  })

  it('drops the pages of shown sections from a saved order and keeps the place of hidden ones', () => {
    const order = savedOrder([viewers, controls], ['presets', 'leash', 'activity'])

    expect(order).toEqual(['viewers', 'leash', 'controls'])
    expect(keys(sortSections([controls, viewers], order))).toEqual(['viewers', 'controls'])
  })

  it('opens the page you are on, then the last one used, then the first', () => {
    expect(pageToOpen(viewers, '/profiles/new', 'activity')?.key).toBe('profiles')
    expect(pageToOpen(viewers, '/controls', 'activity')?.key).toBe('activity')
    expect(pageToOpen(voice, '/controls', 'gone')?.key).toBe('voicefx')
  })

  it('does not mistake a longer path for a page', () => {
    expect(isOnPage(controls.pages[0]!, '/controls/abc')).toBe(true)
    expect(isOnPage(controls.pages[0]!, '/controls-old')).toBe(false)
  })
})
