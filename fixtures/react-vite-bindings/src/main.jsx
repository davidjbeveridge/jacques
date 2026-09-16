import React from 'react';
import { createRoot } from 'react-dom/client';

import './jaques.presentation.generated.css';
import { installJaquesReactDevBridge } from './jaques.dev-bridge';
import { App } from './App.jsx';

if (import.meta.env.DEV) {
  installJaquesReactDevBridge('web');
}
createRoot(document.getElementById('root')).render(<App />);
