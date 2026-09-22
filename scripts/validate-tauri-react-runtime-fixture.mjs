#!/usr/bin/env node
/**
 * Explicit macOS-only Tauri WebView/native-boundary smoke check. It is
 * intentionally not part of the foundation gate because it presents a visible
 * app window.
 */
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, sep } from 'node:path';

const workspaceRoot = resolve(import.meta.dirname, '..');
const fixtureSource = join(workspaceRoot, 'fixtures/tauri-react-static');
const productName = 'JACQUES Tauri React Static Fixture';
const nativeBinaryName = 'jacques-tauri-react-fixture';
const initialWindowTitle = productName;
const webviewActionWindowTitle = 'JACQUES Tauri React Fixture — webview action active';
const activatedWindowTitle = 'JACQUES Tauri React Fixture — native menu active';
const inputRetentionVerifiedWindowTitle = 'JACQUES Tauri React Fixture — uncontrolled input retained';
const initialBridgeStatus = 'Ready for native bridge';
const acknowledgedBridgeStatus = 'Native bridge acknowledged';
const runtimeRunId = process.env.JACQUES_PHASE_4A_RUNTIME_RUN_ID;
if (runtimeRunId !== undefined && !/^[0-9a-f]{32}$/.test(runtimeRunId)) {
  throw new Error('JACQUES_PHASE_4A_RUNTIME_RUN_ID must be exactly 32 lowercase hexadecimal characters.');
}
function emitRuntimeResult() {
  if (runtimeRunId === undefined) return;
  process.stdout.write(`JACQUES_PHASE_4A_RUNTIME_RESULT ${JSON.stringify({ schemaVersion: 'jacques-phase-4a-runtime-result/v1', target: 'tauri-react', runId: runtimeRunId, outcome: 'passed' })}\n`);
}
let runRoot;
let appPath;
const staticOnly = process.argv.slice(2).includes('--static');

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: 'utf8', ...options });
  if (result.error) throw new Error(`${command} failed to start: ${result.error.message}`);
  if (result.status !== 0) {
    const output = (result.stderr || result.stdout || '').trim().split(/\r?\n/).at(-1) || 'no diagnostic output';
    throw new Error(`${command} failed (${result.signal || result.status}): ${output}`);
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
    throw new Error('Exact temporary Tauri fixture process did not exit after SIGTERM and SIGKILL.');
  }
}

function applescript(source, args) {
  return run('/usr/bin/osascript', ['-e', source, '--', ...args]).trim();
}

function verifyStaticFixtureContract() {
  const app = readFileSync(join(fixtureSource, 'src/App.jsx'), 'utf8');
  const styles = readFileSync(join(fixtureSource, 'src/App.module.css'), 'utf8');
  const requiredAppMarkers = [
    "import styles from './App.module.css';",
    'data-jacques-token="color.action.primary"',
    'data-jacques-variant="default"',
    'data-jacques-state="ready"',
    'data-jacques-controlled-toggle',
    'data-jacques-uncontrolled-input',
    'ref={uncontrolledInputRef}',
    'defaultValue="seed"',
    "invoke('record_input_retention'",
    'data-jacques-child-action',
    'data-jacques-slot-content',
    'data-jacques-frame-border="2px"',
    'role="status"',
    'aria-live="polite"',
    'aria-atomic="true"',
  ];
  for (const marker of requiredAppMarkers) {
    if (!app.includes(marker)) throw new Error(`Tauri common fixture marker is absent: ${marker}`);
  }
  if (!/--jacques-color-action-primary\s*:\s*[^;{}]+;/.test(styles)) {
    throw new Error('Tauri common fixture does not declare the color.action.primary token.');
  }
  if (!/\.behaviorFrame\s*\{[^{}]*\bborder:\s*2px\s+solid\s+var\(\s*--jacques-color-action-primary\s*\)\s*;[^{}]*\}/.test(styles)) {
    throw new Error('Tauri common fixture does not use color.action.primary for the scoped 2px semantic frame.');
  }
  if (!/<section\b(?=[^>]*\bclassName=\{\s*styles\.behaviorFrame\s*\})(?=[^>]*\bdata-jacques-behavior-frame\b)[^>]*>/.test(app)) {
    throw new Error('Tauri common fixture does not assign the behaviorFrame CSS-module class to its behavior frame.');
  }
  const native = readFileSync(join(fixtureSource, 'src-tauri/src/main.rs'), 'utf8');
  for (const marker of [
    'fn record_input_retention(',
    'controlled && input_value == "seed"',
    '!controlled && input_value == "persisted"',
    'INPUT_RETENTION_VERIFIED_WINDOW_TITLE',
    'SET_PERSISTED_INPUT_MENU_ID',
    'Set persisted input',
    'window.eval(',
  ]) {
    if (!native.includes(marker)) throw new Error(`Tauri input-retention bridge marker is absent: ${marker}`);
  }
}

