import { render } from 'solid-js/web';

import './uis.presentation.generated.css';
import { installUisSolidDevBridge } from './uis.dev-bridge';
import { App } from './App';

if (import.meta.env.DEV) {
  installUisSolidDevBridge('web');
}

render(() => <App />, document.getElementById('root')!);
