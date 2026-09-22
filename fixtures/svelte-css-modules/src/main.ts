import './jacques.presentation.generated.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { installJacquesSvelteDevBridge } from './jacques.dev-bridge';

if (import.meta.env.DEV) {
  installJacquesSvelteDevBridge('web');
}

mount(App, { target: document.getElementById('app')! });
