import type { OriginalQuestion } from './auth'

export type Result = 'correct'|'incorrect'|'ungraded'|'self-pending'|'self-correct'|'self-incorrect'
const informationalIssues = new Set(['题内填写的答案需核对', '无题号拆分待核对', 'PDF 阅读顺序待核对', '逐空提取的题内答案需核对'])
export function answerChoices(q:OriginalQuestion) {
  return new Set(q.answer.normalize('NFKC').toUpperCase().replace(/[\s,、;]/g,'').split(''))
}
export function gradeAnswer(q:OriginalQuestion, values:string[]): Result {
  if (q.type==='short_answer') return q.answer.trim() && q.issues.every(issue=>informationalIssues.has(issue)) ? 'self-pending' : 'ungraded'
  if (!q.can_grade || !q.answer.trim()) return 'ungraded'
  const normalize=(value:string)=>value.trim()
  const normalizeChoice=(value:string)=>value.normalize('NFKC').trim().toUpperCase()
  const truth=(value:string)=>/^(对|正确|√|✓|TRUE|T)$/.test(normalizeChoice(value)) ? '对' :
    /^(错|错误|×|✗|FALSE|F)$/.test(normalizeChoice(value)) ? '错' : normalizeChoice(value)
  const choices=(value:string)=>[...normalizeChoice(value).replace(/[\s,、;]/g,'')].sort().join('')
  let correct:boolean
  if (q.blanks?.length) correct=q.blanks.every((blank,index)=>normalize(values[index] ?? '')===normalize(blank.answer))
  else if (q.type==='true_false') correct=truth(values[0] ?? '')===truth(q.answer)
  else if (q.type==='single_choice' || q.type==='multi_choice') correct=choices(values.join(''))===choices(q.answer)
  else correct=normalize(values[0] ?? '')===normalize(q.answer)
  return correct ? 'correct' : 'incorrect'
}
