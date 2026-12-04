import { invoke, isTauri } from '@tauri-apps/api/core'
export interface Account { id: string; username: string }
export interface Session { account: Account; expires_at: number }
export interface BankSummary { id: string; title: string; created_at: number }
export interface ImportJob { id: string; filename: string; mode: 'direct' | 'agent'; status: 'uploaded' | 'canceled' }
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
  return ({ INVALID_INPUT: '请检查账号和密码格式。', INVALID_CREDENTIALS: '账号或密码错误。', ACCOUNT_EXISTS: '该账号已注册，请直接登录。', UNAUTHORIZED: '登录已过期，请重新登录。', RATE_LIMITED: '操作过于频繁，请稍后重试。', SECURE_STORAGE: '暂时无法保存登录状态，请重试。', ALREADY_SIGNED_IN: '请返回后重试。' } as Record<string, string>)[code] || '暂时无法连接，请重试。'
}
