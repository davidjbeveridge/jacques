import React from 'react';
import { createRoot } from 'react-dom/client';

import './jacques.presentation.generated.css';
import { installJacquesReactDevBridge } from './jacques.dev-bridge';
import { App } from './App.jsx';

if (import.meta.env.DEV) {
  installJacquesReactDevBridge('web');
}
createRoot(document.getElementById('root')).render(<App />);
