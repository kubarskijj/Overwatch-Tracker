import { mount } from 'svelte';
import App from './App.svelte';
import './lib/styles/tokens.css';
import './lib/styles/base.css';

const target = document.getElementById('app');
if (!target) {
  throw new Error('Root element #app not found');
}

export default mount(App, { target });
