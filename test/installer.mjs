// Installs, uses, updates and removes dist/KradatSetup.exe with real clicks inside Windows Sandbox.  node test/installer.mjs
// Windows on this computer may block the unsigned file; the sandbox is a clean, throwaway Windows.
import { mkdtempSync, mkdirSync, copyFileSync, writeFileSync, readFileSync, existsSync } from 'node:fs';
import { execFileSync, spawn } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
const at = f => new URL(f, import.meta.url), tmp = mkdtempSync(path.join(os.tmpdir(), 'kradat-sandbox-')), In = path.join(tmp, 'in'), Out = path.join(tmp, 'out');
mkdirSync(In); mkdirSync(Out);
copyFileSync(at('../dist/KradatSetup.exe'), path.join(In, 'KradatSetup.exe')); copyFileSync(at('installer.ps1'), path.join(In, 'test.ps1'));
const map = (h, s, ro) => `<MappedFolder><HostFolder>${h}</HostFolder><SandboxFolder>${s}</SandboxFolder><ReadOnly>${ro}</ReadOnly></MappedFolder>`;
writeFileSync(path.join(tmp, 'k.wsb'), `<Configuration><Networking>Disable</Networking><MappedFolders>${map(In, 'C:\\in', true)}${map(Out, 'C:\\out', false)}</MappedFolders><LogonCommand><Command>powershell.exe -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\\in\\test.ps1</Command></LogonCommand></Configuration>`);
const ids = () => execFileSync('wsb.exe', ['list'], { encoding: 'utf8' }).split(/\s+/).filter(x => /^[0-9a-f-]{36}$/.test(x)), before = ids();
if (before.length) { console.error('Windows Sandbox เปิดอยู่แล้ว ปิดก่อนแล้วลองใหม่'); process.exit(1); }
spawn(path.join(process.env.WINDIR, 'System32', 'WindowsSandbox.exe'), [path.join(tmp, 'k.wsb')], { detached: true, stdio: 'ignore' }).unref();
const log = path.join(Out, 'log.txt'), read = () => existsSync(log) ? readFileSync(log, 'utf8') : '';
for (let i = 0; i < 150 && !read().includes(' END'); i++) await new Promise(r => setTimeout(r, 1000));
for (const id of ids()) execFileSync('wsb.exe', ['stop', '--id', id]);
const t = read(); console.log(t, '\npictures:', Out);
process.exit(t.includes(' END') && !/FAIL|SCRIPT ERROR/.test(t) ? 0 : 1);
