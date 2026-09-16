import './jaques.presentation.generated.css';
import { createApp } from 'vue';
import { installJaquesVueDevBridge } from './jaques.dev-bridge';
import App from './App.vue';

if (import.meta.env.DEV) {
  installJaquesVueDevBridge('web');
}

createApp(App).mount('#app');