if (staticOnly) {
  verifyStaticFixtureContract();
  process.stdout.write('tauri-react fixture static contract passed\n');
  process.exit(0);
}

if (process.platform !== 'darwin') {
  throw new Error('The Tauri native runtime fixture requires macOS; other hosts fail closed until equivalent desktop containment exists.');
}

const verifyInitialWindowMenuAndWebView = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  set expectedTitle to item 3 of argv
  set expectedStatus to item 4 of argv
  tell application "System Events"
    if not (exists process processName) then error "fixture process is not visible to System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window is not visible"
      if (name of window 1) is not expectedTitle then error "unexpected fixture window title"
      if not (exists menu bar item processName of menu bar 1) then error "fixture application menu is not visible"
      tell menu bar item processName of menu bar 1
        if not (exists menu item "About JACQUES Fixture" of menu 1) then error "fixture menu action is absent"
      end tell
      set windowContents to entire contents of window 1
      set bridgeButtons to {}
      set textValues to {}
      repeat with candidate in windowContents
        try
          if (role of candidate) is "AXButton" then
            set candidateIdentifier to ""
            set candidateName to ""
            set candidateDescription to ""
            try
              set candidateIdentifier to value of attribute "AXIdentifier" of candidate
            end try
            try
              set candidateName to name of candidate
            end try
            try
              set candidateDescription to description of candidate
            end try
            if candidateIdentifier is "jacques-tauri-webview-activate" or candidateName is "Activate Tauri bridge" or candidateDescription is "Activate Tauri bridge" then set end of bridgeButtons to candidate
          end if
        end try
        try
          if (role of candidate) is "AXStaticText" then set end of textValues to value of candidate
        end try
      end repeat
      if (count of bridgeButtons) is 0 then error "named Tauri WebView bridge control is absent"
      if textValues does not contain expectedStatus then error "initial WebView bridge status is absent"
    end tell
  end tell
  return "ready"
end run`,
  [productName, String(pid), initialWindowTitle, initialBridgeStatus],
) === 'ready';

function activateWebViewBridge(pid) {
  applescript(
    `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      set frontmost to true
      set windowContents to entire contents of window 1
      set bridgeButtons to {}
      repeat with candidate in windowContents
        try
          if (role of candidate) is "AXButton" then
            set candidateIdentifier to ""
            set candidateName to ""
            set candidateDescription to ""
            try
              set candidateIdentifier to value of attribute "AXIdentifier" of candidate
            end try
            try
              set candidateName to name of candidate
            end try
            try
              set candidateDescription to description of candidate
            end try
            if candidateIdentifier is "jacques-tauri-webview-activate" or candidateName is "Activate Tauri bridge" or candidateDescription is "Activate Tauri bridge" then set end of bridgeButtons to candidate
          end if
        end try
      end repeat
      if (count of bridgeButtons) is 0 then error "named Tauri WebView bridge control is absent"
      click item 1 of bridgeButtons
    end tell
  end tell
