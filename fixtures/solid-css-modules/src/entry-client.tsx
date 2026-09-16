import { hydrate } from 'solid-js/web';

import './jaques.presentation.generated.css';
import { App } from './App';

hydrate(() => <App />, document.getElementById('root')!);
