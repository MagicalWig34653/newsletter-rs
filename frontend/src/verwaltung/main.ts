import { mount } from 'svelte';
import App from './App.svelte';
import './verwaltung.css';
// The licence of the self-hosted fonts ships with them.
import fontLicence from './fonts/OFL.txt?url&no-inline';

document.head.append(Object.assign(document.createElement('link'), { rel: 'license', href: fontLicence }));

mount(App, { target: document.getElementById('app')! });
