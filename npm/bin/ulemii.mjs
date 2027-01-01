#!/usr/bin/env node
import {spawn, spawnSync} from 'node:child_process'
import {readFileSync, mkdirSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {homedir} from 'node:os'
import {join} from 'node:path'

const args = process.argv.slice(2)
const native = fileURLToPath(new URL('./ulemii-native', import.meta.url))
const version = JSON.parse(readFileSync(new URL('../package.json', import.meta.url))).version
if (['--version','-V'].includes(args[0])) {
  console.log(version)
} else if (['--help','-h','help'].includes(args[0])) {
  console.log('ulemii                     Start a local workspace and open it in your browser\nulemii serve [options]     Run without opening a browser (see serve --help)\nulemii cloud               Open the hosted workspace for GitHub sign-in\nulemii --version')
} else if (args[0] === 'cloud') {
  process.exitCode = spawnSync('/usr/bin/open',['https://app.ulemii.com/']).status ?? 1
} else {
  const launch = args.length === 0
  if (launch) args.push('serve')
  process.umask(0o077)
  if (args[0] === 'serve' && !args.some(a => a === '--db' || a.startsWith('--db=') || a === '--help' || a === '-h')) {
    const dir = join(homedir(), '.local/share/ulemii')
    mkdirSync(dir, {recursive:true, mode:0o700})
    args.push('--db',join(dir,'workspace.redb'))
  }
  const child = spawn(native,args,{stdio:['inherit','inherit',launch?'pipe':'inherit']})
  if (launch) {
    let output = '', opened = false
    child.stderr.on('data',chunk => {
      process.stderr.write(chunk)
      if (opened) return
      output = (output + chunk).slice(-2048)
      if (output.includes('Ulemii listening on http://127.0.0.1:19620')) {
        opened = true
        spawn('/usr/bin/open',['http://127.0.0.1:19620/'],{stdio:'ignore'}).unref()
      }
    })
  }
  for (const signal of ['SIGINT','SIGTERM','SIGHUP']) process.on(signal,()=>child.kill(signal))
  child.on('error',err=>{console.error(err.message);process.exitCode=1})
  child.on('exit',(code,signal)=>{process.exitCode=code ?? (signal==='SIGINT'?130:1)})
}
