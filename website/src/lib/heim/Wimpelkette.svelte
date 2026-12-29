<script lang="ts">
    // Eine Wimpelkette: die Clans eines Spiels als Filzwimpel an einer Schnur.
    // Die Schnur läuft durch den Saum jedes Wimpels und hängt dazwischen leicht durch.
    // Volle Clans hängen grau; Klick öffnet die Clanseite in der SPA (Strg-Klick normal).
    import { createEventDispatcher } from 'svelte';
    import type { Clan, Spiel } from './daten';
    import { bedingung, freiText } from './daten';

    export let typ: Spiel;
    export let titel: string;
    export let zeile: string = '';
    export let clans: Clan[] = [];
    export let laedt = true;
    export let fehler = false;
    export let einheit = 'Clans';
    /** Platzhalter beim Laden – so viele, wie es heute gibt, damit nichts nachrutscht */
    export let erwartet = 4;
    /** Einmal je Sitzung kommen die Wimpel schwingend zur Ruhe (Start.svelte entscheidet) */
    export let weht = false;

    const dispatch = createEventDispatcher<{ navigate: string }>();
    function klick(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }
    const id = `wk-${typ}`;
</script>

<div class="bereich">
    <h2 id={id} class="kette-titel">{titel}{#if zeile}<span class="anz">{zeile}</span>{/if}</h2>
    {#if laedt}
        <ul class={`kette ${typ}`} aria-labelledby={id} aria-busy="true">
            {#each Array(erwartet) as _}
                <li class="wimpel skel" aria-hidden="true"><span class="fahne"></span></li>
            {/each}
        </ul>
        <span class="nur-vorleser" role="status">{einheit} werden geladen …</span>
    {:else if fehler || clans.length === 0}
        <p class="leer">Die {einheit} sind gerade nicht erreichbar. Lad die Seite gleich noch einmal.</p>
    {:else}
        <ul class={`kette ${typ}`} class:weht aria-labelledby={id}>
            {#each clans as c (c.tag)}
                {@const b = bedingung(c)}
                <li class="wimpel" class:ist-voll={c.frei === 0}>
                    <a class="fahne" href={'/' + c.pfad} on:click={(e) => klick(e, c.pfad)}>
                        {#if c.wappen}
                            <img src={c.wappen.src} srcset={c.wappen.srcset} sizes="72px" width="72" height="72" alt="" loading="lazy" decoding="async" />
                        {:else}
                            <span class="ohne-bild" aria-hidden="true"></span>
                        {/if}
                        <span class="n">{c.name}</span>
                        {#if b}<span class="v">{b}</span>{/if}
                        <span class="f">{freiText(c.frei)}</span>
                    </a>
                </li>
            {/each}
        </ul>
    {/if}
</div>

<style>
    .kette-titel {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.2;
        margin-bottom: 12px;
        text-wrap: balance;
    }
    .anz {
        font-weight: 400;
        color: var(--leise);
        font-size: var(--h-s);
        margin-left: 12px;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .leer {
        color: var(--leise);
        max-width: 52ch;
        padding: 24px 0;
    }

    /* Die Kette */
    .kette {
        --breite: 118px;
        --luecke: 14px;
        --schnur: #8a7a62;
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 24px var(--luecke);
    }
    .wimpel {
        position: relative;
        width: var(--breite);
        padding-top: 12px;
    }
    /* Schnur durch den Saum … */
    .wimpel::before {
        content: '';
        position: absolute;
        top: 6px;
        left: 0;
        right: 0;
        height: 2px;
        background: var(--schnur);
    }
    /* … und dazwischen leicht durchhängend */
    .wimpel::after {
        content: '';
        position: absolute;
        top: 6px;
        left: 100%;
        width: var(--luecke);
        height: 7px;
        border-bottom: 2px solid var(--schnur);
        border-radius: 0 0 50% 50% / 0 0 100% 100%;
    }
    .wimpel:last-child::after {
        display: none;
    }

    .fahne {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 2px;
        text-align: center;
        height: 226px;
        padding: 16px 6px 48px;
        background: var(--filz);
        color: var(--text);
        clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 82%, 0 100%);
        transform-origin: 50% 0;
        rotate: var(--schief, 0deg);
        transition:
            rotate 280ms cubic-bezier(0.22, 1, 0.36, 1),
            filter 120ms var(--ease);
    }
    .coc { --filz: #6b2a2c; } /* Bordeaux */
    .cr { --filz: #2b4a36; }  /* Flaschengrün */
    .bs { --filz: #6e4f1f; }  /* Senf */
    .wimpel:nth-child(odd) { --schief: 1.2deg; }
    .wimpel:nth-child(even) { --schief: -1deg; }
    .wimpel:nth-child(3n) { --schief: 0.4deg; }

    @media (hover: hover) {
        a.fahne:hover {
            rotate: calc(var(--schief, 0deg) * -1.6);
            filter: brightness(1.12);
        }
    }
    a.fahne:active {
        filter: brightness(0.95);
    }
    /* Fokus: der Wimpel ist beschnitten, deshalb trägt das Listenelement den Ring */
    a.fahne:focus-visible {
        outline: none;
        filter: brightness(1.18);
    }
    .wimpel:has(a.fahne:focus-visible) {
        outline: 2px solid var(--akzent);
        outline-offset: 4px;
        border-radius: 4px;
    }

    .fahne img,
    .ohne-bild {
        width: 72px;
        height: 72px;
        object-fit: contain;
        margin-bottom: 6px;
        filter: drop-shadow(0 2px 2px rgb(20 12 6 / 0.45));
    }
    .n {
        font-weight: 700;
        font-size: var(--h-s);
        line-height: 1.15;
        text-wrap: balance;
        overflow-wrap: anywhere;
    }
    .v,
    .f {
        font-size: var(--h-s);
        line-height: 1.2;
        color: #eadfca;
    }
    .v {
        white-space: nowrap;
    }
    /* Aufnahmebedingungen können länger sein („Aufstieg aus LOST F2P 2“): zwei Zeilen statt abgeschnitten */
    .coc .v {
        white-space: normal;
        text-wrap: balance;
    }
    .f {
        font-variant-numeric: tabular-nums;
    }
    .ist-voll .fahne {
        --filz: #3a322a;
    }
    .ist-voll img {
        opacity: 0.55;
        filter: grayscale(0.6);
    }
    .ist-voll .n,
    .ist-voll .v,
    .ist-voll .f {
        color: #b9ac95;
    }

    /* Ladezustand: dieselbe Wimpelform, Schimmer wie die übrigen Skelette (app.css) */
    .skel .fahne {
        background: linear-gradient(90deg, rgb(242 233 216 / 0.05) 0%, rgb(242 233 216 / 0.1) 40%, rgb(242 233 216 / 0.05) 80%) 0 0 / 300% 100%;
        animation: skelett-schimmer 1.6s ease-in-out infinite;
    }

    /* Einmal je Sitzung: die Wimpel kommen schwingend zur Ruhe (seltener Moment, nur transform) */
    .weht .fahne {
        animation: wehen 900ms cubic-bezier(0.22, 1, 0.36, 1) both;
    }
    .weht .wimpel:nth-child(2) .fahne { animation-delay: 40ms; }
    .weht .wimpel:nth-child(3) .fahne { animation-delay: 80ms; }
    .weht .wimpel:nth-child(4) .fahne { animation-delay: 120ms; }
    .weht .wimpel:nth-child(5) .fahne { animation-delay: 160ms; }
    .weht .wimpel:nth-child(6) .fahne { animation-delay: 200ms; }
    .weht .wimpel:nth-child(7) .fahne { animation-delay: 240ms; }
    .weht .wimpel:nth-child(8) .fahne { animation-delay: 280ms; }
    .weht .wimpel:nth-child(n + 9) .fahne { animation-delay: 320ms; }
    @keyframes wehen {
        0% { rotate: calc(var(--schief, 0deg) + 7deg); }
        35% { rotate: calc(var(--schief, 0deg) - 3deg); }
        70% { rotate: calc(var(--schief, 0deg) + 1deg); }
        100% { rotate: var(--schief, 0deg); }
    }

    @media (max-width: 1000px) {
        .kette {
            --luecke: 10px;
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            gap: 20px var(--luecke);
        }
        .wimpel {
            width: auto;
        }
        .wimpel:nth-child(3n)::after {
            display: none;
        }
        .kette.bs {
            grid-template-columns: repeat(4, minmax(0, 1fr));
        }
        .kette.bs .wimpel:nth-child(3n)::after {
            display: block;
        }
        .kette.bs .wimpel:nth-child(4n)::after,
        .kette.bs .wimpel:last-child::after {
            display: none;
        }
        .kette.bs .fahne {
            padding-inline: 2px;
            height: 232px;
        }
        /* vier schmale Wimpel: die Trophäengrenze darf umbrechen statt abgeschnitten zu werden */
        .kette.bs .v {
            white-space: normal;
        }
        .kette.bs .fahne img {
            width: 52px;
            height: 52px;
        }
        .fahne {
            height: 204px;
            padding: 14px 4px 44px;
        }
        .fahne img,
        .ohne-bild {
            width: 60px;
            height: 60px;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .fahne {
            transition: none;
        }
        .weht .fahne,
        .skel .fahne {
            animation: none;
        }
        a.fahne:hover {
            rotate: var(--schief, 0deg);
        }
    }
</style>
