// Prepare only the production client assets and required license notices.
import { cp, mkdir, rm } from 'node:fs/promises'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const projectRoot = fileURLToPath(new URL('../', import.meta.url))
const publicRoot = fileURLToPath(new URL('../build/client-public/', import.meta.url))
if (resolve(publicRoot) !== resolve(projectRoot, 'build/client-public')) {
  throw new Error('Unexpected generated client asset path')
}
await rm(publicRoot, { recursive: true, force: true })
await cp(new URL('../apps/android/brand/', import.meta.url), new URL('brand/', new URL('../build/client-public/', import.meta.url)), { recursive: true })
const notices = new URL('../build/client-public/notices/', import.meta.url)
await mkdir(notices, { recursive: true })
for (const name of ['LICENSE', 'NOTICE', 'THIRD_PARTY_LICENSES.csv']) {
  await cp(new URL('../' + name, import.meta.url), new URL(name, notices))
}
console.log('Prepared production client assets: ' + publicRoot)
