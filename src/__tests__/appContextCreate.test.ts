// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import App from '../App.vue'
import { todayStr } from '../lib/date'

const mocks = vi.hoisted(() => {
  const api = {
    entries: {
      listMonth: vi.fn(async () => []),
      listByDate: vi.fn(async () => []),
      listOverdue: vi.fn(async () => []),
      create: vi.fn(),
      update: vi.fn(),
      remove: vi.fn(),
      setDone: vi.fn(),
      onChanged: vi.fn(async () => () => {}),
    },
    app: { onFocusEntry: vi.fn(async () => () => {}) },
    profile: {
      get: vi.fn(async () => ({
        xp: 0, level: 1, level_start_xp: 0, next_level_xp: 50, is_max_level: false,
        current_title_id: 'sprout', unlocked_title_ids: ['sprout'],
        titles: [{ id: 'sprout', name: '小芽芽', min_level: 1 }],
        weekly_done_count: 0, weekly_limit: 15,
      })),
      setTitle: vi.fn(),
      onChanged: vi.fn(async () => () => {}),
      onLevelUp: vi.fn(async () => () => {}),
    },
    reminders: { onFired: vi.fn(async () => () => {}) },
    account: { state: vi.fn(async () => ({ logged_in: false, phone: null, sync_enabled: false })) },
    settings: { get: vi.fn(async () => null), set: vi.fn() },
    autostart: { get: vi.fn(), set: vi.fn() },
  }
  return { api }
})
vi.mock('../api', () => ({ api: mocks.api }))

describe('App context create', () => {
  it('opens note modal from calendar context menu inside full App', async () => {
    localStorage.setItem('tw-panel-collapsed', '1')
    const pinia = createPinia()
    setActivePinia(pinia)
    const wrapper = mount(App, { global: { plugins: [pinia] } })
    await flushPromises()
    await flushPromises()
    const today = todayStr()
    const cell = wrapper.find(`.day[data-date="${today}"]`)
    expect(cell.exists()).toBe(true)
    console.log('grid class before:', wrapper.find('.main-grid').classes())
    await cell.trigger('contextmenu', { clientX: 100, clientY: 100 })
    await flushPromises()
    const noteBtn = wrapper.findAll('.ctx-item').find((b) => b.text().includes('新增备注'))
    console.log('noteBtn exists', !!noteBtn, 'menus', wrapper.findAll('.ctx-menu').length)
    await noteBtn!.trigger('click')
    await flushPromises()
    await flushPromises()
    console.log(
      'modal titles:',
      wrapper.findAll('.modal-card h3').map((h) => h.text()),
      'mask count',
      wrapper.findAll('.modal-mask').length,
    )
    console.log('grid class after:', wrapper.find('.main-grid').classes())
    expect(wrapper.findAll('.modal-card h3').map((h) => h.text())).toContain('新建备注')
    expect(wrapper.find('.main-grid').classes()).not.toContain('collapsed')
  })
})
