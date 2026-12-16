import { ref } from 'vue'

export type DoneIcon = 'crown' | 'hundred' | 'sun'

function readDoneIcon(): DoneIcon {
  try {
    if (typeof localStorage === 'undefined') return 'crown'
    const v = localStorage.getItem('tw-done-icon')
    if (v === 'crown' || v === 'hundred' || v === 'sun') return v
  } catch {
    /* 忽略读取失败 */
  }
  return 'crown'
}

export const doneIcon = ref<DoneIcon>(readDoneIcon())

export function setDoneIcon(v: DoneIcon) {
  doneIcon.value = v
  try {
    if (typeof localStorage !== 'undefined') localStorage.setItem('tw-done-icon', v)
  } catch {
    /* 忽略存储失败 */
  }
}
