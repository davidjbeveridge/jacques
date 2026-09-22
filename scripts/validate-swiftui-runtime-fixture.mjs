#!/usr/bin/env node
/**
 * Explicit macOS-only SwiftUI window/state smoke check. It is deliberately not
 * part of the foundation gate because it opens a visible native application.
 */
import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';

const workspaceRoot = resolve(import.meta.dirname, '..');
const fixtureSource = join(workspaceRoot, 'fixtures/swiftui');
const productName = 'JACQUES SwiftUI Fixture';
const nativeBinaryName = 'JACQUESSwiftUIFixtureApp';
let runRoot;
let appPath;

if (process.platform !== 'darwin') {
  throw new Error('The SwiftUI native runtime fixture requires macOS; other hosts fail closed until equivalent desktop containment exists.');
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: 'utf8', ...options });
  if (result.error) throw new Error(`${command} failed to start: ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} failed (${result.signal || result.status}): ${(result.stderr || result.stdout || '').trim()}`);
  }
  return result.stdout || '';
}

function delay(milliseconds) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

function waitFor(label, predicate, timeoutMilliseconds = 10_000) {
  const until = Date.now() + timeoutMilliseconds;
  let lastError;
  while (Date.now() < until) {
    try {
      const value = predicate();
      if (value) return value;
    } catch (error) {
      lastError = error;
      if (/not authorized|not permitted/i.test(error.message)) throw error;
    }
    delay(100);
  }
  throw new Error(`Timed out waiting for ${label}${lastError ? `: ${lastError.message}` : '.'}`);
}

function fixtureProcesses() {
  if (!appPath) return [];
  const marker = join(appPath, 'Contents', 'MacOS', nativeBinaryName);
  return run('/bin/ps', ['-axo', 'pid=,command='])
    .split(/\r?\n/)
    .flatMap((line) => {
      const match = line.trim().match(/^(\d+)\s+(.*)$/);
      return match && match[2].includes(marker) ? [Number(match[1])] : [];
    });
}

function fixtureStopped(timeoutMilliseconds) {
  const until = Date.now() + timeoutMilliseconds;
  while (Date.now() < until) {
    if (fixtureProcesses().length === 0) return true;
    delay(100);
  }
  return fixtureProcesses().length === 0;
}

function stopFixtureProcesses() {
  for (const pid of fixtureProcesses()) {
    try {
      process.kill(pid, 'SIGTERM');
    } catch (error) {
      if (error.code !== 'ESRCH') throw error;
    }
  }
  if (fixtureStopped(5_000)) return;
  for (const pid of fixtureProcesses()) {
    try {
      process.kill(pid, 'SIGKILL');
    } catch (error) {
      if (error.code !== 'ESRCH') throw error;
    }
  }
  if (!fixtureStopped(2_000)) {
    throw new Error('Exact temporary SwiftUI fixture process did not exit after SIGTERM and SIGKILL.');
  }
}

function applescript(source, args) {
  return run('/usr/bin/osascript', ['-e', source, '--', ...args]).trim();
}

const verifyInitialWindow = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    if not (exists process processName) then error "fixture process is not visible to System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window is not visible"
      if (name of window 1) is not "JACQUES SwiftUI Fixture" then error "unexpected fixture window title"
      set windowContents to entire contents of window 1
      set loadingButtons to {}
      set textValues to {}
      repeat with candidate in windowContents
        try
          set candidateIdentifier to value of attribute "AXIdentifier" of candidate
          if candidateIdentifier is "jacques-swiftui-state-loading" then set end of loadingButtons to candidate
        end try
        try
          if (role of candidate) is "AXStaticText" then set end of textValues to value of candidate
        end try
      end repeat
      if (count of loadingButtons) is 0 then error "loading state action is absent"
      if textValues does not contain "Fixture state: Default" then error "default fixture state output is absent"
      if textValues does not contain "Inspection: AccountCard • defaultState • color.text" then error "default inspection output is absent"
    end tell
  end tell
  return "ready"
end run`,
  [productName, String(pid)],
) === 'ready';

function selectLoadingState(pid) {
  applescript(
    `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      set windowContents to entire contents of window 1
      set loadingButtons to {}
      repeat with candidate in windowContents
        try
          if (value of attribute "AXIdentifier" of candidate) is "jacques-swiftui-state-loading" then set end of loadingButtons to candidate
        end try
      end repeat
      if (count of loadingButtons) is 0 then error "loading state action is absent"
      click item 1 of loadingButtons
    end tell
  end tell
