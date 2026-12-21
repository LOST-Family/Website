<script lang="ts" module>
export interface Frage {
    titel: string;
    /** Text vor dem fett gesetzten Gegenstand */
    vor?: string;
    objekt?: string;
    nach?: string;
    /** zweiter Absatz: was danach passiert / ob es rückgängig geht */
    folge?: string;
    aktion: string;
    gefahr?: boolean;
}
</script>

<script lang="ts">
    // Bestätigungsdialog nach DESIGN.md „Bestätigungsdialoge“ (Lauf ui-gefuehl, 21.12.2026):
    // Titel = Verb + Gegenstand, Text nennt das Ding (fett) und die Folge, alles linksbündig,
    // „Abbrechen“ zuerst als Umrissknopf, die Aktion rechts und benannt (rot bei Zerstörerischem),
    // ✕ oben rechts, Esc und Klick daneben brechen ab. Ersetzt window.confirm().
    // Nutzung: <Bestaetigung bind:this={dialog} />  …  if (!(await dialog.frage({ … }))) return;
    import { tick } from 'svelte';
    import { wenigBewegung } from './bewegung';


    let el: HTMLDialogElement;
    let f: Frage | null = null;
    let antwort: ((ja: boolean) => void) | null = null;
    let abbrechenKnopf: HTMLButtonElement;
    let zu = false;
    let geoeffnetVon: Element | null = null;

    /** Das Element, das den Dialog geöffnet hat (für Fortschritt/Fokus am eigentlichen Knopf). */
    export function ausloeser(): Element | null {
        return geoeffnetVon;
    }

    export async function frage(neu: Frage): Promise<boolean> {
        if (antwort) antwort(false);
        f = neu;
        zu = false;
        geoeffnetVon = document.activeElement;
        await tick();
        el.showModal();
        // Fokus auf den sicheren Weg – ein versehentliches Enter löscht nichts
        abbrechenKnopf?.focus();
        return new Promise((r) => (antwort = r));
    }

    function schliessen(ja: boolean) {
        const r = antwort;
        antwort = null;
        r?.(ja);
        if (wenigBewegung()) {
            el.close();
            return;
        }
        // Ausgang kürzer als Eingang (150 ms gegen 200 ms)
        zu = true;
        setTimeout(() => {
            el.close();
            zu = false;
        }, 150);
    }

    function daneben(e: MouseEvent) {
        if (e.target === el) schliessen(false);
    }
</script>

<dialog
    bind:this={el}
    class="bestaetigung"
    class:zu
    aria-labelledby="bestaetigung-titel"
    on:cancel|preventDefault={() => schliessen(false)}
    on:click={daneben}
>
    {#if f}
        <div class="innen">
            <button class="x" type="button" aria-label="Schließen" on:click={() => schliessen(false)}>
                <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
            </button>
            <h2 id="bestaetigung-titel">{f.titel}</h2>
            {#if f.vor || f.objekt || f.nach}
                <p>{f.vor ?? ''}{#if f.objekt}<b>{f.objekt}</b>{/if}{f.nach ?? ''}</p>
            {/if}
            {#if f.folge}<p class="folge">{f.folge}</p>{/if}
            <div class="knoepfe">
                <button bind:this={abbrechenKnopf} type="button" class="knopf zweit" on:click={() => schliessen(false)}>Abbrechen</button>
                <button type="button" class="knopf" class:gefahr={f.gefahr} on:click={() => schliessen(true)}>{f.aktion}</button>
            </div>
        </div>
    {/if}
</dialog>

<style>
    .bestaetigung {
        width: min(480px, calc(100vw - 32px));
        /* stil.css setzt margin:0 für alles – ohne auto säße der Dialog oben links */
        margin: auto;
        padding: 0;
        border: 0;
        border-radius: var(--radius);
        /* Holzfläche wie die Tafeln: Goldhaarlinie innen, Schatten in Holzfarbe */
        background: var(--holz-tafel, var(--fl));
        color: var(--text);
        box-shadow:
            inset 0 0 0 1px var(--gold-linie, var(--linie)),
            0 0 0 1px rgb(10 7 4 / 0.6),
            0 2px 4px rgb(10 7 4 / 0.3),
            0 24px 64px rgb(10 7 4 / 0.55);
        text-align: left;
    }
    .bestaetigung[open] {
        animation: rein 200ms var(--ease);
    }
    .bestaetigung.zu {
        animation: raus 150ms ease-in forwards;
    }
    /* Fokus inszenieren: Rest abdunkeln und leicht unscharf */
    .bestaetigung::backdrop {
        background: rgb(14 10 7 / 0.66);
        backdrop-filter: blur(3px);
    }
    .innen {
        position: relative;
        padding: 24px 24px 24px;
    }
    h2 {
        font-size: var(--h-m, var(--t-xl));
        font-weight: 700;
        line-height: 1.2;
        letter-spacing: -0.01em;
        margin: 10px 48px 12px 0;
        text-wrap: balance;
    }
    p {
        margin: 0 0 8px;
        color: #e0d5c0;
        font-size: var(--h-s, 1rem);
        line-height: 1.5;
        max-width: 60ch;
        overflow-wrap: anywhere;
    }
    p b {
        color: var(--text);
        font-weight: 700;
    }
    .folge {
        color: var(--leise);
    }
    .knoepfe {
        display: flex;
        justify-content: flex-end;
        flex-wrap: wrap;
        gap: 12px;
        margin-top: 24px;
    }
    /* Ziegelrot im Holzton statt Hellrot (Bedeutung bleibt, Ton passt zum Untergrund); dunkle Schrift 5,5:1 */
    .knopf.gefahr {
        background: #d9705a;
        color: var(--bg);
    }
    .knopf.gefahr:hover {
        background: #e3836e;
    }
    .x {
        position: absolute;
        top: 12px;
        right: 12px;
        width: 44px;
        height: 44px;
        display: grid;
        place-items: center;
        border-radius: 50%;
        color: var(--leise);
    }
    .x:hover {
        color: var(--text);
        background: rgb(242 233 216 / 0.06);
    }
    .x svg {
        width: 16px;
        height: 16px;
    }
    @keyframes rein {
        from {
            opacity: 0;
            transform: scale(0.95);
        }
    }
    @keyframes raus {
        to {
            opacity: 0;
            transform: scale(0.97);
        }
    }
    @media (max-width: 480px) {
        .knoepfe .knopf {
            flex: 1 1 auto;
        }
    }
</style>
