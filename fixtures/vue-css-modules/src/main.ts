import './jacques.presentation.generated.css';
import { createApp } from 'vue';
import { installJacquesVueDevBridge } from './jacques.dev-bridge';
import App from './App.vue';

if (import.meta.env.DEV) {
  installJacquesVueDevBridge('web');
}

createApp(App).mount('#app');