end run`,
    [productName, String(pid)],
  );
}

const verifyLoadingState = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window disappeared after state action"
      set windowContents to entire contents of window 1
      set textValues to {}
      repeat with candidate in windowContents
        try
          if (role of candidate) is "AXStaticText" then set end of textValues to value of candidate
        end try
      end repeat
      if textValues does not contain "Fixture state: Loading" then error "loading fixture state output is absent"
      if textValues does not contain "State detail: Loading account data" then error "loading fixture state detail is absent"
      if textValues does not contain "Inspection: AccountCard • loading • color.text" then error "loading inspection output is absent"
    end tell
  end tell
  return "loading"
end run`,
  [productName, String(pid)],
) === 'loading';

function stageApp(fixtureCopy, binaryPath) {
  appPath = join(runRoot, `${productName}.app`);
  const contents = join(appPath, 'Contents');
  const macOS = join(contents, 'MacOS');
  mkdirSync(macOS, { recursive: true });
  const stagedBinary = join(macOS, nativeBinaryName);
  copyFileSync(binaryPath, stagedBinary);
  chmodSync(stagedBinary, 0o755);
  writeFileSync(
    join(contents, 'Info.plist'),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>${nativeBinaryName}</string>
<key>CFBundleIdentifier</key><string>com.example.jacques.swiftui.fixture</string>
<key>CFBundleName</key><string>${productName}</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
`,
  );
  if (!existsSync(stagedBinary)) throw new Error(`Expected staged SwiftUI binary is missing: ${stagedBinary}`);
  return appPath;
}

function cleanup() {
  let cleanupError;
  try {
    stopFixtureProcesses();
  } catch (error) {
    cleanupError = error;
  }
  if (!cleanupError && runRoot) {
    const normalizedRoot = resolve(runRoot);
    if (!normalizedRoot.startsWith(`${resolve(tmpdir())}${sep}`)) {
      cleanupError = new Error(`Refusing to delete non-temporary runtime fixture directory: ${normalizedRoot}`);
    } else {
      rmSync(normalizedRoot, { recursive: true, force: true });
    }
  }
  if (cleanupError) throw cleanupError;
}

function exitForSignal(signal) {
  try {
    cleanup();
  } catch (error) {
    process.stderr.write(`SwiftUI fixture cleanup after ${signal} failed: ${error.message}\n`);
  }
  process.exit(signal === 'SIGINT' ? 130 : 143);
}

process.once('SIGINT', () => exitForSignal('SIGINT'));
process.once('SIGTERM', () => exitForSignal('SIGTERM'));

let failure;
try {
  runRoot = mkdtempSync(join(tmpdir(), 'jacques-swiftui-runtime-'));
  const fixtureCopy = join(runRoot, 'fixture');
  cpSync(fixtureSource, fixtureCopy, {
    recursive: true,
    filter: (path) => !['.build', 'dist'].includes(path.split(sep).at(-1)),
  });

  const scratchPath = join(fixtureCopy, '.build');
  run('swift', [
    'build',
    '--package-path', fixtureCopy,
    '--scratch-path', scratchPath,
    '--product', nativeBinaryName,
  ], { stdio: 'inherit' });
  const binPath = run('swift', [
    'build',
    '--package-path', fixtureCopy,
    '--scratch-path', scratchPath,
    '--show-bin-path',
  ]).trim();
  const sourceBinary = join(binPath, nativeBinaryName);
  if (!existsSync(sourceBinary)) throw new Error(`Expected SwiftUI product binary is missing: ${sourceBinary}`);

  const stagedApp = stageApp(fixtureCopy, sourceBinary);
  const normalizedAppPath = resolve(stagedApp);
  if (!normalizedAppPath.startsWith(`${resolve(runRoot)}${sep}`)) {
    throw new Error(`Refusing to launch a SwiftUI bundle outside the temporary run root: ${normalizedAppPath}`);
  }
  run('/usr/bin/open', ['-n', normalizedAppPath]);
  const [pid] = waitFor('exact temporary SwiftUI fixture process', () => {
    const pids = fixtureProcesses();
    return pids.length === 1 ? pids : false;
  });
  waitFor('native SwiftUI window and default inspection output', () => verifyInitialWindow(pid));
  selectLoadingState(pid);
  waitFor('native SwiftUI loading state and inspection output', () => verifyLoadingState(pid));
  process.stdout.write('swiftui fixture native runtime passed\n');
} catch (error) {
  failure = error;
}

try {
  cleanup();
} catch (cleanupError) {
  failure = failure
    ? new AggregateError([failure, cleanupError], 'SwiftUI fixture validation and cleanup failed.')
    : cleanupError;
}
if (failure) throw failure;
