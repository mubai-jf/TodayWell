import { ref } from 'vue'
import { api } from '../api'
import type { AccountState } from '../types'

export const accountState = ref<AccountState>({
  logged_in: false,
  phone: null,
  sync_enabled: false,
})

let loaded = false
let inflight: Promise<AccountState> | null = null

export async function loadAccountState(): Promise<AccountState> {
  if (loaded) return accountState.value
  if (inflight) return inflight
  inflight = (async () => {
    try {
      accountState.value = await api.account.state()
      loaded = true
    } catch {
      /* 首次读取失败保留默认状态 */
    } finally {
      inflight = null
    }
    return accountState.value
  })()
  return inflight
}

export function setAccountState(state: AccountState): void {
  accountState.value = state
  loaded = true
}
