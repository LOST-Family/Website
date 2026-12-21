import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import vollkorn from './assets/schrift/Vollkorn.woff2?url'

// Alle Seiten im Vereinsheim-Stil (seit 21.12.2026, Lauf vereinsheim-rest): ganz in Vollkorn gesetzt.
// Kommt die Schrift erst nach dem ersten Bild, springt jede Zeile einmal (gemessen auf der Startseite:
// CLS 0,08–0,19 bei langsamem Netz). Deshalb die Schrift sofort anfordern und mit dem Einhängen kurz auf
// sie warten – höchstens 800 ms, danach geht es mit der Ersatzschrift los.
function schriftAbwarten(): Promise<unknown> {
  // Holz-Farben vom ersten Bild an (heim.css hängt an html.heim)
  document.documentElement.classList.add('heim')
  if (!('fonts' in document)) return Promise.resolve()
  const l = document.createElement('link')
  l.rel = 'preload'
  l.as = 'font'
  l.type = 'font/woff2'
  l.crossOrigin = 'anonymous'
  l.href = vollkorn
  document.head.append(l)
  return Promise.race([
    Promise.all([document.fonts.load('700 1em Vollkorn'), document.fonts.load('400 1em Vollkorn')]).catch(() => {}),
    new Promise((r) => setTimeout(r, 800)),
  ])
}

schriftAbwarten().then(() =>
  mount(App, {
    target: document.getElementById('app')!,
  }),
)