end run`,
    [productName, String(pid)],
  );
}

const verifyCommonFixtureInitialState = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      set windowContents to entire contents of window 1
      set controlledToggle to missing value
      set childAction to missing value
      set inputField to missing value
      set slotFound to false
      set childEventFound to false
      repeat with candidate in windowContents
        try
          if (role of candidate) is "AXButton" or (role of candidate) is "AXCheckBox" then
            set candidateIdentifier to ""
            set candidateName to ""
            set candidateDescription to ""
            try
              set candidateIdentifier to value of attribute "AXIdentifier" of candidate
            end try
            try
              set candidateName to name of candidate
            end try
            try
              set candidateDescription to description of candidate
            end try
            if candidateIdentifier is "jacques-tauri-controlled-toggle" or candidateName is "Toggle controlled state" or candidateName is "Controlled: off" or candidateName is "Controlled: on" or candidateDescription is "Toggle controlled state" then set controlledToggle to candidate
            if candidateIdentifier is "jacques-tauri-child-action" or candidateName is "Child action" or candidateDescription is "Child action" then set childAction to candidate
          end if
          if (role of candidate) is "AXTextField" then
            set candidateIdentifier to ""
            set candidateName to ""
            set candidateDescription to ""
            try
              set candidateIdentifier to value of attribute "AXIdentifier" of candidate
            end try
            try
              set candidateName to name of candidate
            end try
            try
              set candidateDescription to description of candidate
            end try
            if candidateIdentifier is "jacques-tauri-uncontrolled-input" or candidateName is "Uncontrolled value" or candidateDescription is "Uncontrolled value" then set inputField to candidate
          end if
          try
            if value of candidate is "Shared slot content" then set slotFound to true
          end try
          try
            if name of candidate is "Shared slot content" then set slotFound to true
          end try
          try
            if description of candidate is "Shared slot content" then set slotFound to true
          end try
          try
            if value of candidate is "Child events: 0" then set childEventFound to true
          end try
          try
            if name of candidate is "Child events: 0" then set childEventFound to true
          end try
          try
            if description of candidate is "Child events: 0" then set childEventFound to true
          end try
        end try
      end repeat
      if controlledToggle is missing value or childAction is missing value then error "common fixture buttons are absent"
      if inputField is missing value then error "uncontrolled input is absent"
      if not slotFound then error "slot content is absent"
      if not childEventFound then error "child event counter is absent"
      set targetToggle to controlledToggle
      set toggleName to ""
      try
        set toggleName to name of targetToggle
      end try
      if toggleName is not "Toggle controlled state" then
        set toggleName to ""
        try
          set toggleName to description of targetToggle
        end try
      end if
      if toggleName is not "Toggle controlled state" then error "toggle accessible name is absent"
      if (value of targetToggle) is not 0 then error "controlled toggle did not start unpressed"
      set focused of targetToggle to true
      key code 36
      delay 0.2
      if (value of targetToggle) is not 1 then error "Enter did not set the pressed state"
      if not (exists menu bar item processName of menu bar 1) then error "fixture input-probe menu is absent"
      tell menu bar item processName of menu bar 1
        if not (exists menu item "Set persisted input" of menu 1) then error "fixture input-probe action is absent"
        click menu item "Set persisted input" of menu 1
      end tell
      delay 0.2
      perform action "AXPress" of childAction
      delay 0.2
      set windowContents to entire contents of window 1
      set childEventAfterFound to false
      repeat with candidate in windowContents
        try
          if value of candidate is "Child events: 1" then set childEventAfterFound to true
        end try
        try
          if name of candidate is "Child events: 1" then set childEventAfterFound to true
        end try
        try
          if description of candidate is "Child events: 1" then set childEventAfterFound to true
        end try
      end repeat
      if not childEventAfterFound then error "child-to-parent event was not observed"
      set focused of targetToggle to true
      key code 49
      delay 0.1
      if (value of targetToggle) is not 0 then error "Space did not clear the pressed state"
    end tell
  end tell
  return "common-contract-passed"
end run`,
  [productName, String(pid)],
) === 'common-contract-passed';

const verifyInputRetentionBridgeResult = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  set expectedTitle to item 3 of argv
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window disappeared during input-retention verification"
      if (name of window 1) is not expectedTitle then
        set probeStatus to ""
        set windowContents to entire contents of window 1
        repeat with candidate in windowContents
          try
            set candidateValue to value of candidate as text
            if candidateValue starts with "Input retention probe failed:" then set probeStatus to candidateValue
          end try
        end repeat
        error "uncontrolled input was not retained across the controlled rerender; observed title: " & (name of window 1) & "; observed probe: " & probeStatus
      end if
    end tell
  end tell
  return "input-retention-verified"
