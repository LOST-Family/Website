// Rückmeldung am Knopf, der eine Aktion ausgelöst hat (Lauf ui-gefuehl, 21.12.2026;
// DESIGN.md „Knopf reagiert sofort“, „Puls zum Bestätigen“).
// knopfArbeitet() markiert den gerade fokussierten Knopf sofort (Kreisel, .arbeitet in app.css)
// und gibt eine Fertig-Funktion zurück: die nimmt den Kreisel weg, gibt dem Knopf den Fokus
// zurück (ein gesperrtes fieldset/disabled nimmt ihn sonst weg) und lässt ihn bei Erfolg einmal pulsieren.
import { tick } from 'svelte';

export function knopfArbeitet(knopf: Element | null = document.activeElement): (ok: boolean) => Promise<void> {
    const k = knopf instanceof HTMLButtonElement ? knopf : null;
    k?.classList.add('arbeitet');
    k?.setAttribute('aria-busy', 'true');
    return async (ok: boolean) => {
        if (!k) return;
        k.classList.remove('arbeitet');
        k.removeAttribute('aria-busy');
        await tick();
        if (!k.isConnected) return;
        if (!k.disabled) k.focus({ preventScroll: true });
        if (ok) {
            k.classList.add('puls');
            setTimeout(() => k.classList.remove('puls'), 450);
        }
    };
}
