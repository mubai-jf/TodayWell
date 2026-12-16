// @vitest-environment happy-dom
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import DayPanel from '../views/DayPanel.vue'
import { useEntriesStore } from '../stores/entries'
import { todayStr } from '../lib/date'

const mocks = vi.hoisted(() => {
  const listeners: Array<() => void> = []
  const entries: Array<Record<string, unknown>> = []
  const emitChanged = () => listeners.forEach((cb) => cb())
  const api = {
    entries: {
      listMonth: vi.fn(async () => entries.filter((e) => !e.deleted_at)),
      listByDate: vi.fn(async (date: string) =>
        entries.filter((e) => e.date === date && !e.deleted_at),
      ),
      listOverdue: vi.fn(async () => []),
      create: vi.fn(async (input: Record<string, unknown>) => {
        const e = {
          id: `new-${entries.length + 1}`,
          kind: input.kind,
          date: input.date,
          time: input.time ?? null,
          title: input.title ?? '',
          content: input.content ?? '',
          reminder_at: input.reminder_at ?? null,
          reminder_fired: 0,
          done_at: null,
          xp_awarded_at: null,
          deleted_at: null,
          created_at: Date.now(),
          updated_at: Date.now(),
        }
        entries.push(e)
        emitChanged()
        return { ...e }
      }),
      update: vi.fn(async (id: string, patch: Record<string, unknown>) => {
        const e = entries.find((x) => x.id === id)
        if (!e) throw new Error('ENTRY_NOT_FOUND')
        Object.assign(e, patch, { updated_at: Date.now() })
        emitChanged()
        return { ...e }
      }),
      remove: vi.fn(),
      setDone: vi.fn(),
      onChanged: vi.fn(async (cb: () => void) => {
        listeners.push(cb)
        return () => {}
      }),
    },
    app: {
      onFocusEntry: vi.fn(async () => () => {}),
    },
  }
  return { api, entries, listeners, emitChanged }
})

vi.mock('../api', () => ({ api: mocks.api }))

function seed() {
  const today = todayStr()
  mocks.entries.length = 0
  mocks.entries.push(
    {
      id: 'todo-1',
      kind: 'todo',
      date: today,
      time: '12:00',
      title: '原标题',
      content: '',
      reminder_at: null,
      reminder_fired: 0,
      done_at: null,
      xp_awarded_at: null,
      deleted_at: null,
      created_at: 1,
      updated_at: 1,
    },
    {
      id: 'note-1',
      kind: 'note',
      date: today,
      time: null,
      title: '',
      content: '原备注',
      reminder_at: null,
      reminder_fired: 0,
      done_at: null,
      xp_awarded_at: null,
      deleted_at: null,
      created_at: 1,
      updated_at: 1,
    },
  )
}

describe('DayPanel edit save flow', () => {
  beforeEach(() => {
    seed()
    vi.clearAllMocks()
  })

  it('edits and saves a note', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useEntriesStore()
    await store.init()
    const wrapper = mount(DayPanel, { global: { plugins: [pinia] } })
    await flushPromises()

    await wrapper.find('button.note').trigger('click')
    const textarea = wrapper.find('textarea')
    expect(textarea.exists()).toBe(true)
    await textarea.setValue('修改后的备注')
    const saveBtn = wrapper.findAll('button').find((b) => b.text() === '保存')
    expect(saveBtn).toBeTruthy()
    await saveBtn!.trigger('click')
    await flushPromises()

    expect(mocks.api.entries.update).toHaveBeenCalledWith('note-1', { content: '修改后的备注' })
    expect(wrapper.text()).toContain('修改后的备注')
  })

  it('edits and saves a todo title', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useEntriesStore()
    await store.init()
    const wrapper = mount(DayPanel, { global: { plugins: [pinia] } })
    await flushPromises()

    await wrapper.find('button.item-body').trigger('click')
    const input = wrapper.find('input[type="text"]')
    expect(input.exists()).toBe(true)
    await input.setValue('修改后的标题')
    const saveBtn = wrapper.findAll('button').find((b) => b.text() === '保存')
    await saveBtn!.trigger('click')
    await flushPromises()

    expect(mocks.api.entries.update).toHaveBeenCalledWith(
      'todo-1',
      expect.objectContaining({ title: '修改后的标题' }),
    )
    expect(wrapper.text()).toContain('修改后的标题')
  })
})
