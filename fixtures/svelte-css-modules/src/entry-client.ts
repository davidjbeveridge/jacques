import { hydrate } from 'svelte';

import './jacques.presentation.generated.css';
import App from './App.svelte';

hydrate(App, { target: document.getElementById('app')! });
