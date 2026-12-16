import { Solar } from 'lunar-javascript'

export interface LunarLabel {
  text: string
  highlight: boolean
}

const SPECIAL_FESTIVAL_NAMES: Record<string, string> = {
  元旦节: '元旦',
}

/**
 * 返回日期格底部展示的农历/节气/节日短文字：
 * 优先级：二十四节气 > 农历节日 > 公历节日 > 农历日（初一显示月份）
 */
export function lunarLabel(dateStr: string): LunarLabel | null {
  const [y, m, d] = dateStr.split('-').map(Number)
  const solar = Solar.fromYmd(y, m, d)
  const lunar = solar.getLunar()

  const jieqi = lunar.getJieQi()
  if (jieqi) return { text: jieqi, highlight: true }

  const lunarFestivals = lunar.getFestivals()
  if (lunarFestivals.length > 0) {
    const name = lunarFestivals[0] ?? ''
    return { text: SPECIAL_FESTIVAL_NAMES[name] ?? name, highlight: true }
  }

  const solarFestivals = solar.getFestivals()
  if (solarFestivals.length > 0) {
    const name = solarFestivals[0] ?? ''
    return { text: SPECIAL_FESTIVAL_NAMES[name] ?? name, highlight: true }
  }

  if (lunar.getDay() === 1) {
    return { text: `${lunar.getMonthInChinese()}月`, highlight: false }
  }
  return { text: lunar.getDayInChinese(), highlight: false }
}
