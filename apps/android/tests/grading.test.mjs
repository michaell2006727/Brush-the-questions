import { test } from 'node:test'
import assert from 'node:assert/strict'
import { gradeAnswer } from '../src/grading.ts'

const q = (type, answer, extra={}) => ({ type, answer, can_grade:true, issues:[], ...extra })
test('多选只在选项集合完全一致时正确', () => {
  const question=q('multi_choice','A、B')
  assert.equal(gradeAnswer(question,['B','A']), 'correct')
  for (const choices of [['A'],['A','B','C'],['A','C']]) assert.equal(gradeAnswer(question,choices),'incorrect')
})
test('缺答案和影响判分的异常不判错', () => {
  assert.equal(gradeAnswer(q('single_choice','', {can_grade:false}),['A']),'ungraded')
  assert.equal(gradeAnswer(q('short_answer','原答案',{issues:['疑似重复']}),['回答']),'ungraded')
})
test('简答交由用户自行判断', () => {
  assert.equal(gradeAnswer(q('short_answer','原答案',{can_grade:false}),['回答']),'self-pending')
})
test('判断和多空使用原答案逐项比较', () => {
  assert.equal(gradeAnswer(q('true_false','√'),['对']),'correct')
  const question=q('fill_blank','甲；乙',{blanks:[{number:1,answer:'甲'},{number:2,answer:'乙'}]})
  assert.equal(gradeAnswer(question,['甲','乙']),'correct')
  assert.equal(gradeAnswer(question,['甲','丙']),'incorrect')
})
