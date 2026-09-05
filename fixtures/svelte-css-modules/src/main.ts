import './uis.presentation.generated.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { installUisSvelteDevBridge } from './uis.dev-bridge';

if (import.meta.env.DEV) {
  installUisSvelteDevBridge('web');
}

mount(App, { target: document.getElementById('app')! });
