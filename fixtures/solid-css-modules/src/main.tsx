import { render } from 'solid-js/web';

import './jacques.presentation.generated.css';
import { installJacquesSolidDevBridge } from './jacques.dev-bridge';
import { App } from './App';

if (import.meta.env.DEV) {
  installJacquesSolidDevBridge('web');
}

render(() => <App />, document.getElementById('root')!);
