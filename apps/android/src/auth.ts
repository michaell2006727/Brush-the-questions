import { invoke, isTauri } from '@tauri-apps/api/core'
export interface Account { id: string; username: string }
export interface Session { account: Account; expires_at: number }
export interface BankDeletionImpact { title:string; questions:number; favorites:number; sessions:number }
export interface BankSummary { id: string; title: string; created_at: number }
export interface ImportJob { id: string; filename: string; mode: 'direct' | 'agent'; status: 'uploaded' | 'queued' | 'processing' | 'mapping' | 'completed' | 'partial' | 'failed' | 'canceled'; bank_id: string | null; error: string; question_count: number; issue_count: number }
export interface QuestionTable { rows: string[][]; blanks?: {row:number; column:number}[] }
export interface OriginalQuestion { id: string; number: string; type: string; stem: string; practice_stem?: string; blanks?: {number:number;answer:string}[]; table?: QuestionTable; tables?: QuestionTable[]; options: {label:string;text:string;table?:QuestionTable}[]; answer:string; analysis:string; chapter:string; sources: Record<string,unknown>[]; images:string[]; issues:string[]; can_grade:boolean; source_attachment_id:string }
export type PracticeMode = 'sequence'|'random'
export interface PracticeScope { chapters:string[]; types:string[]; count:number; favorites_only?:boolean }
export interface PracticeProgress { position:number; responses:Record<string,string[]>; submitted:string[]; self_judgments:Record<string,'self-correct'|'self-incorrect'> }
export interface PracticeSession { id:string; bank_id:string; mode:PracticeMode; questions:OriginalQuestion[]; progress:PracticeProgress; version:number; writable:boolean }
export interface ImportUpload { request_id: string; filename: string; mode: ImportJob['mode']; data: string }
export interface AuthError { code: string }
let browserToken: string | null = null
async function request(path: string, body?: unknown, area = 'auth/'): Promise<any> {
  if (location.protocol !== 'https:' && !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname)) throw { code: 'UNAVAILABLE' }
  let response: Response
  try {
    response = await fetch('/api/v1/' + area + path, {
      method: body === undefined ? 'GET' : 'POST',
      headers: { 'Content-Type': 'application/json', ...(browserToken ? { Authorization: 'Bearer ' + browserToken } : {}) },
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: 'no-store', credentials: 'omit', redirect: 'error', signal: AbortSignal.timeout(15000),
    })
  } catch { throw { code: 'UNAVAILABLE' } }
  if (response.status === 204) return null
  let result: any
  try { result = await response.json() } catch { throw { code: 'UNAVAILABLE' } }
  if (!response.ok) throw { code: result.code || 'UNAVAILABLE' }
  return result
}
export const auth = {
  async bankDeletionImpact(id:string):Promise<BankDeletionImpact> {
    return isTauri() ? invoke('document_request',{kind:'bank_deletion_impact',id}) : request('banks/'+encodeURIComponent(id)+'/deletion-impact',undefined,'')
  },
  async bankDelete(id:string):Promise<void> {
    return isTauri() ? invoke('document_request',{kind:'bank_delete',id}) : request('banks/'+encodeURIComponent(id)+'/delete',{},'')
  },
  async favorites(bank:string):Promise<{items:string[]}> {
    return isTauri() ? invoke('document_request',{kind:'favorites',id:bank}) : request('banks/'+encodeURIComponent(bank)+'/favorites',undefined,'')
  },
  async favoriteSet(bank:string,question:string,favorite:boolean):Promise<{favorite:boolean}> {
    return isTauri() ? invoke('document_request',{kind:'favorite_set',id:bank,asset:question,fields:{favorite}}) : request('banks/'+encodeURIComponent(bank)+'/favorites/'+encodeURIComponent(question),{favorite},'')
  },
  async practiceLatest(bank:string,mode:PracticeMode='sequence'):Promise<PracticeSession> {
    return isTauri() ? invoke('document_request',{kind:'practice_latest',id:bank,mode}) : request('banks/'+encodeURIComponent(bank)+'/practice?mode='+mode,undefined,'')
  },
  async practiceFind(bank:string,mode:PracticeMode,scope:PracticeScope):Promise<PracticeSession> {
    return isTauri() ? invoke('document_request',{kind:'practice_find',id:bank,fields:{mode,scope}}) : request('banks/'+encodeURIComponent(bank)+'/practice/find',{mode,scope},'')
  },
  async practiceStart(bank:string,request_id:string,mode:PracticeMode='sequence',scope?:PracticeScope):Promise<PracticeSession> {
    const fields={request_id,mode,...(scope ? {scope} : {})}
    return isTauri() ? invoke('document_request',{kind:'practice_start',id:bank,fields}) : request('banks/'+encodeURIComponent(bank)+'/practice',fields,'')
  },
  async practiceTakeover(id:string,fields:{request_id:string;version:number}):Promise<{version:number;current_version:number}> {
    return isTauri() ? invoke('document_request',{kind:'practice_takeover',id,fields}) : request('practice/'+encodeURIComponent(id)+'/takeover',fields,'')
  },
  async practiceSave(id:string,fields:{request_id:string;version:number;progress:PracticeProgress}):Promise<{version:number;current_version:number}> {
    return isTauri() ? invoke('document_request',{kind:'practice_save',id,fields}) : request('practice/'+encodeURIComponent(id)+'/save',fields,'')
  },
  async questions(id: string, offset=0): Promise<{items: OriginalQuestion[];total:number}> {
    return isTauri() ? invoke('document_request', {kind:'questions',id,offset}) : request('banks/'+encodeURIComponent(id)+'/questions?offset='+offset,undefined,'')
  },
  async asset(id: string, asset: string): Promise<{kind:string;media_type:string;data:string}> {
    return isTauri() ? invoke('document_request', {kind:'asset',id,asset}) : request('banks/'+encodeURIComponent(id)+'/assets/'+encodeURIComponent(asset),undefined,'')
  },
  async bankEvidence(id: string): Promise<any> {
    return isTauri() ? invoke('document_request', {kind:'bank_evidence',id}) : request('banks/'+encodeURIComponent(id)+'/evidence',undefined,'')
  },
  async evidence(id: string): Promise<any> {
    return isTauri() ? invoke('document_request', {kind:'evidence',id}) : request('imports/'+encodeURIComponent(id)+'/evidence',undefined,'')
  },
  async mapImport(id: string, fields: Record<string,number>): Promise<void> {
    return isTauri() ? invoke('document_request', {kind:'mapping',id,fields}) : request('imports/'+encodeURIComponent(id)+'/mapping',fields,'')
  },
  async importJobs(): Promise<ImportJob[]> {
    return isTauri() ? invoke('import_jobs') : request('imports', undefined, '')
  },
  async uploadImport(upload: ImportUpload): Promise<ImportJob> {
    return isTauri() ? invoke('import_upload', { upload }) : request('imports/upload', upload, '')
  },
  async cancelImport(id: string): Promise<ImportJob> {
    return isTauri() ? invoke('import_cancel', { id }) : request('imports/' + encodeURIComponent(id) + '/cancel', {}, '')
  },
  async retryImport(id: string): Promise<ImportJob> {
    return isTauri() ? invoke('import_retry', { id }) : request('imports/' + encodeURIComponent(id) + '/retry', {}, '')
  },
  async hideImport(id: string): Promise<void> {
    return isTauri() ? invoke('import_hide', { id }) : request('imports/' + encodeURIComponent(id) + '/hide', {}, '')
  },
  async banks(): Promise<BankSummary[]> {
    return isTauri() ? invoke('library_list') : request('banks', undefined, '')
  },
  async register(username: string, password: string, confirmation: string): Promise<Account> {
    return isTauri() ? invoke('auth_register', { username, password, confirmation }) : request('register', { username, password, confirmation })
  },
  async login(username: string, password: string): Promise<Session> {
    if (isTauri()) return invoke('auth_login', { username, password })
    const result = await request('login', { username, password })
    browserToken = result.token
    return { account: result.account, expires_at: result.expires_at }
  },
  async restore(): Promise<Session> {
    if (isTauri()) return invoke('auth_restore')
    if (!browserToken) throw { code: 'UNAUTHORIZED' }
    try { return await request('me') } catch (error) {
      if ((error as AuthError).code === 'UNAUTHORIZED') browserToken = null
      throw error
    }
  },
  async logout(): Promise<void> {
    if (isTauri()) return invoke('auth_logout')
    if (browserToken) await request('logout', {})
    browserToken = null
  },
}
export function message(error: unknown): string {
  const code = (error as AuthError)?.code
  return ({ INVALID_INPUT: '请检查账号和密码格式。', INVALID_CREDENTIALS: '账号或密码错误。', ACCOUNT_EXISTS: '该账号已注册，请直接登录。', UNAUTHORIZED: '登录已过期，请重新登录。', RATE_LIMITED: '操作过于频繁，请稍后重试。', VERSION_CONFLICT: '另一设备的进度已更新，请重新进入练习。', SECURE_STORAGE: '暂时无法保存登录状态，请重试。', ALREADY_SIGNED_IN: '请返回后重试。' } as Record<string, string>)[code] || '暂时无法连接，请重试。'
}
