import React from 'react';
import { createRoot } from 'react-dom/client';

import './uis.presentation.generated.css';
import { installUisReactDevBridge } from './uis.dev-bridge';
import { App } from './App.jsx';

if (import.meta.env.DEV) {
  installUisReactDevBridge('web');
}
createRoot(document.getElementById('root')).render(<App />);
