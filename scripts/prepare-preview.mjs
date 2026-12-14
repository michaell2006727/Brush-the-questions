// Package the already-reviewed UI without maintaining a second source copy.
import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const source = new URL('../apps/android-preview/ui/', import.meta.url)
const publicRoot = new URL('../build/client-public/', import.meta.url)
const destination = new URL('../build/client-public/preview/', import.meta.url)
// Only this generated directory may be cleaned, including on Windows.
const expected = resolve(dirname(fileURLToPath(import.meta.url)), '../build/client-public')
if (resolve(fileURLToPath(publicRoot)) !== expected) throw new Error('Unexpected output path')
await rm(expected, { recursive: true, force: true })
await cp(new URL('../apps/android/brand/', import.meta.url), new URL('brand/', publicRoot), { recursive: true })
if (!process.argv.includes('--without-preview')) {
  await mkdir(destination, { recursive: true })
  await cp(source, destination, { recursive: true })
  const htmlPath = new URL('index.html', destination)
  const html = await readFile(htmlPath, 'utf8')
  await writeFile(htmlPath, html.replace('<body>', `<body>
<aside style="position:fixed;top:0;left:0;right:0;z-index:9999;background:#171717;color:#fff;text-align:center;font:12px/28px system-ui">示例体验 · 本机数据 <a style="color:#fff" href="../index.html">返回</a></aside>`))
}
const notices = new URL('notices/', publicRoot)
await mkdir(notices, { recursive: true })
for (const name of ['LICENSE', 'NOTICE', 'THIRD_PARTY_LICENSES.csv']) {
  await cp(new URL(`../${name}`, import.meta.url), new URL(name, notices))
}
if (!process.argv.includes('--without-preview')) {
  const escape = text => text.replace(/[&<>]/g, char => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[char])
  const notice = await readFile(new URL('NOTICE', notices), 'utf8')
  const license = await readFile(new URL('LICENSE', notices), 'utf8')
  await writeFile(new URL('index.html', notices), `<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>开源声明</title><body><a href="../index.html">返回</a><h1>开源声明</h1><pre style="white-space:pre-wrap;overflow-wrap:anywhere">${escape(notice)}\n${escape(license)}</pre><a href="./THIRD_PARTY_LICENSES.csv">上游第三方声明</a></body></html>`)
}
console.log(`Prepared app assets: ${fileURLToPath(publicRoot)}`)
