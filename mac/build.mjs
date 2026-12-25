// Builds dist/Kradat.dmg on a Mac with the Swift compiler of Xcode.  node mac/build.mjs
// dmgbuild (mac/requirements.txt) lays out the window of the disk image; PYTHON names the python that has it.
// With --test 9.9.9 it makes dist/test-9.9.9.dmg for mac/test.mjs, which can press keys and looks for updates on this computer only.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync, rmSync, cpSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const mac = path.dirname(fileURLToPath(import.meta.url)), root = path.dirname(mac), dist = path.join(root, 'dist'), test = process.argv[2] === '--test' && process.argv[3];
const work = path.join(dist, test ? 'mac-' + test : 'mac'), app = path.join(work, 'Kradat.app'), C = f => path.join(app, 'Contents', f), R = f => C('Resources/' + f);
const sh = (c, ...a) => execFileSync(c, a, { stdio: 'inherit' });
rmSync(work, { recursive: true, force: true }); mkdirSync(C('MacOS'), { recursive: true }); mkdirSync(R(''), { recursive: true });

// The version lives in package.json only.
const version = test || JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8')).version, MIN = '13.0';

// One program for Apple silicon and Intel.
const parts = ['arm64', 'x86_64'].map(cpu => {
  const out = path.join(work, cpu);
  sh('xcrun', 'swiftc', '-O', '-swift-version', '5', '-target', `${cpu}-apple-macos${MIN}`, ...test ? ['-D', 'TEST', '-D', 'TESTFEED'] : [], '-o', out, ...['main', 'Bridge', 'Update', 'Test'].map(f => path.join(mac, f + '.swift')));
  return out;
});
sh('lipo', '-create', '-output', C('MacOS/Kradat'), ...parts);

const kind = (name, ext, role = 'Editor') => `<dict><key>CFBundleTypeName</key><string>${name}</string><key>CFBundleTypeRole</key><string>${role}</string><key>LSHandlerRank</key><string>Alternate</string><key>LSItemContentTypes</key><array><string>${ext}</string></array></dict>`;
writeFileSync(C('Info.plist'), `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.madara1150.kradat</string>
<key>CFBundleExecutable</key><string>Kradat</string>
<key>CFBundleName</key><string>Kradat</string>
<key>CFBundleDisplayName</key><string>Kradat</string>
<key>LSHasLocalizedDisplayName</key><true/>
<key>CFBundleIconFile</key><string>Kradat</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>CFBundleDevelopmentRegion</key><string>th</string>
<key>CFBundleLocalizations</key><array><string>th</string><string>en</string></array>
<key>LSMinimumSystemVersion</key><string>${MIN}</string>
<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticTermination</key><false/>
<key>NSSupportsSuddenTermination</key><false/>
<key>NSHumanReadableCopyright</key><string>© 2026 madara1150</string>
${test ? '<key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoads</key><true/></dict>' : ''}
<key>CFBundleDocumentTypes</key><array>${kind('Word', 'org.openxmlformats.wordprocessingml.document')}${kind('Excel', 'org.openxmlformats.spreadsheetml.sheet')}${kind('PDF', 'com.adobe.pdf')}${kind('CSV', 'public.comma-separated-values-text')}${kind('Text', 'public.plain-text')}</array>
</dict></plist>
`);
for (const l of ['th', 'en']) { mkdirSync(R(l + '.lproj')); writeFileSync(R(l + '.lproj/InfoPlist.strings'), 'CFBundleDisplayName = "กระดาษ";\nCFBundleName = "กระดาษ";\n'); }
cpSync(path.join(root, 'app'), R('app'), { recursive: true }); cpSync(path.join(root, 'licenses'), R('licenses'), { recursive: true }); cpSync(path.join(root, 'LICENSE.md'), R('LICENSE.md'));

const set = path.join(work, 'Kradat.iconset'); mkdirSync(set);
for (const s of [16, 32, 128, 256, 512]) for (const k of [1, 2]) sh('sips', '-z', s * k, s * k, path.join(mac, 'icon.png'), '--out', path.join(set, `icon_${s}x${s}${k > 1 ? '@2x' : ''}.png`));
sh('iconutil', '-c', 'icns', set, '-o', R('Kradat.icns'));

// Signed only for itself: Apple silicon runs nothing unsigned. A Developer ID and notarization would need a paid Apple account.
sh('xattr', '-cr', app); sh('codesign', '--force', '--sign', '-', app); sh('codesign', '--verify', '--deep', '--strict', app); sh('plutil', '-lint', C('Info.plist'));

const out = path.join(dist, test ? `test-${test}.dmg` : 'Kradat.dmg');
rmSync(out, { force: true });
sh(process.env.PYTHON || 'python3', '-m', 'dmgbuild', '-s', path.join(mac, 'dmg.py'), '-D', 'app=' + app, '-D', 'here=' + mac, 'กระดาษ', out);
console.log(out, version, (statSync(out).size / 1048576).toFixed(1), 'MB');
