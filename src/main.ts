import { mount } from 'svelte';
import App from './App.svelte';
import { api } from './lib/api';
import { app } from './lib/app.svelte';
import { files } from './lib/files.svelte';
import { terminals } from './lib/terminals';
import { ui } from './lib/ui.svelte';

// For `tests/app.js`. The release build leaves it out.
if (import.meta.env.DEV) Object.assign(window, { termVlv: { api, app, files, terminals, ui } });

export default mount(App, { target: document.getElementById('app')! });
