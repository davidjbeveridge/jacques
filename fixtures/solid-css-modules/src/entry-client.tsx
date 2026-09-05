import { hydrate } from 'solid-js/web';

import './uis.presentation.generated.css';
import { App } from './App';

hydrate(() => <App />, document.getElementById('root')!);
