import './jaques.presentation.generated.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { installJaquesSvelteDevBridge } from './jaques.dev-bridge';

if (import.meta.env.DEV) {
  installJaquesSvelteDevBridge('web');
}

mount(App, { target: document.getElementById('app')! });
