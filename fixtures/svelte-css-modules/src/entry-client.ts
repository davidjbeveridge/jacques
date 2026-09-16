import { hydrate } from 'svelte';

import './jaques.presentation.generated.css';
import App from './App.svelte';

hydrate(App, { target: document.getElementById('app')! });
