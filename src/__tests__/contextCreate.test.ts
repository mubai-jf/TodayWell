// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { defineComponent } from 'vue'
import CalendarView from '../views/CalendarView.vue'
import DayPanel from '../views/DayPanel.vue'
import { useEntriesStore } from '../stores/entries'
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
  }
  return { api }
})
vi.mock('../api', () => ({ api: mocks.api }))

describe('calendar context menu create', () => {
  it('opens note form from context menu', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useEntriesStore()
    await store.init()
    const Wrapper = defineComponent({
      components: { CalendarView, DayPanel },
      template: '<div><CalendarView /><DayPanel /></div>',
    })
    const wrapper = mount(Wrapper, { global: { plugins: [pinia] } })
    await flushPromises()
    const today = todayStr()
    const cell = wrapper.find(`.day[data-date="${today}"]`)
    expect(cell.exists()).toBe(true)
    await cell.trigger('contextmenu', { clientX: 100, clientY: 100 })
    await flushPromises()
    expect(wrapper.find('.ctx-menu').exists()).toBe(true)
    const noteBtn = wrapper.findAll('.ctx-item').find((b) => b.text().includes('新增备注'))
    expect(noteBtn).toBeTruthy()
    await noteBtn!.trigger('click')
    await flushPromises()
    await flushPromises()
    console.log('MODALS:', wrapper.findAll('.modal-card h3').map((h) => h.text()))
    expect(wrapper.find('.modal-card h3').exists()).toBe(true)
    expect(wrapper.find('.modal-card h3').text()).toContain('备注')
  })

  it('opens todo form from day panel context menu', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useEntriesStore()
    await store.init()
    const wrapper = mount(DayPanel, { global: { plugins: [pinia] } })
    await flushPromises()
    await wrapper.find('.day-panel').trigger('contextmenu', { clientX: 120, clientY: 120 })
    await flushPromises()
    expect(wrapper.find('.ctx-menu').exists()).toBe(true)
    const todoBtn = wrapper.findAll('.ctx-item').find((b) => b.text().includes('新增待办'))
    expect(todoBtn).toBeTruthy()
    await todoBtn!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.modal-card h3').text()).toContain('新建待办')
  })
})
