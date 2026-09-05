import { generateHydrationScript, renderToString } from 'solid-js/web';

import { App } from './App';

export function render() {
  return renderToString(() => <App />);
}

export function hydrationScript() {
  return generateHydrationScript();
}
