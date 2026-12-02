// Derived from heshengtao/exameow at 17246a51fa81463b51bdedb62371f6a7e7c477d0.
// Apache-2.0; original authors retain their copyright. See NOTICE.
// Modified: export only question vocabulary; remove local storage, generation,
// answer, judge, chat, search, credentials, relay and MCP contracts.
export enum QuestionType {
  SingleChoice = 'single_choice',
  MultiChoice = 'multi_choice',
  TrueFalse = 'true_false',
  FillBlank = 'fill_blank',
  ShortAnswer = 'short_answer',
}

export enum Difficulty {
  Easy = 'easy',
  Medium = 'medium',
  Hard = 'hard',
}