end run`,
  [productName, String(pid), inputRetentionVerifiedWindowTitle],
) === 'input-retention-verified';

const verifyWebViewBridgeResult = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  set expectedTitle to item 3 of argv
  set expectedStatus to item 4 of argv
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window disappeared after WebView bridge action"
      if (name of window 1) is not expectedTitle then error "WebView bridge action did not update the fixture window title"
      set windowContents to entire contents of window 1
      set textValues to {}
      repeat with candidate in windowContents
        try
          if (role of candidate) is "AXStaticText" then set end of textValues to value of candidate
        end try
      end repeat
      if textValues does not contain expectedStatus then error "acknowledged WebView bridge status is absent"
    end tell
  end tell
  return "bridge-acknowledged"
end run`,
  [productName, String(pid), webviewActionWindowTitle, acknowledgedBridgeStatus],
) === 'bridge-acknowledged';

function activateNativeMenuAction(pid) {
  applescript(
    `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      tell menu bar item processName of menu bar 1
        click menu item "About JACQUES Fixture" of menu 1
      end tell
    end tell
  end tell
end run`,
    [productName, String(pid)],
  );
}

const verifyActivatedWindow = (pid) => applescript(
  `on run argv
  set processName to item 1 of argv
  set targetPID to (item 2 of argv) as integer
  set expectedTitle to item 3 of argv
  tell application "System Events"
    set fixtureProcess to process processName
    if (unix id of fixtureProcess) is not targetPID then error "fixture process identity does not match the temporary app"
    tell fixtureProcess
      if not (exists window 1) then error "fixture window disappeared after native menu action"
      if (name of window 1) is not expectedTitle then error "native menu action did not update the fixture window title"
    end tell
  end tell
  return "activated"
end run`,
  [productName, String(pid), activatedWindowTitle],
) === 'activated';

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
    process.stderr.write(`Tauri fixture cleanup after ${signal} failed: ${error.message}\n`);
  }
  process.exit(signal === 'SIGINT' ? 130 : 143);
}

process.once('SIGINT', () => exitForSignal('SIGINT'));
process.once('SIGTERM', () => exitForSignal('SIGTERM'));

let failure;
try {
  verifyStaticFixtureContract();
  runRoot = mkdtempSync(join(tmpdir(), 'jacques-tauri-react-runtime-'));
  const fixtureCopy = join(runRoot, 'fixture');
  cpSync(fixtureSource, fixtureCopy, {
    recursive: true,
    filter: (path) => !['node_modules', 'dist', 'target'].includes(path.split(sep).at(-1)),
  });

  run('npm', ['ci', '--no-audit', '--no-fund'], { cwd: fixtureCopy, stdio: 'inherit' });
  run('npm', ['run', 'tauri', '--', 'build', '--bundles', 'app', '--no-sign'], {
    cwd: fixtureCopy,
    stdio: 'inherit',
  });

  appPath = join(fixtureCopy, 'src-tauri', 'target', 'release', 'bundle', 'macos', `${productName}.app`);
  const normalizedAppPath = resolve(appPath);
  if (!normalizedAppPath.startsWith(`${resolve(runRoot)}${sep}`) || !existsSync(normalizedAppPath)) {
    throw new Error(`Expected temporary Tauri app bundle was not produced: ${normalizedAppPath}`);
  }

  run('/usr/bin/open', ['-n', normalizedAppPath]);
  const [pid] = waitFor('exact temporary Tauri fixture process', () => {
    const pids = fixtureProcesses();
    return pids.length === 1 ? pids : false;
  });
  waitFor('native Tauri window, application menu, and WebView content', () => verifyInitialWindowMenuAndWebView(pid));
  verifyCommonFixtureInitialState(pid);
  waitFor('uncontrolled input retention through the native WebView bridge', () => verifyInputRetentionBridgeResult(pid));
  activateWebViewBridge(pid);
  waitFor('WebView-native bridge action result', () => verifyWebViewBridgeResult(pid));
  activateNativeMenuAction(pid);
  waitFor('native menu action result', () => verifyActivatedWindow(pid));
  process.stdout.write('tauri-react fixture WebView-native runtime passed\n');
} catch (error) {
  failure = error;
}

try {
  cleanup();
} catch (cleanupError) {
  failure = failure
    ? new AggregateError([failure, cleanupError], 'Tauri fixture validation and cleanup failed.')
    : cleanupError;
}
if (failure) throw failure;
emitRuntimeResult();
