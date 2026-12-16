declare module 'lunar-javascript' {
  export class Lunar {
    getJieQi(): string
    getFestivals(): string[]
    getDay(): number
    getDayInChinese(): string
    getMonthInChinese(): string
  }
  export class Solar {
    static fromYmd(year: number, month: number, day: number): Solar
    getLunar(): Lunar
    getFestivals(): string[]
  }
}
