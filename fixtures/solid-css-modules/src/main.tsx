import { render } from 'solid-js/web';

import './jaques.presentation.generated.css';
import { installJaquesSolidDevBridge } from './jaques.dev-bridge';
import { App } from './App';

if (import.meta.env.DEV) {
  installJaquesSolidDevBridge('web');
}

render(() => <App />, document.getElementById('root')!);
