// Übergänge, die „prefers-reduced-motion“ achten (Lauf ui-gefuehl, 21.12.2026).
// Svelte spielt seine Übergänge per Web Animations API ab; die CSS-Regel in stil.css
// (`animation-duration: 1ms !important`) greift dort nicht. Deshalb hier dieselben
// Funktionen mit Dauer 0, wenn der Nutzer weniger Bewegung will.
// Regeln (website-neu/DESIGN.md): Alltags-UI < 300 ms, Ausgänge kürzer als Eingänge,
// kein Bounce, häufig Benutztes praktisch ohne Animation.
import {
    fade as svelteFade,
    scale as svelteScale,
    slide as svelteSlide,
    type FadeParams,
    type ScaleParams,
    type SlideParams,
} from 'svelte/transition';

export function wenigBewegung(): boolean {
    return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

function still<P extends { duration?: number | ((len: number) => number); delay?: number }>(p: P | undefined): P {
    return wenigBewegung() ? ({ ...(p ?? {}), duration: 0, delay: 0 } as P) : ((p ?? {}) as P);
}

export function fade(node: Element, p?: FadeParams) {
    return svelteFade(node, still(p));
}
export function scale(node: Element, p?: ScaleParams) {
    return svelteScale(node, still(p));
}
export function slide(node: Element, p?: SlideParams) {
    return svelteSlide(node, still(p));
}
