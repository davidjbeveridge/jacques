/**
 * Bounded keyboard and accessibility-tree proof shared by the four locked
 * Vite SSR fixtures. It drives one native button through local Chromium CDP;
 * it does not attempt a screen-reader, tab-order, or conformance audit.
 */

const controlSelector = '[data-jacques-controlled-toggle]';
const statusSelector = '[data-jacques-controlled-status]';
const controlName = 'Toggle controlled state';

async function inspectState(evaluate) {
  return evaluate(`(() => {
    const control = document.querySelector(${JSON.stringify(controlSelector)});
    const status = document.querySelector(${JSON.stringify(statusSelector)});
    if (!(control instanceof HTMLButtonElement) || !(status instanceof HTMLElement)) return null;
    const style = getComputedStyle(status);
    return {
      focused: document.activeElement === control,
      documentFocused: document.hasFocus(),
      tabIndex: control.tabIndex,
      type: control.type,
      name: control.getAttribute('aria-label'),
      pressed: control.getAttribute('aria-pressed'),
      statusRole: status.getAttribute('role'),
      statusLive: status.getAttribute('aria-live'),
      statusAtomic: status.getAttribute('aria-atomic'),
      statusText: status.textContent?.trim(),
      statusVisible: !status.hidden
        && status.getAttribute('aria-hidden') !== 'true'
        && style.display !== 'none'
        && style.visibility !== 'hidden'
        && style.opacity !== '0'
        && status.getClientRects().length > 0,
    };
  })()`);
}

function assertion(condition, message) {
  if (!condition) throw new Error(message);
}

function describe(value) {
  return JSON.stringify(value);
}

function propertyValue(node, name) {
  return node.properties?.find((property) => property.name === name)?.value?.value;
}

async function accessibilityNode(client, selector) {
  const objectGroup = 'jacques-vite-keyboard-accessibility';
  const resolved = await client.send('Runtime.evaluate', {
    expression: `document.querySelector(${JSON.stringify(selector)})`,
    objectGroup,
    returnByValue: false,
  });
  try {
    if (resolved.exceptionDetails || !resolved.result?.objectId) {
      throw new Error(`Unable to resolve ${selector} in the local browser accessibility tree.`);
    }
    const result = await client.send('Accessibility.getPartialAXTree', {
      objectId: resolved.result.objectId,
      fetchRelatives: false,
    });
    const node = result.nodes?.[0];
    if (!node) throw new Error(`Local browser accessibility tree has no node for ${selector}.`);
    return {
      role: node.role?.value,
      name: node.name?.value,
      pressed: propertyValue(node, 'pressed'),
      live: propertyValue(node, 'live'),
      atomic: propertyValue(node, 'atomic'),
    };
  } finally {
    await client.send('Runtime.releaseObjectGroup', { objectGroup });
  }
}

async function press(client, key, code, keyCode) {
  const text = key === 'Enter' ? '\r' : key;
  const identifiers = { key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode };
  await client.send('Input.dispatchKeyEvent', { type: 'keyDown', text, unmodifiedText: text, ...identifiers });
  await client.send('Input.dispatchKeyEvent', { type: 'keyUp', ...identifiers });
}

async function waitForState(evaluate, sleep, expectedPressed, fixtureName) {
  let last;
  for (let attempt = 0; attempt < 40; attempt += 1) {
    last = await inspectState(evaluate);
    if (last?.pressed === expectedPressed && last.statusText === `Controlled state: ${expectedPressed === 'true' ? 'on' : 'off'}`) return last;
    await sleep(25);
  }
  throw new Error(`${fixtureName} keyboard state did not become ${expectedPressed}: ${describe(last)}`);
}

function assertStateContract(state, expectedPressed, fixtureName) {
  assertion(state?.documentFocused && state.tabIndex === 0 && state.type === 'button' && state.name === controlName, `${fixtureName} control is not a stable named keyboard-focusable button: ${describe(state)}`);
  assertion(state.pressed === expectedPressed, `${fixtureName} control has unexpected pressed state: ${describe(state)}`);
  assertion(state.statusRole === 'status' && state.statusLive === 'polite' && state.statusAtomic === 'true' && state.statusVisible, `${fixtureName} visible live status contract failed: ${describe(state)}`);
  assertion(state.statusText === `Controlled state: ${expectedPressed === 'true' ? 'on' : 'off'}`, `${fixtureName} visible state did not match the control: ${describe(state)}`);
}

async function assertAccessibilityContract(client, expectedPressed, fixtureName) {
  const control = await accessibilityNode(client, controlSelector);
  const status = await accessibilityNode(client, statusSelector);
  assertion(control.role === 'button' && control.name === controlName && String(control.pressed) === expectedPressed, `${fixtureName} browser accessibility control contract failed: ${describe(control)}`);
  assertion(status.role === 'status' && status.live === 'polite' && String(status.atomic) === 'true', `${fixtureName} browser accessibility live-status contract failed: ${describe(status)}`);
}

export async function verifyViteKeyboardAccessibility({ client, evaluate, sleep, fixtureName }) {
  await client.send('Page.bringToFront');
  const initial = await inspectState(evaluate);
  assertStateContract(initial, 'false', fixtureName);
  await assertAccessibilityContract(client, 'false', fixtureName);

  const focused = await evaluate(`(() => {
    const control = document.querySelector(${JSON.stringify(controlSelector)});
    control?.focus();
    return document.activeElement === control;
  })()`);
  assertion(focused, `${fixtureName} control could not receive focus before keyboard input.`);

  await press(client, 'Enter', 'Enter', 13);
  const afterEnter = await waitForState(evaluate, sleep, 'true', fixtureName);
  assertion(afterEnter.focused, `${fixtureName} control lost focus after Enter activation: ${describe(afterEnter)}`);
  await assertAccessibilityContract(client, 'true', fixtureName);

  await press(client, ' ', 'Space', 32);
  const afterSpace = await waitForState(evaluate, sleep, 'false', fixtureName);
  assertion(afterSpace.focused, `${fixtureName} control lost focus after Space activation: ${describe(afterSpace)}`);
  await assertAccessibilityContract(client, 'false', fixtureName);

  await press(client, 'Enter', 'Enter', 13);
  const final = await waitForState(evaluate, sleep, 'true', fixtureName);
  assertion(final.focused, `${fixtureName} control lost focus after final Enter activation: ${describe(final)}`);
  await assertAccessibilityContract(client, 'true', fixtureName);
}
