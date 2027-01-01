import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import StartupToastApp from './components/StartupToastApp';
import './styles/theme.css';
import './styles/app.css';

const isToastWindow =
  new URLSearchParams(window.location.search).get('toast') === '1';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {isToastWindow ? <StartupToastApp /> : <App />}
  </React.StrictMode>,
);
