export const DAILY_QUOTES: string[] = [
  '慢慢来，比较快。',
  '今天也要好好爱自己。',
  '不必事事完美，开始了就很好。',
  '你已经比昨天的自己前进一步了。',
  '阳光总会落在你身上。',
  '把今天过好，就是很棒的答案。',
  '累了就歇一会儿，世界不会跑掉。',
  '温柔对待自己，也是一种能力。',
  '小步慢走，也算在前进。',
  '愿你今天的心情像晴天一样明亮。',
  '认真生活的人，运气都不会太差。',
  '完成比完美更重要。',
  '留一点时间给发呆和天空。',
  '今天的风很轻，你也可以很轻松。',
  '你值得所有温柔以待。',
  '一点一点积累，终会枝繁叶茂。',
  '别急，花有花期，你也是。',
  '照顾好自己，是一切的前提。',
  '做不完也没关系，先做重要的那一件。',
  '每一次认真记录，都是在为生活存档。',
  '平凡的日子里也有小小的光。',
  '允许自己不完美，也允许自己休息。',
  '把喜欢的事放进今天里。',
  '你已经做得很好了，别怀疑自己。',
  '愿你的努力都被温柔回应。',
  '安静地生长，悄悄地开花。',
  '今天的一份从容，是给明天的礼物。',
  '记得喝水，记得抬头看看天。',
  '日子会越来越好，就像你一样。',
  '慢慢积攒的善意，总会回到你身边。',
  '给自己一点耐心，也给生活一点甜。',
  '认真对待每一件小事，就是了不起。',
]

export const ENCOURAGE_QUOTES: string[] = [
  '太棒啦，奖励一个小星星！',
  '叮！你又完成了一件小事～',
  '每完成一件，就更轻松一点。',
  '干得漂亮，夸夸你！',
  '今日份努力已记账，继续加油～',
  '又向目标靠近了一小步！',
  '你真的很靠谱呀。',
  '完成得刚刚好，给自己一个微笑吧。',
  '小进步也值得被看见。',
  '这样一点点来，特别踏实。',
  '哇，效率满满！',
  '今天的你很值得骄傲。',
  '一件一件来，你做得很好。',
  '轻轻松松又搞定一件！',
  '给自己点个赞吧～',
  '你的坚持正在发芽。',
  '记录在案，今天也是认真生活的一天。',
  '真不错，继续保持这份节奏。',
  '完成一件是一件的欢喜。',
  '慢一点没关系，你一直在向前。',
]

export const RESTDAY_QUOTES: string[] = [
  '休息日还在认真记录，工作辛苦了，也别忘了好好休息呀。',
  '周末还在努力，辛苦啦！记得给自己留一点放松的时间。',
  '放假还惦记着事情，真是辛苦你了，慢慢来不着急。',
  '非工作日还在记录，抱抱你，记得按时吃饭、早点休息。',
  '辛苦啦，今天的你已经很努力了，剩下的明天再说吧。',
  '休息日也在悄悄进步，但别忘了给自己放个小假。',
  '忙里偷闲还能记上一笔，太不容易了，喝口热水歇一歇。',
  '假期还在坚持，心疼你三秒钟，记得多陪陪自己。',
  '辛苦了辛苦了，事情记下来就先放下，去享受今天吧。',
  '休息日的小记录，也是认真生活的证据，抱抱你。',
  '再忙也要照顾好自己呀，你已经做得很好了。',
]

function dayIndex(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return Math.floor(Date.UTC(y, m - 1, d) / 86_400_000)
}

export function dailyQuote(dateStr: string): string {
  const idx = Math.abs(dayIndex(dateStr)) % DAILY_QUOTES.length
  return DAILY_QUOTES[idx]
}

export function randomEncourage(rand: () => number = Math.random): string {
  const idx = Math.min(ENCOURAGE_QUOTES.length - 1, Math.floor(rand() * ENCOURAGE_QUOTES.length))
  return ENCOURAGE_QUOTES[Math.max(0, idx)]
}

export function restDayEncourage(rand: () => number = Math.random): string {
  const idx = Math.min(RESTDAY_QUOTES.length - 1, Math.floor(rand() * RESTDAY_QUOTES.length))
  return RESTDAY_QUOTES[Math.max(0, idx)]
}
