// Builds dist/KradatSetup.exe with the C# compiler that is part of Windows. Nothing is downloaded.  node win/build.mjs
// With --test 9.9.9 it makes dist/test-9.9.9.exe for test/update.mjs, which looks for updates on this computer only (or, with --github, at the real place).
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, readdirSync, statSync, mkdirSync, rmSync } from 'node:fs';
import { deflateRawSync, crc32 } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const win = path.dirname(fileURLToPath(import.meta.url)), root = path.dirname(win), dist = path.join(root, 'dist'), work = path.join(dist, process.argv[2] === '--test' ? 'build-test' : 'build');
const fw = path.join(process.env.WINDIR, 'Microsoft.NET', 'Framework64', 'v4.0.30319'), W = f => path.join(win, f), B = f => path.join(work, f);
rmSync(work, { recursive: true, force: true }); mkdirSync(work, { recursive: true });

// The version lives in package.json only.
const test = process.argv[2] === '--test' && process.argv[3], version = test || JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8')).version;
writeFileSync(B('Version.cs'), `using System.Reflection;\n[assembly: AssemblyVersion("${version}.0")]\n[assembly: AssemblyFileVersion("${version}.0")]\n[assembly: AssemblyInformationalVersion("${version}")]\n[assembly: AssemblyCopyright("Copyright 2026 madara1150")]\nstatic class Build { public const string Version = "${version}"; }\n`);

const csc = (out, code, ...more) => execFileSync(path.join(fw, 'csc.exe'), ['/nologo', '/codepage:65001', '/utf8output', '/optimize+', '/warnaserror+', '/target:winexe', `/win32icon:${W('kradat.ico')}`, `/win32manifest:${W('app.manifest')}`, `/out:${out}`, ...more, W(code), B('Version.cs')], { stdio: 'inherit' });
const ui = [`/lib:${path.join(fw, 'WPF')}`, '/r:PresentationFramework.dll,PresentationCore.dll,WindowsBase.dll,System.Xaml.dll,System.Windows.Forms.dll,System.IO.Compression.dll,System.IO.Compression.FileSystem.dll', `/resource:${W('Setup.xaml')},Setup.xaml`];

function zip(files) {
  const parts = [], dir = []; let at = 0;
  for (const [file, name] of files) {
    const b = readFileSync(file), z = deflateRawSync(b, { level: 9 }), n = Buffer.from(name), t = statSync(file).mtime, h = Buffer.alloc(30), c = Buffer.alloc(46);
    const time = t.getHours() << 11 | t.getMinutes() << 5 | t.getSeconds() >> 1, day = t.getFullYear() - 1980 << 9 | t.getMonth() + 1 << 5 | t.getDate();
    const same = (o, i) => { o.writeUInt16LE(20, i); o.writeUInt16LE(0x800, i + 2); o.writeUInt16LE(8, i + 4); o.writeUInt16LE(time, i + 6); o.writeUInt16LE(day, i + 8); o.writeUInt32LE(crc32(b), i + 10); o.writeUInt32LE(z.length, i + 14); o.writeUInt32LE(b.length, i + 18); o.writeUInt16LE(n.length, i + 22); };
    h.writeUInt32LE(0x04034b50, 0); same(h, 4); c.writeUInt32LE(0x02014b50, 0); c.writeUInt16LE(20, 4); same(c, 6); c.writeUInt32LE(at, 42);
    parts.push(h, n, z); dir.push(c, n); at += 30 + n.length + z.length;
  }
  const d = Buffer.concat(dir), e = Buffer.alloc(22); e.writeUInt32LE(0x06054b50, 0); e.writeUInt16LE(files.length, 8); e.writeUInt16LE(files.length, 10); e.writeUInt32LE(d.length, 12); e.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, d, e]);
}

csc(B('Kradat.exe'), 'Kradat.cs', '/r:System.Windows.Forms.dll,System.Drawing.dll,System.Web.Extensions.dll', W('Update.cs'), ...test && !process.argv.includes('--github') ? ['/define:TESTFEED'] : []);
csc(B('Uninstall.exe'), 'Setup.cs', ...ui, '/define:UNINSTALL');
const all = (from, to) => readdirSync(path.join(root, from), { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => path.join(f.parentPath, f.name)).map(f => [f, `${to}/${path.relative(path.join(root, from), f).replaceAll('\\', '/')}`]);
writeFileSync(B('payload.zip'), zip([[B('Kradat.exe'), 'Kradat.exe'], [B('Uninstall.exe'), 'Uninstall.exe'], ...all('app', 'app'), ...all('licenses', 'licenses'), [path.join(root, 'LICENSE.md'), 'LICENSE.md']]));
const out = path.join(dist, test ? `test-${test}.exe` : 'KradatSetup.exe');
csc(out, 'Setup.cs', ...ui, `/resource:${B('payload.zip')},payload.zip`);
console.log(out, version, (statSync(out).size / 1048576).toFixed(1), 'MB');
