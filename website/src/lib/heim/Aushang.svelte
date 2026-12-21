<script lang="ts">
    // Der Aushang: die Events des Monats auf einem Blatt Papier am Brett.
    // Termine aus dem Kalender (daten.ts), nichts geladen – deshalb ohne Skelett.
    import type { Termin } from './daten';
    import { stand, zeitraum, MONAT } from './daten';

    export let termine: Termin[] = [];
    export let heute: Date = new Date();
</script>

<section class="aushang" id="aushang" aria-labelledby="aushang-titel">
    <h2 id="aushang-titel" class="gross">Aushang {MONAT[heute.getMonth()]}</h2>
    <ol class="a-termine">
        {#each termine as ev (ev.id)}
            {@const st = stand(ev, heute)}
            <li class="a-termin" class:a-laeuft={st.laeuft} class:a-vorbei={st.vorbei}>
                <img src={'/bilder/ev-' + ev.id + '.png'} alt="" width="48" height="48" loading="lazy" />
                <span class="n">{ev.name}</span>
                <span class="u">{ev.unter}</span>
                <span class="z">{zeitraum(ev)}</span>
                <span class="s">{st.laeuft && !ev.woechentlich ? `läuft, ${st.text}` : st.text}</span>
            </li>
        {/each}
    </ol>
    <a class="papierlink" href="/events">Alle Events</a>
</section>

<style>
    .aushang {
        --papier: #efe5d0;
        --tinte: #2b2219;
        --tinte-leise: #66594a;
        --papier-linie: rgb(43 34 25 / 0.16);
        background: var(--papier);
        color: var(--tinte);
        padding: 40px 40px 24px;
        border-radius: 2px;
        rotate: -0.4deg;
        /* Schatten in der Farbe des Holzes, nicht grau */
        box-shadow:
            0 1px 1px rgb(12 8 4 / 0.3),
            0 6px 12px rgb(12 8 4 / 0.25),
            0 24px 48px rgb(12 8 4 / 0.3);
    }
    .gross {
        margin-bottom: 24px;
    }
    .a-termine {
        list-style: none;
        border-top: 1px solid var(--papier-linie);
    }
    .a-termin {
        display: grid;
        grid-template-columns: 48px minmax(0, 1fr) auto;
        gap: 4px 20px;
        align-items: center;
        padding: 14px 0;
        border-bottom: 1px solid var(--papier-linie);
    }
    .a-termin img {
        width: 48px;
        height: 48px;
        grid-row: span 2;
    }
    .n {
        font-weight: 700;
        line-height: 1.2;
    }
    .u {
        font-size: var(--h-s);
        color: var(--tinte-leise);
        grid-column: 2;
    }
    .z {
        grid-column: 3;
        grid-row: 1;
        text-align: right;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .s {
        grid-column: 3;
        grid-row: 2;
        text-align: right;
        font-size: var(--h-s);
        color: var(--tinte-leise);
        white-space: nowrap;
    }
    .a-laeuft .s {
        color: var(--tinte);
        font-weight: 700;
    }
    .a-vorbei {
        opacity: 0.55;
    }
    .papierlink {
        display: inline-flex;
        align-items: center;
        min-height: 44px;
        margin-top: 8px;
        color: #7a4a12;
        font-weight: 700;
        font-size: var(--h-s);
        text-decoration: underline;
        text-underline-offset: 4px;
        text-decoration-thickness: 1px;
    }
    .papierlink:hover {
        color: #5a3408;
    }
    .papierlink:focus-visible {
        outline-color: #7a4a12;
    }
    @media (max-width: 1000px) {
        .aushang {
            padding: 32px 20px 16px;
            margin: 0 -4px;
            rotate: -0.3deg;
        }
        .a-termin {
            gap: 4px 14px;
        }
    }
    @media (max-width: 420px) {
        /* Am Handy: Zeitraum unter den Namen, Stand rechts – sonst wird die Mitte zu schmal */
        .a-termin {
            grid-template-columns: 40px minmax(0, 1fr) auto;
        }
        .a-termin img {
            width: 40px;
            height: 40px;
            grid-row: span 3;
        }
        .z {
            grid-column: 2;
            grid-row: 3;
            text-align: left;
            font-size: var(--h-s);
            color: var(--tinte-leise);
        }
        .u {
            grid-row: 2;
        }
        .s {
            grid-row: 1;
        }
    }
</style>
