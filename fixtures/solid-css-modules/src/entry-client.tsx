import { hydrate } from 'solid-js/web';

import './jacques.presentation.generated.css';
import { App } from './App';

hydrate(() => <App />, document.getElementById('root')!);
