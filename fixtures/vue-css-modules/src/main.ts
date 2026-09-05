import './uis.presentation.generated.css';
import { createApp } from 'vue';
import { installUisVueDevBridge } from './uis.dev-bridge';
import App from './App.vue';

if (import.meta.env.DEV) {
  installUisVueDevBridge('web');
}

createApp(App).mount('#app');
