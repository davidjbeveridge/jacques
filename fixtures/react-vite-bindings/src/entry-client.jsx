import React from 'react';
import { hydrateRoot } from 'react-dom/client';

import './jacques.presentation.generated.css';
import { App } from './App.jsx';

hydrateRoot(document.getElementById('root'), <App />);
